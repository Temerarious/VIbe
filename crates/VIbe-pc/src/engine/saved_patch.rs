//! Verified startup changes. Rollback adapted from LMB v0.9.0 async_order_ring.rs (GPL-3.0-or-later).

pub(super) struct SavedPatch {
    pub(super) addr: usize,
    pub(super) orig: Vec<u8>,
}

impl SavedPatch {
    /// Restores the original code bytes at `addr` and verifies the readback matches.
    ///
    /// # Safety
    /// Called only pre-title on the single installing thread when rolling back a failed transaction.
    pub(super) unsafe fn restore(&self) -> Result<(), String> {
        use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
        use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let len = self.orig.len();
        if len == 0 {
            return Ok(());
        }
        unsafe {
            let mut old = 0u32;
            if VirtualProtect(self.addr as *const _, len, PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return Err(format!("VirtualProtect RWX failed at {:#x}", self.addr));
            }
            std::ptr::copy_nonoverlapping(self.orig.as_ptr(), self.addr as *mut u8, len);
            let prot_ok = VirtualProtect(self.addr as *const _, len, old, &mut old) != 0;
            let flush_ok =
                FlushInstructionCache(GetCurrentProcess(), self.addr as *const _, len) != 0;
            let readback = std::slice::from_raw_parts(self.addr as *const u8, len);
            if readback != self.orig.as_slice() {
                return Err(format!(
                    "byte restoration verify mismatch at {:#x}",
                    self.addr
                ));
            }
            if !prot_ok || !flush_ok {
                return Err(format!(
                    "post-restore finalize failed at {:#x} (prot_ok={prot_ok}, flush_ok={flush_ok})",
                    self.addr
                ));
            }
        }
        Ok(())
    }
}
