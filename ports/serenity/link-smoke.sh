#!/usr/bin/env bash
# Build the smoke probe for SerenityOS with the real cross toolchain and check the result is a
# SerenityOS executable (not a Linux one that merely happens to link).
#
#   ports/serenity/link-smoke.sh [--deploy]
#
# `--deploy` also copies the binary into the SerenityOS build root, so `Meta/serenity.sh image`
# puts it in the disk image at /usr/bin/serenity-smoke.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
serenity="${SERENITY_SRC:-$HOME/cadcraft-port/serenity}"
toolchain="$serenity/Toolchain/Local/x86_64/bin"
deps="$HOME/cadcraft-port/deps/usr/lib/x86_64-linux-gnu"

if [ ! -x "$toolchain/x86_64-serenity-gcc" ]; then
    echo "no cross toolchain at $toolchain (build it with Toolchain/BuildGNU.sh)" >&2
    exit 2
fi

export PATH="$toolchain:$PATH"
export LD_LIBRARY_PATH="${LD_LIBRARY_PATH:+$LD_LIBRARY_PATH:}$deps"

cd "$here/smoke"
CARGO_PROFILE_DEV_DEBUG=0 cargo +nightly build \
    --target ../targets/x86_64-unknown-serenity.json \
    -Zjson-target-spec \
    -Z build-std=core,alloc \
    -Z build-std-features=compiler-builtins-mem

bin="target/x86_64-unknown-serenity/debug/serenity-smoke"

echo
echo "== what was produced =="
file "$bin"
echo
echo "== ELF interpreter (must be SerenityOS's own) =="
interp=$(readelf -l "$bin" | sed -n 's/.*Requesting program interpreter: \(.*\)]/\1/p')
echo "  $interp"
case "$interp" in
    */ld-linux*) echo "FAIL: this is a Linux binary (host linker was used)" >&2; exit 1 ;;
    "") echo "FAIL: no interpreter" >&2; exit 1 ;;
esac
echo
echo "== libc symbols it needs (must resolve on SerenityOS) =="
readelf --dyn-syms "$bin" | awk '$7 == "UND" {print "  " $8}' | sort -u | head -20
echo
echo "== shared libraries =="
readelf -d "$bin" | sed -n 's/.*NEEDED.*\[\(.*\)\]/  \1/p'

if [ "${1:-}" = "--deploy" ]; then
    root="$serenity/Build/x86_64/Root/usr/bin"
    mkdir -p "$root"
    cp "$bin" "$root/serenity-smoke"
    echo
    echo "deployed to $root/serenity-smoke (build the image with: Meta/serenity.sh image x86_64)"
fi
