//! Hooks in the title's own code (`VIbe_game` names where).
//!
//! The lock hooks (`VIbe_LOCK_HOOKS=1`): the title's lock and unlock of
//! memory the card reads, told to the write watch, which counts what they
//! tell of beside what it finds written. Nothing else changes: each hook
//! calls the title's own function, and the record is read, never written.

use std::sync::atomic::{AtomicUsize, Ordering};

use VIbe_game::locks::{RECORD_ADDRESS, RECORD_MODE, RECORD_SIZE};

/// The title's functions as they were: `fn(record) -> rax`.
type Lock = extern "system" fn(*mut u8) -> u64;

static LOCK: AtomicUsize = AtomicUsize::new(0);
static UNLOCK: AtomicUsize = AtomicUsize::new(0);

/// What a lock record holds: the memory's address, its size, the mode.
///
/// # Safety
/// `record` is the title's lock record, or null.
unsafe fn read(record: *const u8) -> (usize, usize, u8) {
    if record.is_null() {
        return (0, 0, 0);
    }
    // SAFETY: the record's fields, by contract (unaligned reads: the
    // layout is the title's).
    unsafe {
        (
            record.add(RECORD_ADDRESS).cast::<usize>().read_unaligned(),
            record.add(RECORD_SIZE).cast::<u32>().read_unaligned() as usize,
            record.add(RECORD_MODE).read(),
        )
    }
}

extern "system" fn memory_lock(record: *mut u8) -> u64 {
    // SAFETY: set before the detour went in.
    let original: Lock = unsafe { std::mem::transmute(LOCK.load(Ordering::Acquire)) };
    let given = original(record);
    let (at, len) = if given & 0xFF != 0 {
        // SAFETY: the title's record, just filled in by its lock.
        let (at, len, _) = unsafe { read(record) };
        (at, len)
    } else {
        (0, 0)
    };
    VIbe_hle::title_memory_locked(record as usize, at, len);
    given
}

extern "system" fn memory_unlock(record: *mut u8) -> u64 {
    // Before the title's unlock, which may clear the record.
    // SAFETY: the title's record (zeroed by the caller where the lock
    // failed).
    let (at, len, mode) = unsafe { read(record) };
    VIbe_hle::title_memory_unlocked(record as usize, at, len, mode);
    // SAFETY: set before the detour went in.
    let original: Lock = unsafe { std::mem::transmute(UNLOCK.load(Ordering::Acquire)) };
    original(record)
}

/// Whether `VIbe_LOCK_HOOKS` asks for the lock hooks.
pub fn lock_hooks_asked() -> bool {
    std::env::var_os("VIbe_LOCK_HOOKS").is_some_and(|v| v == "1")
}

/// Places the lock hooks in the image at `base` of the build with `hash`;
/// what was placed, for the log.
///
/// # Safety
/// `base` is that image, mapped, and none of its code runs yet.
pub unsafe fn place_lock_hooks(base: usize, size: usize, hash: &str) -> Result<(), String> {
    let hooks = VIbe_game::locks::lock_hooks(hash).ok_or("no offsets of the title's lock and unlock for this build")?;
    for f in [hooks.lock, hooks.unlock] {
        if f.rva + f.entry.len() > size {
            return Err(format!("the image is smaller than the offset {:#x}", f.rva));
        }
    }
    let lock = hooks.lock;
    let unlock = hooks.unlock;
    // SAFETY: by this function's contract; the entries are whole
    // instructions of these functions, compared before anything is written.
    unsafe {
        VIbe_loader::detour::detour(base + lock.rva, lock.entry, lock.rip_relative, memory_lock as Lock as usize, &LOCK)
            .map_err(|e| format!("the lock: {e}"))?;
        VIbe_loader::detour::detour(
            base + unlock.rva,
            unlock.entry,
            unlock.rip_relative,
            memory_unlock as Lock as usize,
            &UNLOCK,
        )
        .map_err(|e| format!("the unlock: {e}"))?;
    }
    VIbe_hle::lock_hooks_placed();
    Ok(())
}

// The heap's statements (`VIbe_HEAP_HOOKS=1`): what the title says it wrote
// of its graphics heap with no lock, counted as the unlocks are.

static WRITE_BACK: AtomicUsize = AtomicUsize::new(0);
static ENQUEUE_LISTS: AtomicUsize = AtomicUsize::new(0);
static ENQUEUE_BATCH: AtomicUsize = AtomicUsize::new(0);

/// The table of the build, and the image's base.
static HEAP: std::sync::OnceLock<(&'static VIbe_game::heap::HeapStatements, usize)> = std::sync::OnceLock::new();

/// A walk's bound where the title gives none: far above what a batch
/// holds, against a wrong offset on a title thread.
const WALK_GUARD: usize = 1 << 16;

/// A field of a title structure.
///
/// # Safety
/// `address` is readable for a `T`.
unsafe fn field<T: Copy>(address: usize) -> T {
    // SAFETY: by the contract.
    unsafe { (address as *const T).read_unaligned() }
}

/// The pages on one chain of each of a batch's entries are stated written:
/// the chain whose head is at `head_at` of an entry and whose link is at
/// `next_at` of a page's record.
///
/// # Safety
/// `batch` is a batch the title passed to an enqueue, alive for the call,
/// or 0.
unsafe fn batch_pages(batch: usize, head_at: usize, next_at: usize) {
    let Some(&(t, image)) = HEAP.get() else { return };
    // SAFETY: the title's globals, written once before any enqueue.
    let (count, page) = unsafe { (field::<u32>(image + t.page_count) as usize, field::<u32>(image + t.page_size) as usize) };
    if batch == 0 || page == 0 {
        return;
    }
    let most = if count == 0 { WALK_GUARD } else { count };
    let (mut entries, mut pages) = (0, 0);
    // SAFETY: by the contract: the batch's entries and their chains of page
    // records, each ending at 0, every link read only when not 0.
    unsafe {
        let mut entry: usize = field(batch + t.batch_entries_at);
        while entry != 0 {
            entries += 1;
            if entries > WALK_GUARD {
                return;
            }
            let mut record: usize = field(entry + head_at);
            while record != 0 {
                pages += 1;
                if pages > most {
                    return;
                }
                let memory: usize = field(record + t.page_memory_at);
                VIbe_hle::title_memory_stated(memory, page, VIbe_hle::Stated::Enqueued);
                record = field(record + next_at);
            }
            entry = field(entry + t.entry_next_at);
        }
    }
}

/// Both chains of a batch being enqueued: the pages it frees and those its
/// contexts took.
///
/// # Safety
/// As [`batch_pages`].
unsafe fn batch_enqueued(batch: usize) {
    let Some(&(t, _)) = HEAP.get() else { return };
    // SAFETY: by the contract.
    unsafe {
        batch_pages(batch, t.entry_freed_at, t.page_next_freed_at);
        batch_pages(batch, t.entry_taken_at, t.page_next_taken_at);
    }
}

extern "system" fn written_back(address: usize, len: usize) -> u64 {
    VIbe_hle::title_memory_stated(address, len, VIbe_hle::Stated::WrittenBack);
    // SAFETY: set before the detour went in.
    let original: extern "system" fn(usize, usize) -> u64 = unsafe { std::mem::transmute(WRITE_BACK.load(Ordering::Acquire)) };
    original(address, len)
}

extern "system" fn lists_enqueued(batch: usize, b: usize, c: usize) -> u64 {
    // SAFETY: the batch the title passed, alive for this call.
    unsafe { batch_enqueued(batch) };
    // SAFETY: set before the detour went in.
    let original: extern "system" fn(usize, usize, usize) -> u64 = unsafe { std::mem::transmute(ENQUEUE_LISTS.load(Ordering::Acquire)) };
    original(batch, b, c)
}

extern "system" fn batch_enqueued_on(queue: usize, batch: usize, c: usize) -> u64 {
    // SAFETY: the batch the title passed, alive for this call.
    unsafe { batch_enqueued(batch) };
    // SAFETY: set before the detour went in.
    let original: extern "system" fn(usize, usize, usize) -> u64 = unsafe { std::mem::transmute(ENQUEUE_BATCH.load(Ordering::Acquire)) };
    original(queue, batch, c)
}

static FLIP: AtomicUsize = AtomicUsize::new(0);
static FLIPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A size past this is no part of the heap: a wrong offset, left out.
const PART_MOST: usize = 1 << 30;

/// At the frame heaps' flip: what the CPU wrote bottom up of each heap it
/// writes so is stated written; and, now and then, the heap's parts by
/// name.
///
/// # Safety
/// `t` is the table of the image at `image`, whose code is at the flip.
unsafe fn flip_stated(t: &VIbe_game::heap::HeapStatements, image: usize) {
    for heap in t.heaps_written {
        // SAFETY: the title's globals, eight bytes per heap each.
        let (base, state) = unsafe { (field::<usize>(image + t.heap_base + 8 * heap), field::<u64>(image + t.heap_state + 8 * heap)) };
        let len = (state as u32) as usize;
        if base != 0 && len != 0 && len < PART_MOST {
            VIbe_hle::title_memory_stated(base, len, VIbe_hle::Stated::Flipped);
        }
    }
    if FLIPS.fetch_add(1, Ordering::Relaxed) % 256 != 8 {
        return;
    }
    let mut parts = Vec::new();
    for heap in 0..6 {
        // SAFETY: the title's globals: 32 bits per heap each, and the
        // heap's buffer slots.
        unsafe {
            let count = (field::<u32>(image + t.heap_counts + 4 * heap) as usize).min(t.heap_buffer_slots);
            let size = field::<u32>(image + t.heap_sizes + 4 * heap) as usize;
            for slot in 0..count {
                let buffer: usize = field(image + t.heap_buffers + t.heap_buffer_stride * heap + 8 * slot);
                if buffer != 0 && size != 0 && size < PART_MOST {
                    parts.push((format!("frame heap {heap}"), buffer, buffer + size));
                }
            }
        }
    }
    for (name, at, size_at) in [("the pool region", t.pool, t.pool_size), ("the transient pool", t.transient, t.transient_size)] {
        // SAFETY: the title's globals, eight bytes each.
        let (from, bytes) = unsafe { (field::<usize>(image + at), field::<u64>(image + size_at) as usize) };
        if from != 0 && bytes != 0 && bytes < PART_MOST {
            parts.push((name.to_owned(), from, from + bytes));
        }
    }
    VIbe_hle::title_heap_parts(parts);
}

extern "system" fn flipping() -> u64 {
    if let Some(&(t, image)) = HEAP.get() {
        // SAFETY: the table of this image, at the flip.
        unsafe { flip_stated(t, image) };
    }
    // SAFETY: set before the detour went in.
    let original: extern "system" fn() -> u64 = unsafe { std::mem::transmute(FLIP.load(Ordering::Acquire)) };
    original()
}

static PLACE: AtomicUsize = AtomicUsize::new(0);
static BUFFER_CREATE: AtomicUsize = AtomicUsize::new(0);
/// The streamer's windows are logged once.
static WINDOWS_TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The streamer's windows as its globals hold them now: A's base, B's base
/// and their size (0: not made yet).
fn streamer_windows() -> (usize, usize, usize) {
    let Some(&(t, image)) = HEAP.get() else { return (0, 0, 0) };
    // SAFETY: the title's globals, eight bytes each, in its image.
    unsafe { (field(image + t.window_a), field(image + t.window_b), field(image + t.window_size)) }
}

/// A streamed resource is placed: its physical chunks are stated written,
/// at window A's address and, when the windows are apart, at B's.
///
/// # Safety
/// `map` is the resource's map the title passed, alive for the call, or 0.
unsafe fn placed_stated(map: usize) {
    if map == 0 {
        return;
    }
    let (a, b, size) = streamer_windows();
    // SAFETY: by the contract: the map's two counts, then its chunks.
    unsafe {
        let (virt, phys) = (field::<u8>(map) as usize, field::<u8>(map + 1) as usize);
        for i in virt..virt + phys {
            let chunk = map + 16 + 24 * i;
            let (to, len): (usize, usize) = (field(chunk + 8), field(chunk + 16));
            if to == 0 || len == 0 || len >= PART_MOST {
                continue;
            }
            VIbe_hle::title_memory_stated(to, len, VIbe_hle::Stated::Placed);
            if a != b && size != 0 && (a..a + size).contains(&to) {
                VIbe_hle::title_memory_stated(to - a + b, len, VIbe_hle::Stated::Placed);
            }
        }
    }
}

extern "system" fn place_written_back(map: usize, b: usize, c: usize) -> u64 {
    // SAFETY: the map the title passed, alive for this call.
    unsafe { placed_stated(map) };
    // SAFETY: set before the detour went in.
    let original: extern "system" fn(usize, usize, usize) -> u64 = unsafe { std::mem::transmute(PLACE.load(Ordering::Acquire)) };
    original(map, b, c)
}

extern "system" fn buffer_created(buffer: usize, init: usize) -> u64 {
    // SAFETY: set before the detour went in.
    let original: extern "system" fn(usize, usize) -> u64 = unsafe { std::mem::transmute(BUFFER_CREATE.load(Ordering::Acquire)) };
    let made = original(buffer, init);
    // Its memory is set only when the making succeeded.
    if let Some(&(t, _)) = HEAP.get()
        && buffer != 0
        && made & 0xFF != 0
    {
        // SAFETY: the buffer object the title passed, its memory just set.
        let memory: usize = unsafe { field(buffer + t.buffer_memory_at) };
        let (a, b, size) = streamer_windows();
        let (in_a, in_b) = (size != 0 && (a..a + size).contains(&memory), size != 0 && (b..b + size).contains(&memory));
        let other = match (in_a, in_b) {
            _ if a == b => None,
            (true, _) => Some(memory - a + b),
            (_, true) => Some(memory - b + a),
            _ => None,
        };
        if (in_a || in_b) && !WINDOWS_TOLD.swap(true, Ordering::Relaxed) {
            println!("the streamer's windows: A (the CPU's) {a:#x}, B (the GPU's) {b:#x}, {size:#x} bytes each; the first buffer made in them at {memory:#x}");
        }
        VIbe_hle::title_buffer_made(memory, in_a || in_b, other);
    }
    made
}

/// Whether `VIbe_HEAP_HOOKS` asks for the hooks of the heap's statements.
pub fn heap_hooks_asked() -> bool {
    std::env::var_os("VIbe_HEAP_HOOKS").is_some_and(|v| v == "1")
}

/// Places the hooks of the heap's statements in the image at `base` of the
/// build with `hash`.
///
/// # Safety
/// `base` is that image, mapped, and none of its code runs yet.
pub unsafe fn place_heap_hooks(base: usize, size: usize, hash: &str) -> Result<(), String> {
    let t = VIbe_game::heap::heap_statements(hash).ok_or("no offsets of the heap's statements for this build")?;
    let placed: [(&str, VIbe_game::locks::Function, usize, &AtomicUsize); 6] = [
        ("the flip", t.flip, flipping as extern "system" fn() -> u64 as usize, &FLIP),
        ("the write-back", t.write_back, written_back as extern "system" fn(usize, usize) -> u64 as usize, &WRITE_BACK),
        ("the lists' enqueue", t.enqueue_lists, lists_enqueued as extern "system" fn(usize, usize, usize) -> u64 as usize, &ENQUEUE_LISTS),
        ("the batch's enqueue", t.enqueue_batch, batch_enqueued_on as extern "system" fn(usize, usize, usize) -> u64 as usize, &ENQUEUE_BATCH),
        ("the streamer's place", t.place, place_written_back as extern "system" fn(usize, usize, usize) -> u64 as usize, &PLACE),
        ("the buffer's making", t.buffer_create, buffer_created as extern "system" fn(usize, usize) -> u64 as usize, &BUFFER_CREATE),
    ];
    for (_, f, ..) in &placed {
        if f.rva + f.entry.len() > size {
            return Err(format!("the image is smaller than the offset {:#x}", f.rva));
        }
    }
    let globals = [t.page_size, t.page_count, t.heap_base + 48, t.heap_state + 48, t.heap_buffers + 6 * t.heap_buffer_stride, t.heap_sizes + 24, t.heap_counts + 24, t.pool_size + 8, t.transient_size + 8, t.window_a + 8, t.window_size + 8, t.window_b + 8];
    if globals.iter().any(|&g| g + 8 > size) {
        return Err("the image is smaller than the heap's globals".into());
    }
    let _ = HEAP.set((t, base));
    for (what, f, hook, original) in placed {
        // SAFETY: by this function's contract; the entries are whole
        // instructions of these functions, compared before anything is
        // written.
        unsafe { VIbe_loader::detour::detour(base + f.rva, f.entry, f.rip_relative, hook, original) }.map_err(|e| format!("{what}: {e}"))?;
    }
    VIbe_hle::heap_hooks_placed();
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_record_is_read_where_the_title_keeps_its_fields() {
        let mut record = [0u8; 0x40];
        record[..8].copy_from_slice(&0x1_2345_6000usize.to_le_bytes());
        record[0x18..0x1C].copy_from_slice(&0x2_0000u32.to_le_bytes());
        record[0x3C] = 4;
        // SAFETY: a record of the title's layout.
        assert_eq!(unsafe { super::read(record.as_ptr()) }, (0x1_2345_6000, 0x2_0000, 4));
        // SAFETY: null is allowed.
        assert_eq!(unsafe { super::read(std::ptr::null()) }, (0, 0, 0));
    }
}
