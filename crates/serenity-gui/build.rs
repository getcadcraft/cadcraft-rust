//! Builds the LibGUI shim for SerenityOS and links it into this crate's consumers.
//!
//! On any other target this script does nothing: the shim, LibGUI and libc++abi do not exist there.
//!
//! Layout it expects (override the first with `SERENITY_ROOT`):
//!   <serenity>/Build/x86_64clang/Root            the sysroot: libc.so, libgui.so, libc++abi.a, headers
//!   <serenity>/Build/x86_64clang/Userland/...    generated headers (LibIPC, WindowServer types)
//! and a clang at `/usr/lib/llvm-21/bin/clang++` (the same LLVM the Rust build uses through `--target`).

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "serenity" {
        return;
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap_or_default());
    let serenity = PathBuf::from(std::env::var("SERENITY_ROOT").unwrap_or_else(|_| {
        let home =
            std::env::var("HOME").expect("SERENITY_ROOT is not set and HOME is not either: point SERENITY_ROOT at the SerenityOS tree");
        format!("{home}/cadcraft-port/serenity")
    }));
    let build = serenity.join("Build/x86_64clang");
    let sysroot = build.join("Root");
    let cxx_headers = serenity.join("../libcxx-headers/v1");
    let clang = std::env::var("SERENITY_CLANG").unwrap_or_else(|_| "/usr/lib/llvm-21/bin/clang++".to_string());
    let ar = std::env::var("SERENITY_AR").unwrap_or_else(|_| "/usr/lib/llvm-21/bin/llvm-ar".to_string());

    let shim_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ports/serenity/gui-shim");
    let shim_src = shim_dir.join("ccgui.cpp");
    println!("cargo:rerun-if-changed={}", shim_src.display());
    println!("cargo:rerun-if-changed={}", shim_dir.join("ccgui.h").display());
    println!("cargo:rerun-if-env-changed=SERENITY_ROOT");
    println!("cargo:rerun-if-env-changed=SERENITY_CLANG");

    // one flag list; the window shim is the only C++ this crate compiles (the runtime is libcxxrt.so)
    let common: Vec<std::ffi::OsString> = vec![
        "--target=x86_64-serenity".into(),
        format!("--sysroot={}", sysroot.display()).into(),
        "-isystem".into(),
        cxx_headers.display().to_string().into(),
        "-I".into(),
        serenity.display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Libraries").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Libraries/LibCrypt").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Libraries/LibSystem").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland/Services").display().to_string().into(),
        "-I".into(),
        serenity.join("Userland").display().to_string().into(),
        "-I".into(),
        build.display().to_string().into(),
        "-I".into(),
        build.join("Userland/Services").display().to_string().into(),
        "-I".into(),
        build.join("Userland/Libraries").display().to_string().into(),
        "-I".into(),
        build.join("Userland").display().to_string().into(),
        "-D__serenity__=1".into(),
        "-std=c++26".into(),
        "-fPIC".into(),
        "-fno-exceptions".into(),
        "-fno-omit-frame-pointer".into(),
        "-O2".into(),
        "-c".into(),
    ];
    let object = out_dir.join("ccgui.o");
    let mut cmd = Command::new(&clang);
    cmd.args(&common);
    // without the `text-runs` feature the shim has no text painter and does not import LibGfx's rotated draw_text
    if std::env::var_os("CARGO_FEATURE_TEXT_RUNS").is_none() {
        cmd.arg("-DCCGUI_NO_TEXT_RUNS=1");
    }
    cmd.arg(&shim_src).arg("-o").arg(&object);
    run(&mut cmd, &format!("compile {}", shim_src.display()));

    let archive = out_dir.join("libccgui.a");
    let _ = std::fs::remove_file(&archive);
    let mut ar_cmd = Command::new(&ar);
    ar_cmd.arg("rcs").arg(&archive).arg(&object);
    run(&mut ar_cmd, "archive the LibGUI shim");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-search=native={}", sysroot.join("usr/lib").display());
    // Linker *arguments* are not inherited from a library crate: they live in apps/cadcraft-serenity/build.rs
    // (--rpath-link, -rdynamic). Only libraries and search paths travel from here.

    println!("cargo:rustc-link-lib=static=ccgui");
    println!("cargo:rustc-link-lib=dylib=gui");
    println!("cargo:rustc-link-lib=dylib=gfx");
    println!("cargo:rustc-link-lib=dylib=ipc");
    println!("cargo:rustc-link-lib=dylib=core");
    // LibCore is split into three DSOs and the two smaller ones are not searched transitively: EventReceiver's
    // vtable slots (timer_event, custom_event) live in libcorebasic, so it must be named explicitly.
    println!("cargo:rustc-link-lib=dylib=corebasic");
    println!("cargo:rustc-link-lib=dylib=coreminimal");
    println!("cargo:rustc-link-lib=dylib=unicode");
    println!("cargo:rustc-link-lib=dylib=url");
    println!("cargo:rustc-link-lib=dylib=elf");
    println!("cargo:rustc-link-lib=dylib=imagedecoderclient");
    println!("cargo:rustc-link-lib=dylib=threading");
    println!("cargo:rustc-link-lib=dylib=regex");
    println!("cargo:rustc-link-lib=dylib=config");
    println!("cargo:rustc-link-lib=dylib=syntax");
    println!("cargo:rustc-link-lib=dylib=filesystem");
    println!("cargo:rustc-link-lib=dylib=compress");
    println!("cargo:rustc-link-lib=dylib=crypto");
    println!("cargo:rustc-link-lib=dylib=riff");
    println!("cargo:rustc-link-lib=dylib=textcodec");
    println!("cargo:rustc-link-lib=dylib=crypt");
    println!("cargo:rustc-link-lib=dylib=system");
    // The C++ runtime for this target: one shared library (ports/serenity/build-cxxrt.sh) holding libc++abi
    // plus the two pieces nobody else provides. Shared, not static, so every DSO and the executable bind the
    // same __dynamic_cast and the same typeinfo objects — RTTI identity needs exactly one copy in the process.
    println!("cargo:rustc-link-lib=dylib=cxxrt");
}

fn run(cmd: &mut Command, what: &str) {
    match cmd.status() {
        Ok(status) if status.success() => {}
        Ok(status) => panic!("{what}: {:?} exited with {status}", cmd),
        Err(e) => panic!("{what}: cannot run {:?}: {e}", cmd),
    }
}
