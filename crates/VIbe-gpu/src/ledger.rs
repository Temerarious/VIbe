//! A count of the memory we ask the device for, by what it is for.
//!
//! Each line of the log counts its own part of the card's memory, and the
//! parts did not add up: in the run of 8 December 2026 02:39 they made about
//! 14 GB where the system counted 17.3. Here every committed resource and
//! every heap we make is noted with a name at the place it is made. The note
//! is an object the resource holds and releases when it goes, so nothing has
//! to tell of the end ([`crate::pool`] gives its pieces back the same way).
//!
//! Placed resources are not noted (their heap is) and reserved ones have no
//! memory of their own (their tiles' heaps are noted). Memory of a kind the
//! CPU maps (upload, read-back) is counted apart: on a card with its own
//! memory it lies in the PC's.
//!
//! `VIbe_MEMORY_LEDGER=0`: nothing is noted.

use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// One name's count: resources alive, bytes in the card's memory, bytes in
/// memory the CPU maps.
pub(crate) struct Entry {
    name: &'static str,
    alive: AtomicU64,
    card: AtomicU64,
    mapped: AtomicU64,
}

static ENTRIES: Mutex<Vec<&'static Entry>> = Mutex::new(Vec::new());

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("VIbe_MEMORY_LEDGER").is_ok_and(|v| v.trim() == "0"))
}

fn entry(name: &'static str) -> &'static Entry {
    let mut entries = ENTRIES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = entries.iter().find(|e| e.name == name) {
        return e;
    }
    let made: &'static Entry = Box::leak(Box::new(Entry { name, alive: AtomicU64::new(0), card: AtomicU64::new(0), mapped: AtomicU64::new(0) }));
    entries.push(made);
    made
}

/// The object a noted resource holds: its release takes the bytes off.
#[repr(C)]
struct Note {
    methods: &'static [*const (); 3],
    references: AtomicU32,
    entry: &'static Entry,
    bytes: u64,
    mapped: bool,
}

struct Methods([*const (); 3]);
// SAFETY: function addresses only.
unsafe impl Sync for Methods {}

static METHODS: Methods = Methods([query as *const (), add_ref as *const (), release as *const ()]);

unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    // SAFETY: COM's arguments.
    unsafe {
        if out.is_null() {
            return HRESULT(0x8000_4003_u32 as i32);
        }
        if iid.as_ref().is_some_and(|iid| *iid == IUnknown::IID) {
            add_ref(this);
            *out = this;
            return HRESULT(0);
        }
        *out = std::ptr::null_mut();
    }
    HRESULT(0x8000_4002_u32 as i32)
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: one of ours, alive while a reference to it is.
    unsafe { (*this.cast::<Note>()).references.fetch_add(1, Ordering::Relaxed) + 1 }
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: as above; the last reference frees the box it was made as.
    unsafe {
        let left = (*this.cast::<Note>()).references.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            let gone = Box::from_raw(this.cast::<Note>());
            take(gone.entry, gone.bytes, gone.mapped);
        }
        left
    }
}

fn add(entry: &Entry, bytes: u64, mapped: bool) {
    entry.alive.fetch_add(1, Ordering::Relaxed);
    if mapped { &entry.mapped } else { &entry.card }.fetch_add(bytes, Ordering::Relaxed);
}

fn take(entry: &Entry, bytes: u64, mapped: bool) {
    entry.alive.fetch_sub(1, Ordering::Relaxed);
    if mapped { &entry.mapped } else { &entry.card }.fetch_sub(bytes, Ordering::Relaxed);
}

/// Whether memory of these properties is of a kind the CPU maps.
fn is_mapped(properties: &D3D12_HEAP_PROPERTIES) -> bool {
    match properties.Type {
        D3D12_HEAP_TYPE_UPLOAD | D3D12_HEAP_TYPE_READBACK | D3D12_HEAP_TYPE_GPU_UPLOAD => true,
        D3D12_HEAP_TYPE_CUSTOM => properties.CPUPageProperty != D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE,
        _ => false,
    }
}

fn attach(object: &ID3D12Object, name: &'static str, bytes: u64, mapped: bool) {
    const KEY: GUID = GUID::from_u128(0x3b7a51d4_91c2_4e0a_8d6f_2a5c7e1b9f04);
    let entry = entry(name);
    let made = Box::into_raw(Box::new(Note { methods: &METHODS.0, references: AtomicU32::new(1), entry, bytes, mapped }));
    add(entry, bytes, mapped);
    // SAFETY: a COM object of ours with one reference, which this takes and
    // drops at the end; the resource takes its own. If the resource takes
    // none, the drop here is the last and takes the bytes off again.
    unsafe {
        let note = IUnknown::from_raw(made.cast());
        let _ = object.SetPrivateDataInterface(&KEY, &note);
    }
}

/// Notes a committed resource just made under `name`. Never a placed one
/// (its heap is noted) or a reserved one (it has no memory of its own).
pub(crate) fn committed(resource: &ID3D12Resource, name: &'static str) {
    if !on() {
        return;
    }
    let mut properties = D3D12_HEAP_PROPERTIES::default();
    // SAFETY: plain queries of a live resource; the out pointers are ours.
    let bytes = unsafe {
        if resource.GetHeapProperties(Some(&mut properties), None).is_err() {
            return;
        }
        let desc = resource.GetDesc();
        if desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER {
            desc.Width
        } else {
            let mut device: Option<ID3D12Device> = None;
            if resource.GetDevice(&mut device).is_err() {
                return;
            }
            let Some(device) = device else { return };
            device.GetResourceAllocationInfo(0, &[desc]).SizeInBytes
        }
    };
    if bytes == u64::MAX {
        return;
    }
    let Ok(object) = resource.cast::<ID3D12Object>() else { return };
    attach(&object, name, bytes, is_mapped(&properties));
}

/// Notes a heap just made under `name`.
pub(crate) fn heap(heap: &ID3D12Heap, name: &'static str) {
    if !on() {
        return;
    }
    // SAFETY: a plain query of a live heap.
    let desc = unsafe { heap.GetDesc() };
    let Ok(object) = heap.cast::<ID3D12Object>() else { return };
    attach(&object, name, desc.SizeInBytes, is_mapped(&desc.Properties));
}

/// The count now: (name, resources alive, bytes on the card, bytes the CPU
/// maps), the largest first.
pub(crate) fn rows() -> Vec<(&'static str, u64, u64, u64)> {
    let entries = ENTRIES.lock().unwrap_or_else(|e| e.into_inner());
    let mut rows: Vec<_> = entries
        .iter()
        .map(|e| (e.name, e.alive.load(Ordering::Relaxed), e.card.load(Ordering::Relaxed), e.mapped.load(Ordering::Relaxed)))
        .collect();
    rows.sort_unstable_by_key(|r| std::cmp::Reverse(r.2 + r.3));
    rows
}

/// The log's line: every name with a megabyte or more, the sums, and what
/// the system counts beside them (`system`: the card's own in use, the PC's
/// shared with it in use, in bytes).
pub(crate) fn line(system: Option<(u64, u64)>) -> String {
    let rows = rows();
    let (card, mapped) = rows.iter().fold((0u64, 0u64), |s, r| (s.0 + r.2, s.1 + r.3));
    let parts: Vec<String> = rows
        .iter()
        .filter(|r| r.2 + r.3 >= 1 << 20)
        .map(|r| {
            if r.3 >> 20 == 0 {
                format!("{} {} MB ({})", r.0, r.2 >> 20, r.1)
            } else {
                format!("{} {} MB + {} MB mapped ({})", r.0, r.2 >> 20, r.3 >> 20, r.1)
            }
        })
        .collect();
    let beside = match system {
        Some((own, shared)) => format!(
            "; the system counts {} MB of the card's own in use and {} MB of the PC's shared with it: of the card's own {} MB more than what is noted here of its kind (swap chains, the upscaler's, the driver's, lists and descriptor heaps, and whatever has no note; what the CPU maps is in the PC's memory, and only what the card reads of it is shared)",
            own >> 20,
            shared >> 20,
            (own as i64 - card as i64) >> 20
        ),
        None => String::new(),
    };
    format!(
        "memory we asked the device for, by what it is for (VIbe_MEMORY_LEDGER=0: not counted): {} MB of the card's kind and {} MB of the kind the CPU maps{}; by name, megabytes (resources or heaps alive): {}",
        card >> 20,
        mapped >> 20,
        beside,
        if parts.is_empty() { "none of a megabyte".to_owned() } else { parts.join(", ") }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_counts_what_is_added_and_taken() {
        let e = entry("test: a name of the ledger's own test");
        add(e, 3 << 20, false);
        add(e, 2 << 20, true);
        add(e, 1 << 20, false);
        take(e, 3 << 20, false);
        let row = rows().into_iter().find(|r| r.0 == e.name).expect("its row");
        assert_eq!((row.1, row.2, row.3), (2, 1 << 20, 2 << 20));
        // The same name is the same entry.
        assert!(std::ptr::eq(e, entry("test: a name of the ledger's own test")));
        take(e, 1 << 20, false);
        take(e, 2 << 20, true);
    }

    #[test]
    fn a_noted_buffer_is_counted_until_it_goes() {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: plain creation; the out pointer is ours.
        if unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device) }.is_err() {
            println!("skipped: no device");
            return;
        }
        let device = device.expect("a device");
        let name = "test: a buffer of the ledger's own test";
        let buffer = |kind| {
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: 3 << 20,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let state = if kind == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COMMON };
            let mut made: Option<ID3D12Resource> = None;
            // SAFETY: plain creation; the out pointer is ours.
            unsafe { device.CreateCommittedResource(&D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() }, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.expect("a buffer");
            made.expect("a buffer")
        };
        let row = || rows().into_iter().find(|r| r.0 == name).map(|r| (r.1, r.2, r.3));
        let on_card = buffer(D3D12_HEAP_TYPE_DEFAULT);
        let mapped = buffer(D3D12_HEAP_TYPE_UPLOAD);
        committed(&on_card, name);
        committed(&mapped, name);
        assert_eq!(row(), Some((2, 3 << 20, 3 << 20)));
        drop(on_card);
        assert_eq!(row(), Some((1, 0, 3 << 20)));
        drop(mapped);
        assert_eq!(row(), Some((0, 0, 0)));
        assert!(line(Some((5 << 30, 1 << 30))).contains("the system counts 5120 MB of the card's own"));
    }

    #[test]
    fn upload_and_read_back_are_the_mapped_kind() {
        let of = |t| D3D12_HEAP_PROPERTIES { Type: t, ..Default::default() };
        assert!(!is_mapped(&of(D3D12_HEAP_TYPE_DEFAULT)));
        assert!(is_mapped(&of(D3D12_HEAP_TYPE_UPLOAD)));
        assert!(is_mapped(&of(D3D12_HEAP_TYPE_READBACK)));
        let custom = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_CUSTOM, CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_COMBINE, ..Default::default() };
        assert!(is_mapped(&custom));
        assert!(!is_mapped(&D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_CUSTOM, CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_NOT_AVAILABLE, ..Default::default() }));
    }
}
