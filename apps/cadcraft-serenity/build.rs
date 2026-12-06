//! Linker arguments for the SerenityOS window binary.
//!
//! They cannot live in `cc-serenity-gui`'s build script: cargo applies `rustc-link-arg` to the crate being
//! linked, and a library crate is never linked, so the arguments would be dropped. (Link *libraries* and
//! search paths do travel from a dependency, which is why the shim and LibGUI are declared there.)

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("serenity") {
        return;
    }
    let serenity = std::env::var("SERENITY_ROOT").unwrap_or_else(|_| {
        let home =
            std::env::var("HOME").expect("SERENITY_ROOT is not set and HOME is not either: point SERENITY_ROOT at the SerenityOS tree");
        format!("{home}/cadcraft-port/serenity")
    });
    let libdir = format!("{serenity}/Build/x86_64clang/Root/usr/lib");
    println!("cargo:rerun-if-env-changed=SERENITY_ROOT");
    // lld resolves the GUI libraries' own NEEDED entries (libcore, libipc, …) from here without being handed
    // every one of them on the command line.
    println!("cargo:rustc-link-arg=-Wl,--rpath-link,{libdir}");
    // The C++ runtime is a shared library now (libcxxrt.so), so the executable does not export the ABI
    // symbols any more and no --undefined is needed: every DSO resolves them from that one library.
}
