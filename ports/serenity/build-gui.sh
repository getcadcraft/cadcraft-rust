#!/bin/sh
# build-gui.sh — the SerenityOS window binary: engine + CPU raster + the LibGUI shim, one ELF.
#
# Needs, once, from the SerenityOS side (see ports/serenity/CXX-RUNTIME.md):
#   serenity/Build/x86_64clang/Root/{usr/lib/{libc.so,libgui.so,libc++abi.a,…},usr/include}
#   serenity/Toolchain/Local/clang, libcxx-headers, and $HOME/cadcraft-port/bin on PATH for the linker wrapper.
#
#   ports/serenity/build-gui.sh            build
#   ports/serenity/build-gui.sh check      build, then the load-time symbol closure (gui-check.sh)
set -eu
cd "$(dirname "$0")/../.."
export PATH="$HOME/cadcraft-port/bin:$HOME/.local/bin:$PATH"
export CARGO_INCREMENTAL=0
# Debuginfo for this target is not free: the same profile with it on blows the binary up past what the image and the
# box tolerate, and the std build it drags in is the one that crashes rustc here (RUST-STD.md). The gate builds with
# it off (run-tests.sh sets the test profile's assertions; this is the dev profile's equivalent).
export CARGO_PROFILE_DEV_DEBUG=0

# The toolchain this port builds with: its own alias first, then the 1.101 install, then the shared `serenity-std`
# that another project on the machine may have repointed (RUST-STD.md). `TOOLCHAIN=` overrides. This is the same
# resolution run-tests.sh does, because a build that silently picks up a newer std is the failure mode measured on
# 2026-12-06: `core` stops compiling and std asks for `pthread_getattr_np`, which Serenity's LibC does not have.
TC=${TOOLCHAIN:-serenity-std-cadcraft}
[ -d "$HOME/.rustup/toolchains/$TC" ] || TC=serenity-std-101
[ -d "$HOME/.rustup/toolchains/$TC" ] || TC=serenity-std

echo "[build-gui] $(date +%H:%M:%S) starting"
echo "[build-gui] toolchain $TC"
cargo +"$TC" build \
    --target ports/serenity/targets/x86_64-unknown-serenity.json \
    -Zjson-target-spec -Zbuild-std=std,panic_abort \
    -Zbuild-std-features=compiler-builtins-mem -j 6 \
    -p cadcraft-serenity
BIN=target/x86_64-unknown-serenity/debug/cadcraft-serenity
ls -l "$BIN"
if [ "${1:-}" = "check" ]; then
    ports/serenity/gui-check.sh "$BIN"
fi
