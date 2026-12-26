fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    // The name and version players ask the dynamic linker for. Android looks
    // libraries up by file name instead.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libbluray.so.4");
    }
}
