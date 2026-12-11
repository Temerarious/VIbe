//! Where the title says a range of its graphics heap is written, without a
//! lock: the write-back of a range of cached memory, and the enqueue of a
//! batch of lists, whose pages of the transient pool are final then.
//! Hooked to count how much of what the write watch and the guards find
//! written these tell of (`VIbe_HEAP_HOOKS=1`,
//! `VIbe_gpu::title_memory_stated`). The lock and the unlock
//! (`crate::locks`) tell of one page in fourteen; most of the rest lies in
//! the graphics heap, which the title writes with no lock.
//!
//! The offsets and the layouts are the ones a VTLE project build
//! (GPL-3.0-or-later) found for this build. The names are ours.

use crate::locks::Function;

/// The statements of one build.
#[derive(Debug, Clone, Copy)]
pub struct HeapStatements {
    /// BLAKE3 of the original executable, hex.
    pub blake3: &'static str,
    /// `write_back(address, len) -> u64`: `[address, address + len)` is
    /// final at the call. The frame heaps' write-back job calls it with
    /// what the CPU wrote of each.
    pub write_back: Function,
    /// `enqueue_lists(batch, ..) -> u64`: the graphics queue's enqueue. At
    /// its entry the pages of the batch's entries are final.
    pub enqueue_lists: Function,
    /// `enqueue_batch(queue, batch, ..) -> u64`: the compute queues'
    /// enqueue; the same pages.
    pub enqueue_batch: Function,
    /// `flip()`: moves each frame heap to its next buffer. At its entry the
    /// bases and cursors of the ending frame still stand.
    pub flip: Function,
    /// The frame heaps as the title's globals hold them (offsets in the
    /// image): per heap (0 to 5) the current buffer's base (eight bytes);
    /// its state (eight bytes, the low half the bottom cursor in bytes from
    /// the base); its buffers (`heap_buffer_slots` of eight bytes,
    /// `heap_buffer_stride` apart per heap; 0: none); its size and its count
    /// of buffers (32 bits each).
    pub heap_base: usize,
    pub heap_state: usize,
    pub heap_buffers: usize,
    pub heap_buffer_stride: usize,
    pub heap_buffer_slots: usize,
    pub heap_sizes: usize,
    pub heap_counts: usize,
    /// The heaps the CPU writes bottom up.
    pub heaps_written: [usize; 3],
    /// The pool region's address and size (eight bytes each), and the
    /// transient pool's.
    pub pool: usize,
    pub pool_size: usize,
    pub transient: usize,
    pub transient_size: usize,
    /// Offset in the image of the transient pool's page count and page
    /// size (32 bits each), written once when the pool is made.
    pub page_count: usize,
    pub page_size: usize,
    /// In a batch: its first entry (a pointer). In an entry: the next
    /// entry, the head of its chain of freed pages and the head of its
    /// chain of pages taken while it was its context's newest (pointers;
    /// every chain ends at 0).
    pub batch_entries_at: usize,
    pub entry_next_at: usize,
    pub entry_freed_at: usize,
    pub entry_taken_at: usize,
    /// In a page's record: the next on the freed chain, the next on the
    /// taken chain, and the page's memory.
    pub page_next_freed_at: usize,
    pub page_next_taken_at: usize,
    pub page_memory_at: usize,
    /// `place_written_back(map)`: the end of every place of a streamed
    /// resource, once it is built; its physical chunks are final then.
    /// The map: byte +0 the count of virtual chunks, +1 of physical
    /// ones; from +16 the chunks, 24 bytes each (source, destination,
    /// size: eight bytes each), the physical after the virtual. A
    /// destination is an address in the streamer's window A.
    pub place: Function,
    /// `buffer_create(buffer, init) -> byte`: gives a buffer object its
    /// memory, at `buffer_memory_at` when it returns.
    pub buffer_create: Function,
    pub buffer_memory_at: usize,
    /// Offsets in the image of the streamer's windows: A's base (the
    /// CPU's), their size, B's base (the GPU's); eight bytes each.
    pub window_a: usize,
    pub window_size: usize,
    pub window_b: usize,
}

const STATEMENTS: &[HeapStatements] = &[HeapStatements {
    blake3: "780e12cd9cd4766451cac342d9a53686d829c702f78d60c1a563fd79626e1da1",
    // The last byte's address worked out from both arguments.
    write_back: Function { rva: 0x4E4_B670, entry: &[0x48, 0x8D, 0x44, 0x0A, 0xFF], rip_relative: &[] },
    // Three pushes.
    enqueue_lists: Function { rva: 0x2A_42D0, entry: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55], rip_relative: &[] },
    // Three pushes.
    enqueue_batch: Function { rva: 0x60_7530, entry: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55], rip_relative: &[] },
    // The load of a byte of the title's, RIP-relative.
    flip: Function { rva: 0x267_84B0, entry: &[0x0F, 0xB6, 0x05, 0x4D, 0x5E, 0x13, 0x05], rip_relative: &[3] },
    heap_base: 0x77A_E310,
    heap_state: 0x77A_E340,
    heap_buffers: 0x77A_E1D0,
    heap_buffer_stride: 0x18,
    heap_buffer_slots: 3,
    heap_sizes: 0x77A_E260,
    heap_counts: 0x77A_E280,
    heaps_written: [1, 2, 3],
    pool: 0x77A_E390,
    pool_size: 0x77A_E398,
    transient: 0x75D_F1B8,
    transient_size: 0x75D_F1D0,
    page_count: 0x75D_F1C8,
    page_size: 0x75D_F1CC,
    batch_entries_at: 0x58,
    entry_next_at: 0x70,
    entry_freed_at: 0x68,
    entry_taken_at: 0x60,
    page_next_freed_at: 0x38,
    page_next_taken_at: 0x30,
    page_memory_at: 0x10,
    // The load of window A's base, RIP-relative.
    place: Function { rva: 0x50F_75C0, entry: &[0x48, 0x8B, 0x05, 0xF9, 0x64, 0xD2, 0x04], rip_relative: &[3] },
    // Three pushes.
    buffer_create: Function { rva: 0x6_DC20, entry: &[0x41, 0x57, 0x41, 0x56, 0x56], rip_relative: &[] },
    buffer_memory_at: 0x18,
    window_a: 0x9E1_DAC0,
    window_size: 0x9E1_DAC8,
    window_b: 0x9E1_DAD0,
}];

/// The heap's statements of the build with this BLAKE3 hash, if we have
/// them.
pub fn heap_statements(blake3_hex: &str) -> Option<&'static HeapStatements> {
    STATEMENTS.iter().find(|h| h.blake3.eq_ignore_ascii_case(blake3_hex))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_retail_build_has_them_and_another_does_not() {
        let retail = crate::KNOWN_BUILDS[0].blake3;
        let s = super::heap_statements(retail).expect("the retail build's");
        for f in [s.write_back, s.enqueue_lists, s.enqueue_batch, s.flip, s.place, s.buffer_create] {
            assert!(f.entry.len() >= 5);
        }
        assert!(super::heap_statements(&"0".repeat(64)).is_none());
    }
}
