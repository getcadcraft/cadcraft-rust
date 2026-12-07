#!/bin/sh
# make-toolchain.sh — build the port's Rust toolchain from a stock nightly, and check it.
#
# It is not a fork of rustc: a copy of the `nightly-2026-11-07` channel (rustc 1.101.0-nightly
# c980177d8 2026-11-06) whose lib/rustlib/src/rust/library carries toolchain/library.patch — the
# SerenityOS arms in std, the libc pin, and nothing else. The compiler binaries are untouched.
#
#   ports/serenity/provision/toolchain/make-toolchain.sh
#   NIGHTLY=… NAME=… DEST=… make-toolchain.sh
#
# Afterwards `cargo +serenity-std-cadcraft …` is what every script in ports/serenity uses.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
NIGHTLY=${NIGHTLY:-nightly-2026-11-07}
NAME=${NAME:-serenity-std-cadcraft}
DEST=${DEST:-$HOME/cadcraft-port/toolchains/serenity-std}
RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
SRC="$RUSTUP_HOME/toolchains/$NIGHTLY-x86_64-unknown-linux-gnu"

say() { printf '\n== %s\n' "$1"; }

say "1/4 rustup: $NIGHTLY with rust-src"
rustup toolchain install "$NIGHTLY" --profile minimal --component rust-src
[ -d "$SRC/lib/rustlib/src/rust/library" ] || {
    echo "make-toolchain: no rust-src under $SRC (rustup component add rust-src --toolchain $NIGHTLY)" >&2
    exit 2
}

say "2/4 copy the toolchain to $DEST"
rm -rf "$DEST"
mkdir -p "$(dirname "$DEST")"
cp -a "$SRC" "$DEST"

say "3/4 apply library.patch"
patch -p1 -d "$DEST/lib/rustlib/src/rust" < "$HERE/library.patch"

say "4/4 link the alias"
# an existing alias is a symlink in $RUSTUP_HOME/toolchains; this rustup has no `toolchain unlink`
rm -f "$RUSTUP_HOME/toolchains/$NAME"
rustup toolchain link "$NAME" "$DEST"

# What "working" means: the compiler is the nightly's own, std knows the OS, and the one machine
# path the local install had is a pinned git rev instead.
"$DEST/bin/rustc" -V
grep -q 'target_os == "serenity"' "$DEST/lib/rustlib/src/rust/library/std/build.rs" || {
    echo "make-toolchain: std/build.rs carries no serenity arm — wrong library patch?" >&2
    exit 1
}
grep -q 'ADKaster/rust-libc' "$DEST/lib/rustlib/src/rust/library/Cargo.toml" || {
    echo "make-toolchain: library/Cargo.toml has no pinned libc — wrong library patch?" >&2
    exit 1
}
echo
echo "toolchain $NAME -> $DEST"
echo "next: ports/serenity/provision/check.sh"
