#!/bin/sh
# check.sh — can this machine build and test the port? Read-only: one line per piece, and for a missing
# one the command that makes it.
#
#   ports/serenity/provision/check.sh
#
# Everything checked here is created by a script in this directory or by ports/serenity/build-os.sh; see
# README.md for the map. Exit status 0 means the port's build, test and screenshot commands can run.
set -u
WORK=${WORK:-$HOME/cadcraft-port}
SERENITY=${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}
ROOT="$SERENITY/Build/x86_64clang/Root"
KERNEL=${SERENITY_KERNEL:-$SERENITY/Build/x86_64clang/Kernel/Kernel}
NAME=${TOOLCHAIN:-serenity-std-cadcraft}
missing=0

ok()  { printf 'ok       %s\n' "$1"; }
bad() { printf 'MISSING  %s\n           -> %s\n' "$1" "$2"; missing=$((missing + 1)); }

# 1. The Rust toolchain: the alias exists and is the patched nightly.
if rustup toolchain list 2>/dev/null | grep -q "^$NAME"; then
    v=$(rustup run "$NAME" rustc -V 2>/dev/null | head -1)
    ok "toolchain $NAME ($v)"
    tlib=$(rustup run "$NAME" rustc --print sysroot 2>/dev/null)/lib/rustlib/src/rust/library
    if grep -q 'target_os == "serenity"' "$tlib/std/build.rs" 2>/dev/null; then
        ok "toolchain has the library patch (std/build.rs)"
    else
        bad "toolchain library patch" "provision/toolchain/make-toolchain.sh"
    fi
else
    bad "toolchain $NAME" "provision/toolchain/make-toolchain.sh"
fi

# 2. The OS checkout, its host toolchain, and the two source patches that matter for the window.
[ -d "$SERENITY/Meta/CMake" ] && ok "SerenityOS checkout ($SERENITY)" \
    || bad "SerenityOS checkout" "clone it and check out the commit in provision/inputs.env"
[ -x "$SERENITY/Toolchain/Local/clang/bin/x86_64-serenity-clang" ] && ok "host clang toolchain (Toolchain/Local/clang)" \
    || bad "host clang toolchain" "provision/serenity-host.sh"
grep -q 'draw_glyph_rotated' "$SERENITY/Userland/Libraries/LibGfx/Painter.h" 2>/dev/null \
    && ok "painter-rotated-text.patch applied" \
    || bad "painter-rotated-text.patch" "ports/serenity/patch-serenity.sh"
grep -q 'local deviation' "$SERENITY/CMakeLists.txt" 2>/dev/null \
    && ok "serenity source edits (patch-serenity.sh)" \
    || bad "serenity source edits" "ports/serenity/patch-serenity.sh"
[ -x "$SERENITY/Toolchain/Local/jakt/bin/jakt" ] && [ -f "$SERENITY/Toolchain/Local/jakt/usr/local/lib/x86_64-unknown-serenity-unknown/libjakt_main_x86_64-unknown-serenity-unknown.a" ] \
    && ok "jakt (distribution userland)" \
    || bad "jakt" "provision/make-jakt.sh   (the OS build silently drops Jakt userland without it)"

# 3. The sysroot and the C++ pieces a clang build needs.
[ -f "$ROOT/usr/lib/crt0.o" ] && ok "sysroot ($ROOT)" \
    || bad "sysroot" "provision/serenity-host.sh && ports/serenity/build-os.sh"
[ -f "$ROOT/usr/lib/libcxxrt.so" ] && ok "libcxxrt.so" \
    || bad "libcxxrt.so" "ports/serenity/build-cxxrt.sh"
grep -q '__serenity__' "$WORK/libcxx-headers/v1/__config" 2>/dev/null && ok "libc++ headers + __config patch" \
    || bad "libc++ headers" "provision/cxx/make-cxx-runtime.sh"
[ -f "$WORK/cadcraft-rt/libclang_rt.builtins.a" ] && ok "compiler-rt builtins" \
    || bad "compiler-rt builtins" "provision/cxx/make-cxx-runtime.sh"
[ -f "$WORK/llvm-src/build-libcxxabi/lib/libc++abi.a" ] && ok "libc++abi.a" \
    || bad "libc++abi.a" "provision/cxx/make-cxx-runtime.sh"
[ -f "$WORK/serenity-stubs/unwind.o" ] && ok "unwind.o stubs" \
    || bad "unwind.o stubs" "provision/cxx/make-cxx-runtime.sh"
[ -x "$WORK/bin/x86_64-serenity-gcc" ] && ok "linker wrapper (bin/x86_64-serenity-gcc)" \
    || bad "linker wrapper" "provision/cxx/make-cxx-runtime.sh"

# 4. The kernel the test and screenshot runs boot.
[ -x "$KERNEL" ] && ok "kernel ($KERNEL)" \
    || bad "kernel" "ports/serenity/build-os.sh kernel   (or SERENITY_KERNEL=<a built Kernel>)"

echo
if [ "$missing" -eq 0 ]; then
    echo "provisioned: run-tests.sh, build-gui.sh and e2e.py can run"
else
    echo "$missing piece(s) missing — the commands above are the whole fix"
    exit 1
fi
