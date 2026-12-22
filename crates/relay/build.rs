//! Modern buttons and sharp text on Windows.
fn main() {
    println!("cargo:rerun-if-changed=src/windows.manifest");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets this");
        println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{folder}\\src\\windows.manifest");
    }
}
