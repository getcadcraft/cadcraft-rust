#!/usr/bin/env sh
# Build one crate twice from a clean state and compare the artefacts' SHA-256.
#
# Why: this machine has non-ECC memory and an f2fs volume without data checksums, so a corrupted buffer or a bad
# write can produce a compiler crash or a subtly wrong object file with nothing to report it. A double build is the
# only local detector: same inputs, same toolchain, same flags — the artefacts should be identical. A mismatch means
# either genuine non-determinism in the build or a corrupted machine; a crash on one run and not the other is the
# smoking gun.
#
# Usage: ports/serenity/rebuild-check.sh <crate> [more crates...]
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH= cd -- "$here/../.." && pwd)
target="$here/targets/x86_64-unknown-serenity.json"

[ $# -ge 1 ] || { echo "usage: $0 <crate> [more...]" >&2; exit 2; }

build() {
    ( cd "$repo" && CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 \
        cargo +nightly build --target "$target" -Zjson-target-spec \
        -Z build-std=core,alloc -Z build-std-features=compiler-builtins-mem \
        -j 4 -p "$1" ) >"$2" 2>&1
}

status=0
for crate in "$@"; do
    printf '%-14s ' "$crate"
    rm -rf "$repo/target/x86_64-unknown-serenity/debug/build/$crate"
    if ! build "$crate" /tmp/rebuild-1.log; then echo "FAILED on run 1 (see /tmp/rebuild-1.log)"; status=1; continue; fi
    und=$(printf %s "$crate" | tr '-' '_')
    h1=$(find "$repo/target/x86_64-unknown-serenity/debug/build/$crate" -name "lib${und}-*.rlib" -print0 \
         | xargs -0 sha256sum 2>/dev/null | sort | sha256sum | cut -d' ' -f1)
    n1=$(find "$repo/target/x86_64-unknown-serenity/debug/build/$crate" -name "lib${und}-*.rlib" | wc -l)
    [ "$n1" -gt 0 ] || { echo "no rlib produced (run 1) - check the crate name"; status=1; continue; }
    rm -rf "$repo/target/x86_64-unknown-serenity/debug/build/$crate"
    if ! build "$crate" /tmp/rebuild-2.log; then echo "FAILED on run 2 (see /tmp/rebuild-2.log)"; status=1; continue; fi
    h2=$(find "$repo/target/x86_64-unknown-serenity/debug/build/$crate" -name "lib${und}-*.rlib" -print0 \
         | xargs -0 sha256sum 2>/dev/null | sort | sha256sum | cut -d' ' -f1)
    if [ "$h1" = "$h2" ] && [ -n "$h1" ]; then
        echo "identical (hash $(printf %s "$h1" | cut -c1-12))"
    else
        echo "DIFFERS  run1=$(printf %s "$h1" | cut -c1-12) run2=$(printf %s "$h2" | cut -c1-12)"; status=1
    fi
done
exit $status
