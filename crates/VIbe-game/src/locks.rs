//! Where the title opens and closes its windows for writing memory the GPU
//! reads: a lock points a record of the caller's at a buffer's or a
//! texture's memory, the title writes it, and the unlock closes the window.
//! Hooked to learn which memory the title says it wrote
//! (`VIbe_LOCK_HOOKS=1`), set beside what the write watch and the guards
//! find (`VIbe_gpu::title_memory_unlocked`).
//!
//! The offsets and the record's layout are the ones a VTLE build
//! (GPL-3.0; credit to the VTLE Project teams) found for this build (its `Pieces::lock`
//! and `WcHeapWrites::unlock`). The names are ours.

/// A title function to detour.
#[derive(Debug, Clone, Copy)]
pub struct Function {
    /// Its offset in the image.
    pub rva: usize,
    /// Its first whole instructions, five bytes or more: what the detour's
    /// jump displaces, compared with the image before anything is written.
    pub entry: &'static [u8],
    /// Offsets in `entry` of the 32-bit displacements of RIP-relative
    /// operands.
    pub rip_relative: &'static [usize],
}

/// The lock and the unlock of one build.
#[derive(Debug, Clone, Copy)]
pub struct LockHooks {
    /// BLAKE3 of the original executable, hex.
    pub blake3: &'static str,
    /// `memory_lock(record) -> byte`: points the record at the memory
    /// (non-zero when it did). The ring buffers' lock for writing sets the
    /// record and jumps here, so this one sees both.
    pub lock: Function,
    /// `memory_unlock(record)`: the end of every window; called even when
    /// the lock failed (the caller zeroed the record).
    pub unlock: Function,
}

/// The lock record, at the first argument of both: offsets of the memory's
/// address (eight bytes), its size (four) and the mode (one, the caller's).
pub const RECORD_ADDRESS: usize = 0;
pub const RECORD_SIZE: usize = 0x18;
pub const RECORD_MODE: usize = 0x3C;

/// The modes: read, write, read and write, write the whole anew, write
/// what the card is not reading. All but the first write.
pub const MODE_READ: u8 = 1;
pub const MODE_WRITE: u8 = 2;
pub const MODE_READ_WRITE: u8 = 3;
pub const MODE_DISCARD: u8 = 4;
pub const MODE_NO_OVERWRITE: u8 = 5;

const HOOKS: &[LockHooks] = &[LockHooks {
    blake3: "780e12cd9cd4766451cac342d9a53686d829c702f78d60c1a563fd79626e1da1",
    lock: Function {
        rva: 0x512_1690,
        // Three pushes.
        entry: &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55],
        rip_relative: &[],
    },
    unlock: Function {
        rva: 0x4E8_ABE0,
        // The record kept in r8, the load of its +0x10.
        entry: &[0x49, 0x89, 0xC8, 0x48, 0x8B, 0x49, 0x10],
        rip_relative: &[],
    },
}];

/// The lock hooks of the build with this BLAKE3 hash, if we have them.
pub fn lock_hooks(blake3_hex: &str) -> Option<&'static LockHooks> {
    HOOKS.iter().find(|h| h.blake3.eq_ignore_ascii_case(blake3_hex))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_retail_build_has_them_and_another_does_not() {
        let retail = crate::KNOWN_BUILDS[0].blake3;
        let hooks = super::lock_hooks(retail).expect("the retail build's");
        assert!(hooks.lock.entry.len() >= 5 && hooks.unlock.entry.len() >= 5);
        assert!(super::lock_hooks(&"0".repeat(64)).is_none());
    }
}
