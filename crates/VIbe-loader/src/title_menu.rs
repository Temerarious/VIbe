//! The title's own Graphics tab in its settings menu (`VIbe_TITLE_MENU=1`,
//! off without it; Experimental!).
//!
//! The console build has the whole PC page of settings (adapter, output,
//! triple buffering, vsync, async compute, BVH quality, every quality level)
//! but never adds its tab. Where it registers its tabs (Controls, Gameplay,
//! Display, ...) the call that registers Display is sent to code of ours,
//! which registers Display and then Graphics with the same function. The
//! page's English labels are not in the console's text, so the title's text
//! lookup gets a fallback: what it finds always wins, and only where it finds
//! nothing is one of our labels given (the tab, its sections, its rows and
//! the quality level names).
//!
//! A value changed on that page goes through the title's own settings code,
//! so it is saved and applied as a menu change is (a setting changed in a
//! menu gets its bit, and is applied from then on).
//!
//! Build [`BUILD`], image offsets. The method, its sites and the ids are from
//! a VTLE build's notes (credit to The VTLE Project Umbrella); the code and the
//! labels are our own. Every site's bytes are compared before anything is
//! written: another build is left alone and said so.

/// The build the offsets are for: its key ([`crate::build_key`]).
pub const BUILD: &str = crate::title_settings::BUILD;

/// The tab registration's Display call: `lea rdx,[rsp+44h]; mov rcx,rsi;
/// mov r8d,..; mov r9d,..; mov [rsp+20h],edi; mov dword [rdx],<Display>;
/// call +0x23A5790`.
const DISPLAY_SETUP: usize = 0x23A_5647;
const DISPLAY_SETUP_BYTES: [u8; 35] = [
    0x48, 0x8D, 0x54, 0x24, 0x44, 0x48, 0x89, 0xF1, 0x41, 0xB8, 0x47, 0x2A, 0xD8, 0x17, 0x41, 0xB9, 0x17, 0xA7, 0x99, 0xC3,
    0x89, 0x7C, 0x24, 0x20, 0xC7, 0x02, 0xF1, 0x18, 0xB1, 0x8C, 0xE8, 0x26, 0x01, 0x00, 0x00,
];
/// Where in it the `call` is.
const DISPLAY_CALL: usize = 30;
/// The function that registers a tab: (menu, &category, name, title, layout).
const REGISTER_TAB: usize = 0x23A_5790;

/// The text lookup: (table, id, ..) -> the entry, or null. Its first
/// instructions: `push r15; push r14; push r13; push r12; push rsi; push rdi;
/// push rbp; push rbx; sub rsp,78h; vmovdqa [rsp+60h],xmm6`.
const TEXT_LOOKUP: usize = 0x375_80D0;
const TEXT_HEAD: [u8; 22] = [
    0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x78, 0xC5, 0xF9, 0x7F, 0x74,
    0x24, 0x60,
];
/// What the detour moves: the first three pushes, six bytes.
const TEXT_DISPLACED: usize = 6;

/// The Graphics tab's category, name and title ids, and the plain list layout.
const CAT_GRAPHICS: u32 = 0x7A62_CA2D;
const NAME_GRAPHICS: u32 = 0xBC09_8ED9;
const TITLE_GRAPHICS: u32 = 0x9A46_CDB1;
const LAYOUT_LIST: u32 = 0xE4DF_46D5;

/// Whether the tab is asked for.
pub fn asked() -> bool {
    std::env::var("VIbe_TITLE_MENU").is_ok_and(|v| v.trim() == "1")
}

/// Our labels, by the title's text id, in order of id (looked up by halves).
/// The text ends in a NUL, as the title reads it.
static LABELS: &[(u32, &str)] = &[
    (0x0026e7f8, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x0406ae28, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x053f8e3b, "Contact Shadow Quality\0"),
    (0x06127053, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x0651dd7e, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x07baef5d, "One of the title's own graphics settings.\0"),
    (0x0a002f12, "Terrain Shadow Quality\0"),
    (0x0b25dfcf, "FSR Quality\0"),
    (0x0bd3a384, "Water Lighting Quality\0"),
    (0x0bf61c5c, "Upscaling\0"),
    (0x0e57fd01, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x0f986bb4, "Tessellation\0"),
    (0x104ac344, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x133ddf31, "One of the title's own graphics settings.\0"),
    (0x1501c237, "Ray-Traced Sun Shadows\0"),
    (0x17ff61df, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x1861e5a6, "Frame Rate Target\0"),
    (0x18ec72d6, "A display setting of the title's own PC menu.\0"),
    (0x19c1ad65, "Texture Filtering\0"),
    (0x1a2c3409, "Special\0"),
    (0x1c34418e, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x1e97cf85, "FSR Sharpening\0"),
    (0x21ea1218, "Alpha Transmission\0"),
    (0x2282abf1, "Grass Shadows\0"),
    (0x24682e0b, "One of the title's own graphics settings.\0"),
    (0x24cb1f6c, "Water Reflection Quality\0"),
    (0x24e6fd43, "Ray-Traced Local Shadows\0"),
    (0x28a43c76, "Video\0"),
    (0x29c39892, "One of the title's own graphics settings.\0"),
    (0x29cb2e71, "Damage Models\0"),
    (0x2aa5adda, "Grass Detail Distance\0"),
    (0x2e08b6ee, "A display setting of the title's own PC menu.\0"),
    (0x2fe9195e, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x328dc9f4, "BVH Quality (Ray Tracing)\0"),
    (0x32acbb73, "Deep Surface Quality\0"),
    (0x3591e44e, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x3a79f82a, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x3df56743, "Water Refraction Quality\0"),
    (0x3e8c994e, "Hair Quality\0"),
    (0x3fd45547, "Lighting Quality\0"),
    (0x41f72f8c, "One of the title's own graphics settings.\0"),
    (0x43998925, "Triple Buffering\0"),
    (0x479c9364, "Vehicle Detail Distance\0"),
    (0x4b91c0f1, "Wave Simulation Quality\0"),
    (0x4c716b1d, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x4cad0abe, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x4cc0bc67, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x4d021b51, "Particle Lighting Quality\0"),
    (0x4d14a412, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x4e4c6a04, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x50a5e9c8, "Ultra\0"),
    (0x51b058b3, "Monitor\0"),
    (0x544b440f, "Particle Quality\0"),
    (0x588b587f, "Global Illumination Quality\0"),
    (0x58c6a7b7, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x5c7bb3e9, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x5c989df7, "Medium\0"),
    (0x601b87d8, "Parallax Occlusion Quality\0"),
    (0x64b67320, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x6834d987, "Particle Shadows\0"),
    (0x6896de76, "Ambient Lighting Quality\0"),
    (0x690e11f7, "A display setting of the title's own PC menu.\0"),
    (0x6abac474, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x6bf143e4, "Refresh Rate\0"),
    (0x70a9f115, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x727fc65c, "Quality Preset\0"),
    (0x73c258a0, "Soft Shadows\0"),
    (0x7444526c, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x75c70485, "Scattering Volume Quality\0"),
    (0x75f80ed6, "One of the title's own graphics settings.\0"),
    (0x78f76acc, "Texture Quality\0"),
    (0x79fb2767, "Fur Quality\0"),
    (0x7eb728dd, "Ray-Traced Distant Light Shadows\0"),
    (0x82cba269, "Local Light Shadow Quality\0"),
    (0x89163eb1, "Sun Shadow Quality\0"),
    (0x893e9ed3, "Volumetrics Quality\0"),
    (0x8956da84, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x8a446cc3, "Volumetrics Raymarch Quality\0"),
    (0x8d01bf56, "One of the title's own graphics settings.\0"),
    (0x8df88222, "Hair Simulation Quality\0"),
    (0x8ef0e277, "Ray-Traced Dynamic Shadows\0"),
    (0x9016bdb5, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x949a6d1e, "Temporal Anti-Aliasing\0"),
    (0x965f44b5, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x975c4ddd, "A display setting of the title's own PC menu.\0"),
    (0x978155a1, "Map Anti-Aliasing\0"),
    (0x9a46cdb1, "Graphics\0"),
    (0x9c1cc48d, "High\0"),
    (0x9c47ea42, "Terrain Quality\0"),
    (0x9d5c3548, "One of the title's own graphics settings.\0"),
    (0x9e79b35c, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0x9fc86f40, "Sharpening\0"),
    (0xa16c8c72, "One of the title's own graphics settings.\0"),
    (0xa1783cb0, "Tree Tessellation\0"),
    (0xa7f09a54, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xaa793d00, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xaadb87cf, "Volumetrics Lighting Quality\0"),
    (0xac7dca88, "Distant Terrain Shadow Quality\0"),
    (0xaf06fc15, "One of the title's own graphics settings.\0"),
    (0xb287b54a, "Resolution\0"),
    (0xb5203db4, "One of the title's own graphics settings.\0"),
    (0xb95fc799, "Level of Detail Scale\0"),
    (0xb96bda6d, "Mirror Quality\0"),
    (0xba2b2657, "Tree Quality\0"),
    (0xbc823ad0, "One of the title's own graphics settings.\0"),
    (0xbed60833, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xc43d3b9f, "Water Quality\0"),
    (0xc4631129, "One of the title's own graphics settings.\0"),
    (0xc527c1e7, "Decal Quality\0"),
    (0xc7506fee, "Custom\0"),
    (0xca83aa05, "Water Tessellation Quality\0"),
    (0xcb87dff1, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xcd676af6, "Reflection Quality\0"),
    (0xcf769761, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xd06f3e3c, "A display setting of the title's own PC menu.\0"),
    (0xd1968c6c, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xd1ccb6de, "Async Compute\0"),
    (0xd4f738df, "Low\0"),
    (0xd56256b3, "A display setting of the title's own PC menu.\0"),
    (0xd5c4a187, "Water Simulation Quality\0"),
    (0xd68324f2, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xd8227d6b, "One of the title's own graphics settings.\0"),
    (0xd9331a9f, "A display setting of the title's own PC menu.\0"),
    (0xda15102a, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xdb358169, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xdbb50da8, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xe0b5f504, "Foliage Shadow Quality\0"),
    (0xe0fd16f8, "Long Shadows\0"),
    (0xe195934b, "Advanced Graphics\0"),
    (0xe79c3f8f, "Tinted Shadows\0"),
    (0xe8f5471e, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xee794b6c, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xf3ad0f6f, "The title's own level for this. A lower level is usually less work for the card.\0"),
    (0xf45efb84, "One of the title's own graphics settings.\0"),
    (0xf77d32f9, "Hair Memory Budget\0"),
    (0xfa0f3db5, "Skin Scattering Quality\0"),
    (0xfb0e70c2, "VSync\0"),
    (0xff7f05de, "Graphics Card\0"),
    (0xffeb863e, "The title's own level for this. A lower level is usually less work for the card.\0"),
];

#[cfg(test)]
fn label(id: u32) -> Option<&'static str> {
    LABELS.binary_search_by_key(&id, |&(k, _)| k).ok().map(|i| LABELS[i].1)
}

/// The shape of the title's text entry, as its readers use it: a table of six
/// functions (let go; the text into a 32-byte result, its pointer at +0x18;
/// four flags), then our own field, the text.
#[repr(C)]
struct Entry {
    calls: &'static EntryCalls,
    text: *const u8,
}

#[repr(C)]
struct EntryCalls {
    drop: extern "system" fn(*const Entry),
    text: extern "system" fn(*const Entry, u8, *mut u8) -> u8,
    flags: [extern "system" fn(*const Entry) -> u8; 4],
}

// SAFETY: never changed once made; it points at static text only.
unsafe impl Sync for Entry {}
// SAFETY: the same.
unsafe impl Send for Entry {}

extern "system" fn entry_drop(_: *const Entry) {}

extern "system" fn entry_text(this: *const Entry, _form: u8, out: *mut u8) -> u8 {
    if this.is_null() || out.is_null() {
        return 0;
    }
    // SAFETY: the title's readers pass a 32-byte result; the text's pointer
    // goes at +0x18.
    unsafe { out.add(0x18).cast::<*const u8>().write_unaligned((*this).text) };
    1
}

extern "system" fn entry_flag(_: *const Entry) -> u8 {
    0
}

static CALLS: EntryCalls = EntryCalls { drop: entry_drop, text: entry_text, flags: [entry_flag; 4] };

/// One entry for each label, made once.
fn entries() -> &'static [Entry] {
    static MADE: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| LABELS.iter().map(|&(_, t)| Entry { calls: &CALLS, text: t.as_ptr() }).collect())
}

/// Our entry for text id `id`, or null.
fn fallback(id: u32) -> *const Entry {
    match LABELS.binary_search_by_key(&id, |&(k, _)| k) {
        Ok(i) => &entries()[i],
        Err(_) => std::ptr::null(),
    }
}

/// Whether the title's settings menu has been built since the start (its
/// tabs registered): from then on the player may have changed a setting
/// (`crate::title_levels`).
pub static OPENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
pub(crate) mod place {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static REGISTER: AtomicUsize = AtomicUsize::new(0);
    static LOOKUP: AtomicUsize = AtomicUsize::new(0);
    static FALLBACKS: AtomicUsize = AtomicUsize::new(0);

    type Register = unsafe extern "system" fn(*mut u8, *mut u32, u32, u32, u32) -> u64;
    type Lookup = unsafe extern "system" fn(usize, usize, usize, usize) -> *const u8;

    /// In place of the Display call: Display as the title asked, then Graphics.
    unsafe extern "system" fn register_tabs(menu: *mut u8, category: *mut u32, name: u32, title: u32, layout: u32) -> u64 {
        // SAFETY: the title's own function, called as the title calls it.
        let register: Register = unsafe { std::mem::transmute::<usize, Register>(REGISTER.load(Ordering::Acquire)) };
        // SAFETY: the same.
        let back = unsafe { register(menu, category, name, title, layout) };
        let mut graphics = CAT_GRAPHICS;
        // SAFETY: the same, with the Graphics tab's ids and a local category.
        unsafe { register(menu, &mut graphics, NAME_GRAPHICS, TITLE_GRAPHICS, LAYOUT_LIST) };
        OPENED.store(true, Ordering::Release);
        tracing::info!("title menu: the Graphics tab is registered after Display");
        back
    }

    /// The text lookup: the title's answer, else ours.
    unsafe extern "system" fn lookup(table: usize, id: usize, a: usize, b: usize) -> *const u8 {
        // SAFETY: the title's function as it was, with its own arguments.
        let original: Lookup = unsafe { std::mem::transmute::<usize, Lookup>(LOOKUP.load(Ordering::Acquire)) };
        // SAFETY: the same.
        let found = unsafe { original(table, id, a, b) };
        if !found.is_null() {
            return found;
        }
        let ours = fallback(id as u32);
        if !ours.is_null() && FALLBACKS.fetch_add(1, Ordering::Relaxed) == 0 {
            tracing::info!("title menu: the first label of ours given ({:#x})", id as u32);
        }
        ours.cast()
    }

    /// A page near the image with `jmp [rip+0]; <to>`, for a `call rel32`.
    pub(crate) unsafe fn relay(near: usize, to: usize) -> Result<usize, String> {
        use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
        use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READ, VirtualProtect};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let page = crate::tls::near(near, 0).map_err(|e| e.to_string())? as usize;
        let mut code = vec![0xFF, 0x25, 0, 0, 0, 0];
        code.extend_from_slice(&(to as u64).to_le_bytes());
        // SAFETY: our fresh writable page, then made executable.
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), page as *mut u8, code.len());
            let mut old = 0u32;
            if VirtualProtect(page as *const _, 4096, PAGE_EXECUTE_READ, &mut old) == 0 {
                return Err("the relay page could not be made executable".into());
            }
            FlushInstructionCache(GetCurrentProcess(), page as *const _, code.len());
        }
        Ok(page)
    }

    /// Writes `new` at `at` in the title's code.
    pub(crate) unsafe fn write_code(at: usize, new: &[u8]) -> Result<(), String> {
        use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
        use windows_sys::Win32::System::Memory::{PAGE_EXECUTE_READWRITE, VirtualProtect};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut old = 0u32;
        // SAFETY: the title's mapped code, no thread of it running yet; the
        // protection is put back.
        unsafe {
            if VirtualProtect(at as *const _, new.len(), PAGE_EXECUTE_READWRITE, &mut old) == 0 {
                return Err("the code could not be made writable".into());
            }
            std::ptr::copy_nonoverlapping(new.as_ptr(), at as *mut u8, new.len());
            VirtualProtect(at as *const _, new.len(), old, &mut old);
            FlushInstructionCache(GetCurrentProcess(), at as *const _, new.len());
        }
        Ok(())
    }

    /// Both sites are checked first; then the text fallback goes in, then the
    /// tab, so the tab never shows without its labels.
    pub unsafe fn place(base: usize, size: usize) -> Result<(), String> {
        if DISPLAY_SETUP + DISPLAY_SETUP_BYTES.len() > size || TEXT_LOOKUP + TEXT_HEAD.len() > size {
            return Err("the image is smaller than the menu's offsets".into());
        }
        let setup = base + DISPLAY_SETUP;
        let text = base + TEXT_LOOKUP;
        // SAFETY: the image's mapped code.
        let (now_setup, now_text) = unsafe {
            (
                std::slice::from_raw_parts(setup as *const u8, DISPLAY_SETUP_BYTES.len()),
                std::slice::from_raw_parts(text as *const u8, TEXT_HEAD.len()),
            )
        };
        if now_setup != DISPLAY_SETUP_BYTES || now_text != TEXT_HEAD {
            return Err("the menu's code is not the code these offsets are for".into());
        }
        REGISTER.store(base + REGISTER_TAB, Ordering::Release);
        // SAFETY: the start of the text lookup, six bytes of whole pushes with
        // nothing relative and no branch into them; the hook has its shape.
        unsafe {
            crate::detour::detour(text, &TEXT_HEAD[..TEXT_DISPLACED], &[], lookup as *const () as usize, &LOOKUP)
                .map_err(|e| format!("the text fallback: {e}"))?;
        }
        let call = setup + DISPLAY_CALL;
        // SAFETY: a page of ours near the image; then the call's displacement.
        unsafe {
            let relay = relay(call, register_tabs as *const () as usize)?;
            let rel = i32::try_from(relay as i64 - (call + 5) as i64).map_err(|_| "the relay is out of reach".to_string())?;
            let mut new = [0xE8u8, 0, 0, 0, 0];
            new[1..].copy_from_slice(&rel.to_le_bytes());
            write_code(call, &new)?;
        }
        Ok(())
    }
}

/// Puts the Graphics tab in the title's settings menu, for the title mapped at
/// `base` (`size` bytes) from the executable whose BLAKE3 is `hash` (hex).
/// `Ok(false)`: not asked for. `Err`: not this build, or a site differs;
/// nothing is changed then, but for a text fallback that gives labels only
/// where the title has none.
///
/// # Safety
///
/// `base` is the start of the mapped image of that executable, which stays
/// mapped while the title runs, and none of its code has run yet.
#[cfg(windows)]
pub unsafe fn start(base: usize, size: usize, hash: &str) -> Result<bool, String> {
    if !asked() {
        return Ok(false);
    }
    if crate::build_key(hash) != BUILD {
        return Err("no offsets of the title's menu for this build".into());
    }
    // SAFETY: by the caller's contract.
    unsafe { place::place(base, size) }?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_in_order_and_end_in_a_nul() {
        assert!(LABELS.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(LABELS.iter().all(|(_, t)| t.ends_with('\0') && t.len() > 1));
    }

    #[test]
    fn the_tab_and_its_levels_have_labels() {
        assert_eq!(label(TITLE_GRAPHICS), Some("Graphics\0"));
        assert_eq!(label(0xD4F7_38DF), Some("Low\0"));
        assert_eq!(label(0x328D_C9F4), Some("BVH Quality (Ray Tracing)\0"));
        assert_eq!(label(0x1234_5678), None);
    }

    #[test]
    fn an_entry_gives_its_text_at_0x18() {
        let e = fallback(TITLE_GRAPHICS);
        assert!(!e.is_null());
        let mut out = [0u8; 32];
        // SAFETY: our static entry.
        let ok = unsafe { ((*e).calls.text)(e, 0, out.as_mut_ptr()) };
        assert_eq!(ok, 1);
        let p = usize::from_le_bytes(out[0x18..0x20].try_into().unwrap()) as *const u8;
        // SAFETY: the static label.
        let text = unsafe { std::ffi::CStr::from_ptr(p.cast()) };
        assert_eq!(text.to_str().unwrap(), "Graphics");
        assert!(fallback(0x1234_5678).is_null());
    }

    #[test]
    fn the_call_in_the_display_setup_goes_to_register_tab() {
        let rel = i32::from_le_bytes(DISPLAY_SETUP_BYTES[DISPLAY_CALL + 1..DISPLAY_CALL + 5].try_into().unwrap());
        assert_eq!(DISPLAY_SETUP_BYTES[DISPLAY_CALL], 0xE8);
        assert_eq!((DISPLAY_SETUP + DISPLAY_CALL + 5) as i64 + rel as i64, REGISTER_TAB as i64);
    }
}
