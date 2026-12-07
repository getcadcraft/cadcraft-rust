#!/bin/sh
# Install a CadCraft SerenityOS package into an existing ext2 disk image, from the host: no SerenityOS source tree, no
# compiler, no boot needed to install. This is the end-user path on SerenityOS: the OS's own package manager
# (/bin/PackageManager) only reports what the port system recorded, and the Ports scripts are a developer build tool.
# The files are the package's own (/bin/cadcraft-serenity, /res/apps/CadCraft.af, the two icons) plus the database line
# that makes the package manager list it.
#
#   packaging/serenity/install-into-image.sh --image ~/serenity/disk.ext2 --tarball dist/cadcraft-serenity-*.tar.gz
#
# The image is written in place; the Start menu picks the entry up on the next boot.
set -eu
IMAGE=
TARBALL=
while [ $# -gt 0 ]; do
    case "$1" in
        --image) [ $# -ge 2 ] || { echo "install-into-image: --image needs a file" >&2; exit 2; }; IMAGE=$2; shift 2 ;;
        --tarball) [ $# -ge 2 ] || { echo "install-into-image: --tarball needs a file" >&2; exit 2; }; TARBALL=$2; shift 2 ;;
        -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
        *) echo "install-into-image: unknown argument '$1'" >&2; exit 2 ;;
    esac
done
[ -f "$IMAGE" ] || { echo "install-into-image: no image at '$IMAGE'" >&2; exit 2; }
[ -f "$TARBALL" ] || { echo "install-into-image: no tarball at '$TARBALL'" >&2; exit 2; }
command -v debugfs >/dev/null || { echo "install-into-image: e2fsprogs' debugfs is needed (apt install e2fsprogs)" >&2; exit 2; }

# The checksum the release publishes is the integrity check: a truncated download must not be written into an image.
if [ -f "$TARBALL.sha256" ]; then
    if command -v sha256sum >/dev/null 2>&1; then
        ( cd "$(dirname "$TARBALL")" && sha256sum -c "$(basename "$TARBALL").sha256" ) >/dev/null \
            || { echo "install-into-image: $TARBALL does not match its .sha256" >&2; exit 2; }
    elif command -v shasum >/dev/null 2>&1; then
        # macOS spells it shasum; the checksum file's two spaces separate the digest from the name
        want=$(cut -d' ' -f1 "$TARBALL.sha256")
        got=$(shasum -a 256 "$TARBALL" | cut -d' ' -f1)
        [ "$want" = "$got" ] || { echo "install-into-image: $TARBALL does not match its .sha256" >&2; exit 2; }
    fi
fi

debugfs -R "ls /" "$IMAGE" >/dev/null 2>&1 || { echo "install-into-image: '$IMAGE' is not an ext2 image debugfs can read" >&2; exit 2; }

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT INT TERM
tar -xzf "$TARBALL" -C "$WORK"
SRC=$(find "$WORK" -mindepth 1 -maxdepth 1 -type d | head -1)
[ -n "$SRC" ] && [ -x "$SRC/bin/cadcraft-serenity" ] || { echo "install-into-image: not a CadCraft package" >&2; exit 2; }

# write <package path> <image path> <octal mode>
write() {
    src=$1
    dst=$2
    mode=$3
    # an existing file would make debugfs refuse the write; removing it first is what makes this re-runnable
    debugfs -w -R "rm $dst" "$IMAGE" >/dev/null 2>&1 || true
    debugfs -w -R "write $src $dst" "$IMAGE" >/dev/null 2>&1 || { echo "install-into-image: cannot write $dst" >&2; exit 1; }
    for field in "mode $mode" "uid 0" "gid 0"; do
        debugfs -w -R "sif $dst $field" "$IMAGE" >/dev/null 2>&1 || { echo "install-into-image: cannot set $field on $dst" >&2; exit 1; }
    done
}

write "$SRC/bin/cadcraft-serenity" /bin/cadcraft-serenity 0100755
write "$SRC/res/apps/CadCraft.af" /res/apps/CadCraft.af 0100644
write "$SRC/res/icons/16x16/app-cadcraft.png" /res/icons/16x16/app-cadcraft.png 0100644
write "$SRC/res/icons/32x32/app-cadcraft.png" /res/icons/32x32/app-cadcraft.png 0100644
# the C++ runtime the binary needs (see package.sh); harmless on an image that already has it
if [ -f "$SRC/lib/libcxxrt.so" ]; then
    write "$SRC/lib/libcxxrt.so" /usr/lib/libcxxrt.so 0100644
fi
# the all-apps window and the software OpenGL it draws with, when the package carries them
if [ -f "$SRC/bin/cadcraft-egui" ]; then
    write "$SRC/bin/cadcraft-egui" /bin/cadcraft-egui 0100755
    write "$SRC/lib/libOSMesa.so.8" /usr/lib/libOSMesa.so.8 0100644
    write "$SRC/res/apps/CadCraftStudio.af" /res/apps/CadCraftStudio.af 0100644
fi

# The package database. SerenityOS records an installed port as a `manual <port> <version>` line in
# /usr/Ports/installed.db, written by the port's build (`Ports/.port_include.sh`, addtodb), and `/bin/PackageManager -l`
# prints exactly those lines. Files without the line leave the OS reporting a system with CadCraft in it as having no
# CadCraft, so the line is part of the install; the image's other entries are kept.
version=0.0.0
if [ -f "$SRC/VERSION" ]; then
    version=$(cat "$SRC/VERSION")
fi
if ! debugfs -R "stat /usr/Ports" "$IMAGE" >/dev/null 2>&1; then
    debugfs -w -R "mkdir /usr/Ports" "$IMAGE" >/dev/null 2>&1 || true
    debugfs -w -R "sif /usr/Ports mode 040755" "$IMAGE" >/dev/null 2>&1 || true
fi
db=/usr/Ports/installed.db
if debugfs -R "dump $db $WORK/installed.db" "$IMAGE" >/dev/null 2>&1; then
    echo "install-into-image: keeping the image's other installed ports"
else
    : > "$WORK/installed.db"
fi
# a re-run replaces the old line instead of adding a second one for the same port
grep -v "^manual CadCraft " "$WORK/installed.db" > "$WORK/installed.db.new" || true
printf 'manual CadCraft %s\n' "$version" >> "$WORK/installed.db.new"
write "$WORK/installed.db.new" "$db" 0100644

# debugfs writes are consistent, but an image is the person's disk: say so if a check finds a problem.
if command -v e2fsck >/dev/null; then
    e2fsck -fn "$IMAGE" >/dev/null 2>&1 || { echo "install-into-image: the image does not check clean (run e2fsck -fy '$IMAGE')" >&2; exit 1; }
fi

echo "CadCraft installed into $IMAGE:"
echo "  /bin/cadcraft-serenity"
echo "  /res/apps/CadCraft.af  (Start menu: Graphics)"
echo "  /usr/Ports/installed.db  (manual CadCraft <version>; PackageManager -l lists it)"
echo "Boot the image and the entry is there; no rebuild of SerenityOS was needed."
