fn main() {
    println!("cargo:rustc-link-arg-cdylib=/DELAYLOAD:VIbe-probe-delayed.dll");
    println!("cargo:rustc-link-lib=delayimp");
}
