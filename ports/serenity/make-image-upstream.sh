#!/bin/sh
# make-image-upstream.sh — build the boot disk with SerenityOS's own image scripts, unmodified.
#
# `ports/serenity/make-image.sh` reimplements the root-only part of the image build (structure, ownership, modes)
# so the port can be built unprivileged. This script is the control for that: it runs
# `Meta/build-root-filesystem.sh` + `Meta/build-image-qemu.sh` exactly as upstream does — loop-mount the ext2
# image, rsync Base + Root, apply the permissions, unmount — which needs root.
#
# It must run as root (or under sudo): the scripts mount the image and chown the tree.
#
#   sudo ports/serenity/make-image-upstream.sh [app-binary]
#
# The app (default: the built cadcraft-serenity) is installed into Root/bin first, so the upstream rsync carries
# it into the image, and a [CadCraft] service entry is appended to Root/etc/SystemServer.ini.
set -eu
SERENITY="${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}"
BUILD="${SERENITY_BUILD_DIR:-$SERENITY/Build/x86_64clang}"
ROOT="$BUILD/Root"
APP="${1:-$HOME/cadcraft-port/cadcraft-rust/target/x86_64-unknown-serenity/debug/cadcraft-serenity}"

[ "$(id -u)" = 0 ] || { echo "make-image-upstream: needs root (sudo)"; exit 2; }
[ -d "$ROOT/bin" ] || { echo "make-image-upstream: no installed Root at $ROOT"; exit 2; }

echo "[upstream] installing $APP into Root/bin"
install -m 755 "$APP" "$ROOT/bin/cadcraft-serenity"

# SKIP_TESTS keeps the test suite out of the build, so nothing creates /usr/Tests - but Base/etc/fstab mounts it
# and init calls mount -a, which fails on the missing mount point and drops the system into emergency mode.
# Create it in the install tree (with a file, so rsync carries the directory) before the image is assembled.
mkdir -p "$ROOT/usr/Tests"
: > "$ROOT/usr/Tests/.keep"

# Base/etc/SystemServer.ini is the full service table; Root only ships one if something overrode it. Start from
# Base's copy, or the image's service table would be just the section appended below (measured: "Activating 1
# services" and a black screen).
if [ ! -s "$ROOT/etc/SystemServer.ini" ] && [ -f "$SERENITY/Base/etc/SystemServer.ini" ]; then
    cp "$SERENITY/Base/etc/SystemServer.ini" "$ROOT/etc/SystemServer.ini"
fi

if ! grep -q '^\[CadCraft\]' "$ROOT/etc/SystemServer.ini" 2>/dev/null; then
    echo "[upstream] adding [CadCraft] to Root/etc/SystemServer.ini"
    cat >> "$ROOT/etc/SystemServer.ini" <<'EOF'

[CadCraft]
Executable=/bin/cadcraft-serenity
User=anon
SystemModes=graphical
EOF
fi

# `Meta/build-root-filesystem.sh` rsyncs the toolchain's *target* libraries and C++ headers into the image:
#   Toolchain/Local/clang/lib/x86_64-unknown-serenity/*          -> /usr/lib
#   Toolchain/Local/clang/include/x86_64-unknown-serenity/c++/*  -> /usr/include/x86_64-unknown-serenity/c++
# A Serenity-built LLVM has those directories; this host's substitute toolchain keeps the same files in the
# sysroot and in include/c++. Bind them into place for the duration of the build (root only, no source change).
TC="$SERENITY/Toolchain/Local/clang"
mkdir -p "$TC/lib/x86_64-unknown-serenity" "$TC/include/x86_64-unknown-serenity"
cleanup() {
    umount "$TC/lib/x86_64-unknown-serenity" 2>/dev/null || true
    umount "$TC/include/x86_64-unknown-serenity/c++" 2>/dev/null || true
}
trap cleanup EXIT INT TERM
mountpoint -q "$TC/lib/x86_64-unknown-serenity" || mount --bind "$ROOT/usr/lib" "$TC/lib/x86_64-unknown-serenity"
mkdir -p "$TC/include/x86_64-unknown-serenity/c++"
mountpoint -q "$TC/include/x86_64-unknown-serenity/c++" || mount --bind "$TC/include/c++" "$TC/include/x86_64-unknown-serenity/c++"

cd "$BUILD"
export SERENITY_SOURCE_DIR="$SERENITY" SERENITY_ARCH=x86_64 SERENITY_TOOLCHAIN=Clang
"$SERENITY/Meta/build-image-qemu.sh"
ls -l "$BUILD/_disk_image"
