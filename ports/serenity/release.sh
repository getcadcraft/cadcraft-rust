#!/bin/sh
# What a CadCraft release does for SerenityOS, in one command. Builds both SerenityOS programs from this tree,
# packages them with the software OpenGL and the C++ runtime, installs the package into a copy of each test image,
# boots it and starts each program, and prints what to publish. It uploads nothing.
#
#   ports/serenity/release.sh <version>            e.g. ports/serenity/release.sh 0.14.0
#
# Environment (defaults are the port's own layout; see ports/serenity/RELEASE.md):
#   CADCRAFT_PORT   the port directory                      default $HOME/cadcraft-port
#   OSMESA_DIR      directory with libOSMesa.so.8.0.0       default $CADCRAFT_PORT/softgl/build-mesa/src/gallium/targets/osmesa
#   TEST_IMAGES     "image.ext2:kernel [image2.ext2:kernel2 …]"   default: the image and kernel the port's OS build made
#   JOBS            parallel build jobs                     default 8
#   NO_BOOT=1       skip the boot tests (no KVM on this machine); the result then says so
set -eu
[ $# -eq 1 ] || { echo "usage: $0 <version>" >&2; exit 2; }
VERSION=${1#v}
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
PORT=${CADCRAFT_PORT:-$HOME/cadcraft-port}
SYSROOT=$PORT/serenity/Build/x86_64clang/Root
OSMESA_DIR=${OSMESA_DIR:-$PORT/softgl/build-mesa/src/gallium/targets/osmesa}
TEST_IMAGES=${TEST_IMAGES:-$PORT/serenity-build/disk.ext2:$PORT/serenity/Build/x86_64clang/Kernel/Kernel}
JOBS=${JOBS:-8}
DIST=${DIST:-$ROOT/dist}
say() { printf 'release: %s\n' "$*"; }
die() { printf 'release: %s\n' "$*" >&2; exit 1; }

[ -d "$SYSROOT/usr/lib" ] || die "no SerenityOS sysroot at $SYSROOT (ports/serenity/provision/README.md, OS-BUILD.md)"
[ -f "$OSMESA_DIR/libOSMesa.so.8.0.0" ] || die "no libOSMesa.so.8.0.0 in $OSMESA_DIR (ports/serenity/softgl/build.sh)"
cd "$ROOT"
if [ -n "$(git status --porcelain 2>/dev/null)" ]; then say "WARNING: the tree has uncommitted changes; the package will not match a commit"; fi
say "version $VERSION from $(git rev-parse --short HEAD 2>/dev/null || echo '?')"

# 1. the two programs. Separately: built together, cargo would give the all-apps window the CadCraft-only window's
#    text painter, and with it an import that upstream SerenityOS cannot satisfy.
say "building cadcraft-egui (all apps), release profile"
CC_OSMESA_DIR="$OSMESA_DIR" CC_SERENITY_SYSROOT_LIB="$SYSROOT/usr/lib" \
    "$HERE/build.sh" build --release --locked -j "$JOBS" -p cadcraft-egui-serenity
say "building cadcraft-serenity (the CadCraft-only window)"
"$HERE/build.sh" build --locked -j "$JOBS" -p cadcraft-serenity

# 2. the package
mkdir -p "$DIST"
VERSION=$VERSION EGUI=require DIST="$DIST" OSMESA="$OSMESA_DIR/libOSMesa.so.8.0.0" \
    EGUI_BIN="$ROOT/target/x86_64-unknown-serenity/release/cadcraft-egui" "$ROOT/packaging/serenity/package.sh"
TARBALL=$DIST/cadcraft-serenity-$VERSION-x86_64-serenity.tar.gz
[ -f "$TARBALL" ] || die "the package step did not write $TARBALL"

# 3. install into a copy of each test image, boot, start each program
RESULT="not booted (NO_BOOT=1)"
if [ "${NO_BOOT:-0}" != 1 ]; then
    n=0
    RESULT=""
    for pair in $TEST_IMAGES; do
        n=$((n + 1))
        image=${pair%%:*}
        kernel=${pair#*:}
        [ -f "$image" ] && [ -f "$kernel" ] || die "test image or kernel missing: $pair"
        copy=$DIST/release-test-$n.ext2
        cp --sparse=always "$image" "$copy"
        "$ROOT/packaging/serenity/install-into-image.sh" --image "$copy" --tarball "$TARBALL"
        say "image $n: starting the all-apps window"
        python3 "$HERE/e2e.py" --disk "$copy" --kernel "$kernel" --command "/bin/cadcraft-egui --model" --settle 20 \
            --no-canvas-check --shot "$DIST/release-test-$n-all-apps.png" || die "image $n: the all-apps window did not start"
        say "image $n: starting the CadCraft-only window"
        if python3 "$HERE/e2e.py" --disk "$copy" --kernel "$kernel" --command /bin/cadcraft-serenity \
            --shot "$DIST/release-test-$n-cadcraft.png"; then
            RESULT="$RESULT image $n: both windows start;"
        else
            # this window needs the LibGfx rotated-text patch in the system (PAINTER-ROTATED-TEXT.md)
            RESULT="$RESULT image $n: all-apps starts, the CadCraft-only window does NOT;"
        fi
        rm -f "$copy"
    done
fi

say "done: $RESULT"
say "look at the screenshots in $DIST before publishing: a window that starts is not a window that draws"
say "publish (by hand, on the owner's word):"
for f in "$TARBALL" "$TARBALL.sha256" "$DIST/cadcraft-serenity-$VERSION-port.tar.gz" "$DIST/cadcraft-serenity-$VERSION-port.tar.gz.sha256"; do
    [ -f "$f" ] && say "  $f"
done
