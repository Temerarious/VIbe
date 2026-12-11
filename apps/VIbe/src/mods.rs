//! Mods: other people's programs loaded beside the title (`VIbe_MODS`).
//!
//! `VIbe_MODS` names folders, `;` between them (the launcher names the
//! folders of the mods turned on for the title). Every `.dll` and `.asi`
//! file in them, at most three folders deep, is loaded into this process
//! once the title's program is mapped and before any of its code runs, as
//! the builds with a mods folder do. Without the switch nothing here runs.
//!
//! A mod is a program: it runs with everything this process can do. VIbe
//! does not look into it. What it finds: the title's program is not the
//! process's own (`GetModuleHandle(NULL)` is VIbe); its base and size are
//! given in `VIbe_TITLE_BASE` and `VIbe_TITLE_SIZE` (hex), set before the
//! first mod is loaded.

use std::path::{Path, PathBuf};

/// The folders `VIbe_MODS` names.
pub fn asked() -> Vec<PathBuf> {
    folders(&std::env::var("VIbe_MODS").unwrap_or_default())
}

fn folders(value: &str) -> Vec<PathBuf> {
    value.split(';').map(str::trim).filter(|s| !s.is_empty()).map(PathBuf::from).collect()
}

/// The programs of a mod's folder: its `.dll` and `.asi` files, by path, at
/// most three folders deep (a zip often unpacks into a folder of its own).
pub fn programs(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = walkdir::WalkDir::new(dir)
        .max_depth(3)
        .follow_links(false)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("dll") || x.eq_ignore_ascii_case("asi")))
        .collect();
    all.sort();
    all
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut core::ffi::c_void, flags: u32) -> *mut core::ffi::c_void;
    fn GetLastError() -> u32;
}

/// Loads every program of the folders asked for, in order, and says what
/// came of each. Returns how many were loaded.
///
/// # Safety
/// The title's image is mapped at `base` for `size` bytes and none of its
/// code has run yet. A mod's start-up code runs here, on this thread.
#[cfg(windows)]
pub unsafe fn load(dirs: &[PathBuf], base: usize, size: usize) -> usize {
    use std::os::windows::ffi::OsStrExt;
    // The loaded program's folder first, when it looks for the files it needs.
    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 0x8;
    // SAFETY: before the title's threads exist; the launcher's children read
    // nothing of these.
    unsafe {
        std::env::set_var("VIbe_TITLE_BASE", format!("{base:x}"));
        std::env::set_var("VIbe_TITLE_SIZE", format!("{size:x}"));
    }
    let mut loaded = 0;
    for dir in dirs {
        let found = programs(dir);
        if found.is_empty() {
            println!("mods: {}: no .dll or .asi file in it; nothing of it is loaded", dir.display());
        }
        for file in found {
            // A whole path: Windows looks nowhere else for the name.
            let Ok(whole) = file.canonicalize() else {
                println!("mods: {}: not found", file.display());
                continue;
            };
            let text = whole.as_os_str().to_string_lossy();
            let plain = text.strip_prefix(r"\\?\").unwrap_or(&text);
            let wide: Vec<u16> = std::ffi::OsStr::new(plain).encode_wide().chain(std::iter::once(0)).collect();
            // SAFETY: a NUL-ended path; the mod's start-up code is the user's choice.
            let module = unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
            if module.is_null() {
                // SAFETY: a plain query, right after the call.
                let code = unsafe { GetLastError() };
                println!("mods: {plain}: not loaded (Windows error {code})");
            } else {
                loaded += 1;
                println!("mods: {plain}: loaded at {:#x}", module as usize);
            }
        }
    }
    loaded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_names_folders_and_only_programs_are_taken() {
        assert_eq!(folders(" C:\\a ;; D:\\b mods ;"), vec![PathBuf::from("C:\\a"), PathBuf::from("D:\\b mods")]);
        assert!(folders("").is_empty());
        let root = std::env::temp_dir().join(format!("vibe-app-mods-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("inner/deeper/too/deep")).unwrap();
        for f in ["b.DLL", "readme.txt", "inner/a.asi", "inner/deeper/too/deep/c.dll"] {
            std::fs::write(root.join(f), b"").unwrap();
        }
        let names: Vec<String> =
            programs(&root).iter().map(|p| p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect();
        assert_eq!(names, ["b.DLL", "inner/a.asi"]);
        let _ = std::fs::remove_dir_all(&root);
    }
    /// With `VIbe_TEST_MOD_DIR` naming a folder with a mod of our own in it
    /// (one that writes `loaded.txt` beside itself when loaded).
    #[cfg(windows)]
    #[test]
    #[ignore = "needs a built mod: VIbe_TEST_MOD_DIR"]
    fn a_mod_of_our_own_is_loaded() {
        let dir = PathBuf::from(std::env::var("VIbe_TEST_MOD_DIR").unwrap());
        let _ = std::fs::remove_file(dir.join("loaded.txt"));
        // SAFETY: no title here; the mod reads the two values only.
        assert_eq!(unsafe { load(std::slice::from_ref(&dir), 0x1234_0000, 0x5000) }, 1);
        assert_eq!(std::fs::read_to_string(dir.join("loaded.txt")).unwrap(), "12340000 5000");
    }
}
