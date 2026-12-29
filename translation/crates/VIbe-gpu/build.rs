//! Compiles D3D12 Memory Allocator and the layer's two C functions over it (`d3d12ma/`), for
//! `src/texheap.rs`. Only a Windows target has D3D12.
//!
//! Also gives the pipeline warm manifest (`src/pipeline/manifest.rs`) the
//! identity of the source its blob names follow from,
//! `VIbe_PIPELINE_SOURCE_ID`: a hash of the shader translator and every crate
//! that describes a host pipeline, so that a build that changes nothing there
//! (the overlay, the launcher) keeps the manifest of the one before it.

use std::path::{Path, PathBuf};

/// The crates a pipeline's description and its translated shaders follow
/// from: this one and the layer crates it builds on.
const SOURCE_CRATES: &[&str] = &["VIbe-gpu", "VIbe-shader", "VIbe-pipeline", "VIbe-formats", "VIbe-core"];

/// Files of this crate that never touch a pipeline: the overlay draws its
/// pictures over the presented frame.
fn left_out(relative: &str) -> bool {
    relative == "src/overlay.rs" || relative.starts_with("src/overlay/")
}

/// Every file under `dir`, sorted.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// A 256-bit hash of the source: four FNV-1a lanes, each seeded apart, over
/// each file's place and its text with line endings made LF (a checkout with
/// CRLF lines is the same source).
fn source_id(crates_dir: &Path) -> String {
    let mut lanes: [u64; 4] = [0xcbf2_9ce4_8422_2325, 0x8422_2325_cbf2_9ce4, 0x9ce4_cbf2_2325_8422, 0x2325_9ce4_8422_cbf2];
    let mut feed = |bytes: &[u8]| {
        for (i, lane) in lanes.iter_mut().enumerate() {
            for &b in bytes {
                *lane = (*lane ^ u64::from(b ^ i as u8)).wrapping_mul(0x0000_0100_0000_01b3);
            }
            *lane = (*lane ^ bytes.len() as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for name in SOURCE_CRATES {
        let root = crates_dir.join(name);
        println!("cargo:rerun-if-changed={}", root.join("src").display());
        println!("cargo:rerun-if-changed={}", root.join("Cargo.toml").display());
        let mut list = vec![root.join("Cargo.toml")];
        files(&root.join("src"), &mut list);
        for path in list {
            let relative = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            if *name == "VIbe-gpu" && left_out(&relative) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else { continue };
            let text: Vec<u8> = bytes.iter().copied().filter(|&b| b != b'\r').collect();
            feed(name.as_bytes());
            feed(relative.as_bytes());
            feed(&text);
        }
    }
    lanes.iter().map(|l| format!("{l:016x}")).collect()
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let crates_dir = manifest_dir.parent().unwrap_or(&manifest_dir).to_path_buf();
    println!("cargo:rustc-env=VIbe_PIPELINE_SOURCE_ID={}", source_id(&crates_dir));
    println!("cargo:rerun-if-changed=d3d12ma");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        // Avoid MSVC 17.10+ constexpr std::mutex ABI break (0xc0000005 in MSVCP140.dll!_Mtx_lock
        // on machines with Visual C++ Redistributable < 14.40).
        .define("_DISABLE_CONSTEXPR_MUTEX_CONSTRUCTOR", None)
        .include("d3d12ma")
        .file("d3d12ma/D3D12MemAlloc.cpp")
        .file("d3d12ma/shim.cpp")
        .warnings(false);
    // The shim catches what its counts throw (`d3d12ma/shim.cpp`); without
    // `/EHsc` MSVC catches it but runs no destructor on the way, so a lock
    // taken by a guard stays taken. GCC and Clang unwind by default.
    // (VTLE PR #5691.)
    if build.get_compiler().is_like_msvc() {
        build.flag("/EHsc");
    }
    build.compile("VIbe_d3d12ma");
    // Keep MSVC's SEH in plain C, separate from the C++ shim's /EHsc.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
        && std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64")
    {
        cc::Build::new().file("d3d12ma/seh_guard.c").compile("VIbe_seh_guard");
    }
    // MinGW needs libuuid.a for D3D12MA's IID_IUnknown (PR #356).
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        println!("cargo:rustc-link-lib=uuid");
    }
}
