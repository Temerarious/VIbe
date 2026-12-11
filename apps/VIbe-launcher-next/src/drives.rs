//! The PC's drives, for Settings' Partitioning tab: each drive's letter,
//! its size and the room left on it.

use std::path::PathBuf;

/// One drive: its root (`C:\`), its size and its free room in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Drive {
    pub root: PathBuf,
    pub total: u64,
    pub free: u64,
}

/// The fixed and removable drives with a size.
#[cfg(windows)]
pub fn list() -> Vec<Drive> {
    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
    // DRIVE_REMOVABLE 2, DRIVE_FIXED 3.
    let mut out = Vec::new();
    // SAFETY: a plain query.
    let mask = unsafe { GetLogicalDrives() };
    for n in 0..26u32 {
        if mask & (1 << n) == 0 {
            continue;
        }
        let letter = (b'A' + n as u8) as char;
        let root = format!("{letter}:\\");
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `wide` is a NUL-ended path alive for the calls; the outputs are locals.
        unsafe {
            let kind = GetDriveTypeW(wide.as_ptr());
            if kind != 2 && kind != 3 {
                continue;
            }
            let (mut free, mut total, mut _all_free) = (0u64, 0u64, 0u64);
            if GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut _all_free) != 0 && total > 0 {
                out.push(Drive { root: PathBuf::from(root), total, free });
            }
        }
    }
    out
}

/// Elsewhere (the preview): the root only, without figures.
#[cfg(not(windows))]
pub fn list() -> Vec<Drive> {
    vec![Drive { root: PathBuf::from("/"), total: 512 << 30, free: 200 << 30 }]
}

/// The drive a path is on (its root), as listed.
pub fn of(path: &std::path::Path, drives: &[Drive]) -> Option<usize> {
    let p = path.display().to_string().to_uppercase();
    drives.iter().position(|d| p.starts_with(&d.root.display().to_string().to_uppercase()))
}
