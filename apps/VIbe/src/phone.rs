//! The phone screen for native mods: three functions the executable
//! exports (`build.rs`), found with `GetProcAddress(GetModuleHandleW(NULL),
//! ...)`. A mod hands a picture of the phone's screen and holds it there;
//! while held, the phone's buttons are kept from the title (`VIbe_gpu`'s
//! `phone`).
//!
//! ```c
//! // 512 x 1024 RGBA8, rows top to bottom, sRGB: returns the picture's
//! // number, 0 when `len` is not 512 * 1024 * 4.
//! uint64_t VIbe_phone_give(const uint8_t* pixels, size_t len);
//! // Shows the last picture for `ms` more milliseconds (at most 5000);
//! // 0 hides it now.
//! void VIbe_phone_hold(uint32_t ms);
//! // How many times the picture has gone onto the screen.
//! uint64_t VIbe_phone_painted(void);
//! ```

#![allow(non_snake_case)]

/// Takes a picture for the phone screen ([`VIbe_gpu::phone::give`]).
///
/// # Safety
/// `pixels` points to `len` readable bytes (or is null).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn VIbe_phone_give(pixels: *const u8, len: usize) -> u64 {
    if pixels.is_null() {
        return 0;
    }
    // SAFETY: the caller's promise.
    let pixels = unsafe { std::slice::from_raw_parts(pixels, len) };
    VIbe_gpu::phone::give(pixels)
}

/// Holds the picture on the screen ([`VIbe_gpu::phone::hold`]).
#[unsafe(no_mangle)]
pub extern "C" fn VIbe_phone_hold(ms: u32) {
    VIbe_gpu::phone::hold(ms);
}

/// How many times the picture went onto the screen.
#[unsafe(no_mangle)]
pub extern "C" fn VIbe_phone_painted() -> u64 {
    VIbe_gpu::phone::painted()
}
