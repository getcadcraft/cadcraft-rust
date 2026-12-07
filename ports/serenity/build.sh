#!/usr/bin/env bash
# Build CadCraft crates for SerenityOS (x86_64) in the configuration that ships.
#
#   ports/serenity/build.sh check -p cc-geom -p cc-lang
#   ports/serenity/build.sh build -p cc-m3d
#
# Why each flag exists:
#   --target <json> -Zjson-target-spec
#       rustc ships no SerenityOS target (rust-lang/rust#164483 re-adds it upstream); the spec
#       lives in targets/x86_64-unknown-serenity.json.
#   -Z build-std=std,panic_abort
#       `std` is built from the tree for this target, exactly as build-gui.sh does for the window.
#       The port used to build `core` + `alloc` only (the crates were `no_std` on the target); that
#       machinery is gone since `std` landed, so every crate builds here the way it builds on the host.
#   CARGO_PROFILE_DEV_DEBUG=0
#       The pinned nightly segfaults compiling `core` for this target with debuginfo on. Turning it off
#       is stable; drop this once a newer nightly is pinned.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
target="$here/targets/x86_64-unknown-serenity.json"

cmd="${1:-check}"
shift || true

# The port's own toolchain first, then the 1.101 install, then the shared alias another project may have
# repointed (RUST-STD.md). `TOOLCHAIN=` overrides.
TC=${TOOLCHAIN:-serenity-std-cadcraft}
[ -d "$HOME/.rustup/toolchains/$TC" ] || TC=serenity-std-101
[ -d "$HOME/.rustup/toolchains/$TC" ] || TC=serenity-std

# The SerenityOS cross toolchain, if it was built here: its `x86_64-serenity-gcc` is the linker the
# target spec names. Without it the link fails on purpose rather than producing a Linux binary.
serenity_toolchain="${SERENITY_TOOLCHAIN:-$HOME/cadcraft-port/serenity/Toolchain/Local/x86_64/bin}"
if [ -d "$serenity_toolchain" ]; then
    export PATH="$serenity_toolchain:$PATH"
fi

export CARGO_PROFILE_DEV_DEBUG=0
export CARGO_PROFILE_DEV_CODEGEN_UNITS=16
export CARGO_INCREMENTAL=0

cd "$repo"
cargo +"$TC" "$cmd" "$@" \
    --target "$target" \
    -Zjson-target-spec \
    -Zbuild-std=std,panic_abort \
    -Zbuild-std-features=compiler-builtins-mem
