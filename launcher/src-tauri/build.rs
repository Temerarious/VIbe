//! The launcher's build: its build ID for scripts/build-release.ps1, VIbe's
//! icon drawn into `icons/icon.ico` by VIbe's picture code (`shared/art.rs`,
//! so the repository holds no picture file), then Tauri's own build.

use std::{env, fs, path::PathBuf};

#[path = "../../shared/art.rs"]
#[allow(dead_code)]
mod art;

/// The sizes Windows picks from.
const SIZES: [usize; 7] = [16, 20, 24, 32, 48, 64, 256];

/// One picture as an icon file holds it: a bitmap header (twice the height,
/// for the colour rows and the mask), BGRA rows from the bottom up, and the
/// 1-bit mask (all clear: the alpha decides).
fn picture(n: usize) -> Vec<u8> {
    let rgba = art::logo(n).rgba8();
    let mask_row = n.div_ceil(32) * 4;
    let mut out = Vec::with_capacity(40 + n * n * 4 + mask_row * n);
    out.extend(40u32.to_le_bytes());
    out.extend((n as i32).to_le_bytes());
    out.extend((2 * n as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend(((n * n * 4 + mask_row * n) as u32).to_le_bytes());
    out.extend([0u8; 16]);
    for y in (0..n).rev() {
        for x in 0..n {
            let p = &rgba[(y * n + x) * 4..(y * n + x) * 4 + 4];
            out.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    out.extend(std::iter::repeat_n(0u8, mask_row * n));
    out
}

/// An `.ico` file: its header, one directory entry a picture, the pictures.
fn icon_file() -> Vec<u8> {
    let pictures: Vec<(usize, Vec<u8>)> = SIZES.iter().map(|&n| (n, picture(n))).collect();
    let mut out = Vec::new();
    out.extend(0u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend((pictures.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pictures.len();
    for (n, data) in &pictures {
        let side = if *n >= 256 { 0 } else { *n as u8 };
        out.extend([side, side, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in &pictures {
        out.extend(data);
    }
    out
}

/// A PNG of the logo at `n` pixels: stored (uncompressed) deflate blocks,
/// which every reader takes. Tauri wants one where it runs outside Windows.
fn png(n: usize) -> Vec<u8> {
    png_of(n, n, &art::logo(n).rgba8())
}

/// A `w` by `h` PNG of straight RGBA rows.
fn png_of(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    fn crc(data: &[u8]) -> u32 {
        let mut c = 0xffff_ffffu32;
        for &b in data {
            c ^= b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
        }
        !c
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc(&body).to_be_bytes());
    }
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for row in rgba.chunks(w * 4) {
        raw.push(0);
        raw.extend(row);
    }
    let mut z = vec![0x78, 0x01];
    for (i, block) in raw.chunks(65_535).enumerate() {
        let last = (i + 1) * 65_535 >= raw.len();
        z.push(last as u8);
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend((w as u32).to_be_bytes());
    header.extend((h as u32).to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Writes `data` to `path` unless it already holds it, so Tauri's build does
/// not run again for nothing.
fn write_if_changed(path: PathBuf, data: Vec<u8>) {
    if fs::read(&path).ok().as_deref() != Some(&data[..]) {
        fs::write(path, data).unwrap();
    }
}

/// Loads every static import from System32 (`LOAD_LIBRARY_SEARCH_SYSTEM32`),
/// never from the launcher's folder, where game mods may have left their own
/// `winmm.dll` or `dxgi.dll`. Windows applies it before `main`, which limits
/// later loads itself.
fn limit_imports_to_system32() {
    let target = |key: &str| env::var(key).unwrap_or_default();
    if target("CARGO_CFG_TARGET_OS") == "windows" && target("CARGO_CFG_TARGET_ENV") == "msvc" {
        println!("cargo:rustc-link-arg-bin=VIbe-launcher=/DEPENDENTLOADFLAG:0x800");
    }
}

fn main() {
    println!("cargo:rerun-if-changed=../../shared/art.rs");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=VIbe_BUILD_ID");
    let id = env::var("VIbe_BUILD_ID").ok().filter(|v| !v.is_empty());
    println!("cargo:rustc-env=VIbe_BUILD_ID={}", id.as_deref().unwrap_or("dev"));
    let icons = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("icons");
    fs::create_dir_all(&icons).unwrap();
    write_if_changed(icons.join("icon.ico"), icon_file());
    write_if_changed(icons.join("icon.png"), png(256));
    // The mark the page shows on the rail's banner (`logo` in main.rs): the
    // obsidian VIbe of the egui launcher, drawn at twice its shown height.
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    let mark = art::brand(192.0);
    write_if_changed(out.join("logo.png"), png_of(mark.w, mark.h, &mark.rgba8()));
    limit_imports_to_system32();
    tauri_build::build();
}
