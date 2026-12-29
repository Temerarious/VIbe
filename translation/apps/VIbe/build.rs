//! Exports the two data symbols the D3D12 loader reads to pick the Agility
//! SDK's runtime (`src/agility.rs`). No shader is built in or comes with it.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKVersion,DATA");
        println!("cargo:rustc-link-arg-bins=/EXPORT:D3D12SDKPath,DATA");
        // The phone screen for native mods (`src/phone.rs`).
        for name in ["VIbe_phone_give", "VIbe_phone_hold", "VIbe_phone_painted", "VIbe_phone_view_ask", "VIbe_phone_view_read"] {
            println!("cargo:rustc-link-arg-bins=/EXPORT:{name}");
        }
    }
    build_id();
}

/// Embeds `VIbe_BUILD_ID` (set by `scripts/build-release.ps1` to the commit
/// and a per-build nonce; `dev` otherwise) as `BUILD_ID` in `main.rs`. The
/// release script looks for that exact text in the executable it packages,
/// so it cannot ship an executable left over from an earlier build.
fn build_id() {
    println!("cargo:rerun-if-env-changed=VIbe_BUILD_ID");
    let id = std::env::var("VIbe_BUILD_ID").ok().filter(|v| !v.is_empty());
    println!("cargo:rustc-env=VIbe_BUILD_ID={}", id.as_deref().unwrap_or("dev"));
}
