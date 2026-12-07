//! Link libOSMesa. `CC_OSMESA_DIR` names the directory that holds it (a Mesa 25.0.x build with `-Dosmesa=true`).
fn main() {
    println!("cargo:rerun-if-env-changed=CC_OSMESA_DIR");
    println!("cargo:rerun-if-env-changed=CC_SERENITY_SYSROOT_LIB");
    let serenity = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("serenity");
    if let Ok(dir) = std::env::var("CC_OSMESA_DIR") {
        println!("cargo:rustc-link-search=native={dir}");
        println!("cargo:rustc-link-lib=dylib=OSMesa");
    } else if serenity {
        println!("cargo:rustc-link-lib=dylib=OSMesa");
    }
    if serenity {
        // libOSMesa.so needs libcxxrt.so; name the sysroot so the link can follow that
        if let Ok(lib) = std::env::var("CC_SERENITY_SYSROOT_LIB") {
            println!("cargo:rustc-link-search=native={lib}");
            println!("cargo:rustc-link-arg=-Wl,-rpath-link,{lib}");
        }
        println!("cargo:rustc-link-lib=dylib=cxxrt");
    }
}
