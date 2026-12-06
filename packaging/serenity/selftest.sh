#!/bin/sh
# selftest.sh - check both SerenityOS installers against the package tarball they ship in.
#
#   packaging/serenity/selftest.sh [tarball]
#
# Default tarball: the newest dist/cadcraft-serenity-*-x86_64-serenity.tar.gz.
#
# An install on SerenityOS is the files *plus* a `manual CadCraft <version>` line in /usr/Ports/installed.db: that file is
# the port database /bin/PackageManager -l prints, and a package whose installers skip the line is invisible to the OS
# even though its files are there. What this checks, for the staged install (install.sh) and for the image install
# (install-into-image.sh):
#
#   * the line is written, with the package's own VERSION
#   * another port's line in the database survives
#   * a second install replaces the line instead of adding a second one
#   * the binary keeps mode 0755 and owner 0:0 in the image, and the database 0644
#
# The guest-side proof that the OS agrees is ports/serenity/os-packagemanager.png (PackageManager -l lists the port).
# This runs with every `packaging/serenity/package.sh`; the image part needs e2fsprogs (mke2fs, debugfs) and is skipped
# with a note when they are absent.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)

fail() {
    echo "selftest: FAIL - $*" >&2
    exit 1
}
need() {
    # need <what> <actual> <expected>
    [ "$2" = "$3" ] || fail "$1: expected [$3], got [$2]"
}

TARBALL=${1:-}
if [ -z "$TARBALL" ]; then
    TARBALL=$(ls -t "$ROOT"/dist/cadcraft-serenity-*-x86_64-serenity.tar.gz 2>/dev/null | head -1 || true)
fi
[ -n "$TARBALL" ] || fail "no tarball: build one with packaging/serenity/package.sh, or pass the path"
[ -f "$TARBALL" ] || fail "no tarball at $TARBALL"

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT INT TERM
tar -xzf "$TARBALL" -C "$WORK"
PKG=$(find "$WORK" -mindepth 1 -maxdepth 1 -type d | head -1)
[ -n "$PKG" ] && [ -x "$PKG/bin/cadcraft-serenity" ] || fail "not a CadCraft package: $TARBALL"
VERSION=$(cat "$PKG/VERSION")

# stat's mode field: GNU stat first, then BSD / macOS stat (the package build runs on both kinds of host).
mode_of() {
    stat -c %a "$1" 2>/dev/null || stat -f %Lp "$1" 2>/dev/null
}

# --- the staged install, run twice -------------------------------------------------------------------------------
STAGE="$WORK/stage"
mkdir -p "$STAGE/usr/Ports"
printf 'manual Other 1.2\n' > "$STAGE/usr/Ports/installed.db"
( cd "$PKG" && ./install.sh --root "$STAGE" >/dev/null )
need "install.sh did not record the port" "$(cat "$STAGE/usr/Ports/installed.db")" "manual Other 1.2
manual CadCraft $VERSION"
need "install.sh did not install the binary" "$(mode_of "$STAGE/bin/cadcraft-serenity")" "755"
( cd "$PKG" && ./install.sh --root "$STAGE" >/dev/null )
need "a second install.sh added a second line" "$(cat "$STAGE/usr/Ports/installed.db")" "manual Other 1.2
manual CadCraft $VERSION"
need "install.sh lost the version file" "$(cat "$STAGE/share/doc/cadcraft/VERSION")" "$VERSION"
echo "selftest: staged install ok (manual CadCraft $VERSION, other ports kept, re-runnable)"

# --- the image install -------------------------------------------------------------------------------------------
if ! command -v mke2fs >/dev/null || ! command -v debugfs >/dev/null; then
    echo "selftest: skipping the image install (needs e2fsprogs: mke2fs, debugfs)"
    echo "selftest: PASS"
    exit 0
fi
IMGROOT="$WORK/image-root"
mkdir -p "$IMGROOT/usr/Ports" "$IMGROOT/bin" "$IMGROOT/res/apps" "$IMGROOT/res/icons/16x16" "$IMGROOT/res/icons/32x32"
printf 'manual Other 1.2\n' > "$IMGROOT/usr/Ports/installed.db"
IMAGE="$WORK/disk.ext2"
mke2fs -q -t ext2 -b 4096 -I 256 -d "$IMGROOT" -F "$IMAGE" 16M
( cd "$ROOT" && packaging/serenity/install-into-image.sh --image "$IMAGE" --tarball "$TARBALL" >/dev/null )
db() { debugfs -R "cat /usr/Ports/installed.db" "$IMAGE" 2>/dev/null; }
need "install-into-image.sh did not record the port" "$(db)" "manual Other 1.2
manual CadCraft $VERSION"
( cd "$ROOT" && packaging/serenity/install-into-image.sh --image "$IMAGE" --tarball "$TARBALL" >/dev/null )
need "a second install-into-image.sh added a second line" "$(db)" "manual Other 1.2
manual CadCraft $VERSION"
stat_of() { debugfs -R "stat $1" "$IMAGE" 2>/dev/null; }
need "the binary is not 0755 in the image" "$(stat_of /bin/cadcraft-serenity | sed -n 's/.*Mode:  *\([0-7]*\).*/\1/p')" "0755"
need "the binary is not owned by root in the image" "$(stat_of /bin/cadcraft-serenity | sed -n 's/^User: *\([0-9]*\).*/\1/p')" "0"
need "the database is not 0644 in the image" "$(stat_of /usr/Ports/installed.db | sed -n 's/.*Mode:  *\([0-7]*\).*/\1/p')" "0644"
echo "selftest: image install ok (manual CadCraft $VERSION, other ports kept, re-runnable)"
echo "selftest: PASS"
