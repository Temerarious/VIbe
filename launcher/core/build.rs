use std::env;

fn main() {
    // Release identity checked by scripts/build-release.ps1 (see apps/VIbe/build.rs).
    println!("cargo:rerun-if-env-changed=VIbe_BUILD_ID");
    let id = env::var("VIbe_BUILD_ID").ok().filter(|v| !v.is_empty());
    println!("cargo:rustc-env=VIbe_BUILD_ID={}", id.as_deref().unwrap_or("dev"));
}
