//! Who makes the largest blocks of the heap: the call stack of each block of
//! [`HUGE`] bytes or more, logged by the working set's walk.
//!
//! A table in the process's own memory doubled all through the night runs,
//! a power of two times 17 bytes (a hash table of 16-byte entries): 1,088 MB
//! at 27 minutes, 2,176 at 37 and 4,352 at 48 (5 December 2026), 17,408
//! after 3.8 hours. The commit walk sees its size, not whose it is. Every
//! Rust allocation passes here, the title's default heap too (`XMemAlloc`'s
//! default routine); a table that keeps doubling without one of these lines
//! is in another allocator's memory (the driver's, the system's).
//!
//! Release builds pass mimalloc through [`Tracing`];
//! diagnostics builds tell this from their counting allocator (`copystat`).

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use windows_sys::Win32::System::Diagnostics::Debug::RtlCaptureStackBackTrace;
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};

/// The size from which a block's maker is noted.
pub(crate) const HUGE: usize = 256 << 20;

/// The stacks kept; later blocks are counted only.
const KEPT: usize = 24;
/// Frames of a stack.
const DEPTH: usize = 48;

struct Made {
    bytes: usize,
    frame: u64,
    raw: Vec<usize>,
    /// Taken when logged.
    trace: Option<std::backtrace::Backtrace>,
}

static MADE: Mutex<Vec<Made>> = Mutex::new(Vec::new());
/// Blocks of [`HUGE`] bytes made and let go, and the bytes of those.
static COUNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

thread_local! {
    /// Noting a block now: what the noting allocates is not noted.
    static NOTING: Cell<bool> = const { Cell::new(false) };
}

/// A block of `bytes` was made (or a block grown to that).
pub(crate) fn made(bytes: usize) {
    if bytes < HUGE {
        return;
    }
    COUNT[0].fetch_add(1, Relaxed);
    COUNT[1].fetch_add(bytes as u64, Relaxed);
    if NOTING.try_with(|n| n.replace(true)) != Ok(false) {
        return;
    }
    if MADE.lock().unwrap_or_else(|e| e.into_inner()).len() < KEPT {
        let mut raw = [std::ptr::null_mut(); DEPTH];
        // SAFETY: room for `DEPTH` frames.
        let n = unsafe { RtlCaptureStackBackTrace(1, DEPTH as u32, raw.as_mut_ptr(), std::ptr::null_mut()) };
        let raw = raw[..usize::from(n)].iter().map(|&ip| ip as usize).collect();
        // Resolved when logged, on the walk's thread.
        let trace = std::backtrace::Backtrace::force_capture();
        let mut kept = MADE.lock().unwrap_or_else(|e| e.into_inner());
        if kept.len() < KEPT {
            kept.push(Made { bytes, frame: crate::frame::current(), raw, trace: Some(trace) });
        }
    }
    let _ = NOTING.try_with(|n| n.set(false));
}

/// A block of `bytes` was let go (or one of that size grown).
pub(crate) fn let_go(bytes: usize) {
    if bytes >= HUGE {
        COUNT[2].fetch_add(1, Relaxed);
        COUNT[3].fetch_add(bytes as u64, Relaxed);
    }
}

/// `module+offset` of a code address.
fn place(ip: usize) -> String {
    let mut module = std::ptr::null_mut();
    // SAFETY: an address, looked up without a reference taken.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            ip as *const u16,
            &mut module,
        )
    } != 0;
    if !found {
        return format!("{ip:#x}");
    }
    let mut name = [0u16; 260];
    // SAFETY: a loaded module and room for its name.
    let len = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    let path = String::from_utf16_lossy(&name[..len]);
    let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
    format!("{file}+{:#x}", ip - module as usize)
}

/// The resolved stack, a frame a piece: `name (file:line)`.
fn named(trace: &std::backtrace::Backtrace) -> String {
    let text = trace.to_string();
    let mut frames: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(at) = line.strip_prefix("at ") {
            let short = at.rsplit(['\\', '/']).next().unwrap_or(at);
            if let Some(last) = frames.last_mut() {
                last.push_str(&format!(" ({short})"));
            }
        } else if let Some((_, name)) = line.split_once(": ") {
            frames.push(name.to_owned());
        }
    }
    frames.join(" <- ")
}

/// A line for each block whose stack is not logged yet, and the counts.
pub(crate) fn lines() -> Vec<String> {
    let [made, made_bytes, gone, gone_bytes] = std::array::from_fn(|i| COUNT[i].load(Relaxed));
    if made == 0 {
        return Vec::new();
    }
    // Taken out to be resolved: resolving takes long the first time (the
    // symbols are read), and the allocator must not wait on the list for it.
    let fresh: Vec<(usize, u64, Vec<usize>, std::backtrace::Backtrace)> = {
        let mut kept = MADE.lock().unwrap_or_else(|e| e.into_inner());
        kept.iter_mut().filter_map(|m| m.trace.take().map(|t| (m.bytes, m.frame, m.raw.clone(), t))).collect()
    };
    let mut out = vec![format!(
        "blocks of {} MB or more from the heap, since the start: {made} made ({} MB), {gone} let go ({} MB); a stack each \
         for the first {KEPT}",
        HUGE >> 20,
        made_bytes >> 20,
        gone_bytes >> 20
    )];
    for (bytes, frame, raw, trace) in fresh {
        let names = named(&trace);
        let places: Vec<String> = raw.iter().map(|&ip| place(ip)).collect();
        out.push(format!(
            "a block of {:.1} MB made at frame {frame}: {} | the frames: {}",
            bytes as f64 / (1 << 20) as f64,
            names,
            places.join(", ")
        ));
    }
    out
}

/// mimalloc ([`crate::copystat`] says why), with the makers of the largest
/// blocks noted.
#[cfg(not(feature = "diagnostics"))]
struct Tracing;

// SAFETY: every call goes to mimalloc unchanged; what is
// noted beside it is noted after.
#[cfg(not(feature = "diagnostics"))]
unsafe impl std::alloc::GlobalAlloc for Tracing {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let at = unsafe { mimalloc::MiMalloc.alloc(layout) };
        if !at.is_null() {
            made(layout.size());
        }
        at
    }

    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let at = unsafe { mimalloc::MiMalloc.alloc_zeroed(layout) };
        if !at.is_null() {
            made(layout.size());
        }
        at
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: std::alloc::Layout) {
        let_go(layout.size());
        // SAFETY: the caller's contract, passed on.
        unsafe { mimalloc::MiMalloc.dealloc(at, layout) };
    }

    unsafe fn realloc(&self, at: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        let moved = unsafe { mimalloc::MiMalloc.realloc(at, layout, size) };
        if !moved.is_null() {
            let_go(layout.size());
            made(size);
        }
        moved
    }
}

#[cfg(not(feature = "diagnostics"))]
#[global_allocator]
static HEAP: Tracing = Tracing;

#[cfg(test)]
mod tests {
    #[test]
    fn a_huge_block_is_logged_with_its_maker_once() {
        #[inline(never)]
        fn make_a_huge_table() -> Vec<u8> {
            Vec::with_capacity(super::HUGE)
        }
        let table = make_a_huge_table();
        drop(table);
        let lines = super::lines();
        assert!(lines[0].contains("made"), "{lines:?}");
        // The places, module and offset; the names only where the symbols
        // could be read (other tests' threads use the same reader).
        let ours = |l: &&String| l.contains("a block of 256.0 MB") && l.contains("+0x");
        assert!(lines.iter().any(|l| ours(&l)), "the maker's frames: {lines:?}");
        assert!(!super::lines().iter().any(|l| ours(&l)), "once");
    }
}
