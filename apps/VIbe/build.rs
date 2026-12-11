//! Puts the V into VIbe.exe, so File Explorer, the taskbar and the game's window
//! (`VIbe-hle`, `lifecycle::own_icon`) show it. It is drawn here by the launcher's code
//! (`apps/VIbe-launcher/src/art.rs`) at each icon size, written as a Windows resource file
//! (`.res`) by hand and handed to the linker, which takes such files as they
//! are: no picture file, resource compiler or extra library is needed.

use std::path::PathBuf;

#[path = "../VIbe-launcher/src/art.rs"]
mod art;

/// `RT_ICON` and `RT_GROUP_ICON`.
const RT_ICON: u16 = 3;
const RT_GROUP_ICON: u16 = 14;

/// The sizes Windows picks from.
const SIZES: [usize; 7] = [16, 20, 24, 32, 48, 64, 256];

fn main() {
    println!("cargo:rerun-if-changed=../VIbe-launcher/src/art.rs");
    println!("cargo:rerun-if-changed=build.rs");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|v| v == "windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|v| v == "msvc");
    if !(windows && msvc) {
        return;
    }
    let pictures: Vec<(usize, Vec<u8>)> = SIZES.iter().map(|&n| (n, picture(n))).collect();
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("VIbe-icon.res");
    std::fs::write(&out, resource_file(&pictures)).expect("write the resource file");
    println!("cargo:rustc-link-arg-bins={}", out.display());
}

/// One icon picture as an icon file holds it: a bitmap header (twice the
/// height, for the colour rows and the mask), the colour rows from the bottom
/// up as BGRA, and the 1-bit mask (all clear: the alpha decides).
fn picture(n: usize) -> Vec<u8> {
    let rgba = art::logo(n).rgba8();
    let mask_row = n.div_ceil(32) * 4;
    let mut out = Vec::with_capacity(40 + n * n * 4 + mask_row * n);
    out.extend(40u32.to_le_bytes());
    out.extend((n as i32).to_le_bytes());
    out.extend((2 * n as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes()); // planes
    out.extend(32u16.to_le_bytes()); // bits a pixel
    out.extend(0u32.to_le_bytes()); // no compression
    out.extend(((n * n * 4 + mask_row * n) as u32).to_le_bytes());
    out.extend([0u8; 16]); // resolution and palette: unused
    for y in (0..n).rev() {
        for x in 0..n {
            let p = &rgba[(y * n + x) * 4..(y * n + x) * 4 + 4];
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    out.extend(std::iter::repeat_n(0u8, mask_row * n));
    out
}

/// The resource file: one `RT_ICON` per picture (ids 1..n) and the
/// `RT_GROUP_ICON` (id 1) that lists them.
fn resource_file(pictures: &[(usize, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    // A resource file starts with an empty entry.
    entry(&mut out, 0, 0, 0, &[]);
    let mut group = Vec::new();
    group.extend(0u16.to_le_bytes());
    group.extend(1u16.to_le_bytes());
    group.extend((pictures.len() as u16).to_le_bytes());
    for (k, (n, data)) in pictures.iter().enumerate() {
        let id = (k + 1) as u16;
        entry(&mut out, RT_ICON, id, 0x1010, data);
        // Width and height (0 for 256), colours, reserved, planes, bits.
        let side = if *n >= 256 { 0 } else { *n as u8 };
        group.extend([side, side, 0, 0]);
        group.extend(1u16.to_le_bytes());
        group.extend(32u16.to_le_bytes());
        group.extend((data.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
    }
    entry(&mut out, RT_GROUP_ICON, 1, 0x1030, &group);
    out
}

/// One entry: its 32-byte header (numeric type and name, US English), the
/// data, and padding to four bytes.
fn entry(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(32u32.to_le_bytes());
    out.extend(0xffffu16.to_le_bytes());
    out.extend(kind.to_le_bytes());
    out.extend(0xffffu16.to_le_bytes());
    out.extend(name.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // data version
    out.extend(flags.to_le_bytes());
    out.extend(if kind == 0 { 0u16 } else { 0x0409u16 }.to_le_bytes());
    out.extend(0u32.to_le_bytes()); // version
    out.extend(0u32.to_le_bytes()); // characteristics
    out.extend(data);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}
