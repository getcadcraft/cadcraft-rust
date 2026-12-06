#!/usr/bin/env bash
# ABI check: the C structs, measured by gcc from SerenityOS's own headers, against the Rust
# structs in `serenity-sys`. Both are x86_64 LP64, so a difference means the binding is wrong.
#
#   SERENITY_SRC=/path/to/serenity ports/serenity/abi-check/compare.sh
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
serenity="${SERENITY_SRC:-$HOME/cadcraft-port/serenity}"

if [ ! -d "$serenity/Kernel/API" ]; then
    echo "SerenityOS source not found at $serenity (set SERENITY_SRC)" >&2
    exit 2
fi

mkdir -p "$here/out"

gcc -I "$serenity" -I "$serenity/Userland/Libraries/LibC" -o "$here/out/layout-c" "$here/layout.c"
"$here/out/layout-c" > "$here/out/c.txt"

( cd "$here/rust-layout" && cargo run --quiet 2>/dev/null ) > "$here/out/rust.txt"

if diff -u "$here/out/c.txt" "$here/out/rust.txt" > "$here/out/diff.txt"; then
    echo "ABI OK: $(wc -l < "$here/out/c.txt") measurements match C and Rust"
else
    echo "ABI MISMATCH:" >&2
    cat "$here/out/diff.txt" >&2
    exit 1
fi
