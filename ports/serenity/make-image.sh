#!/bin/sh
# make-image.sh — build the SerenityOS boot disk from Base/ and the installed Root/.
#
# Meta/build-image-qemu.sh does this as root (or with fuse2fs --fakeroot). Neither is available here, so this
# script does the same two things unprivileged: lay Base + Root out in one directory with the structure
# Meta/build-root-filesystem.sh creates (directories, the symlinks that make /init and /bin/sh exist), then
# mke2fs -d that directory straight into an ext2 image.
#
#   ports/serenity/make-image.sh [out.ext2]        default: /media/BNG/serenity-build/disk.ext2
#
# Environment: SERENITY_ROOT (default ~/cadcraft-port/serenity), SERENITY_BUILD_DIR (default
# $SERENITY_ROOT/Build/x86_64clang), IMAGE_SIZE (default 1200M).
set -eu
SERENITY="${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}"
BUILD="${SERENITY_BUILD_DIR:-$SERENITY/Build/x86_64clang}"
OUT="${1:-/media/BNG/serenity-build/disk.ext2}"
STAGE="${STAGE:-$(dirname "$OUT")/image-root}"
SIZE="${IMAGE_SIZE:-1200M}"
# resolved here: the script `cd`s into the stage and then to /, so a relative path would look for /ports/serenity/appicons
ICONS="$(cd "$(dirname "$0")" && pwd)/appicons"
# the repository root, for the fallback version below: the script `cd`s away before it is used
REPO="$(cd "$(dirname "$0")/../.." && pwd)"

[ -d "$SERENITY/Base" ] || { echo "make-image: no Base/ in $SERENITY"; exit 2; }
[ -d "$BUILD/Root/bin" ] || { echo "make-image: no installed Root in $BUILD (run: ninja -C $BUILD install)"; exit 2; }

rm -rf "$STAGE"
mkdir -p "$STAGE"
cp -a "$SERENITY/Base/." "$STAGE/"
cp -a "$BUILD/Root/." "$STAGE/"

# The structure Meta/build-root-filesystem.sh creates. /init and the /bin aliases are not in Base or Root;
# without them the kernel spawns /init and gets ENOENT.
cd "$STAGE"
for dir in proc mnt tmp boot var/run usr/local usr/Ports usr/bin dev sys root \
           home/anon/Desktop home/anon/Downloads home/anon/Music home/anon/Pictures \
           home/anon/.config home/anon/.cache home/anon/.local/share usr/Tests; do
    mkdir -p "$dir"
done
chmod 700 boot
chmod 1777 tmp
echo "{}" > var/run/utmp
ln -sf /bin/init init
ln -sf Shell bin/sh
ln -sf less bin/more
ln -sf test "bin/["
for sum in md5sum sha1sum sha256sum sha512sum; do ln -sf checksum "bin/$sum"; done
ln -sf /bin/env usr/bin/env

cd /
rm -f "$OUT"
mke2fs -q -t ext2 -b 4096 -I 256 -d "$STAGE" -F "$OUT" "$SIZE"

# Permissions. Meta/build-root-filesystem.sh does this as root; without it the image is one uid (whoever ran the
# build) and three things break, all measured on this host:
#
#   * /home/anon must belong to anon (uid/gid 100, per Base/etc/passwd) or ConfigServer cannot create
#     ~/.config/<app>.ini (`open: Permission denied`), which aborts it, which makes every app that wants a
#     singleton service take IPCProcess::spawn_singleton_and_connect_to_process() and die on an unpledged
#     signal(SIGCHLD) — that was Taskbar's `Has not pledged sigaction`.
#   * /etc/WindowServer.ini must be owned by window (13) and writable, because WindowServer opens it for writing
#     (`open: Permission denied` otherwise, and it exits).
#   * the setuid/setgid bits below: keymap, su, passwd, ping, ... (keymap without them cannot open /dev/input).
#
# chown needs root; debugfs can set an inode's owner unprivileged, so this script stays runnable as a user.
# Optional overlay (extra files to bake in, e.g. the CadCraft binary and its SystemServer.ini entry).
if [ -n "${IMAGE_EXTRA:-}" ] && [ -d "$IMAGE_EXTRA" ]; then
    cp -a "$IMAGE_EXTRA/." "$STAGE/"
    echo "overlay: $IMAGE_EXTRA"
fi

# The app's launcher entry and its icons (SER138), *only when the binary is in the image*. The launcher and the binary
# are one install: an image with the menu entry and no program is worse than an image without either, and a stock image
# built from Root alone should not grow a CadCraft entry it cannot run. The art is drawn in code
# (`cc-serenity-gui::appicon`) and the PNGs here are its checked-in output (`--write-icons`), so the image build needs no
# host build step and no image library. ICONS is resolved at the top of the script, before any `cd`.
if [ -x "$STAGE/bin/cadcraft-serenity" ] && [ -d "$ICONS" ]; then
    mkdir -p "$STAGE/res/icons/16x16" "$STAGE/res/icons/32x32" "$STAGE/res/apps"
    [ -f "$ICONS/app-cadcraft-16.png" ] && cp "$ICONS/app-cadcraft-16.png" "$STAGE/res/icons/16x16/app-cadcraft.png"
    [ -f "$ICONS/app-cadcraft-32.png" ] && cp "$ICONS/app-cadcraft-32.png" "$STAGE/res/icons/32x32/app-cadcraft.png"
    [ -f "$ICONS/CadCraft.af" ] && cp "$ICONS/CadCraft.af" "$STAGE/res/apps/CadCraft.af"
    # The port database line, the same one `packaging/serenity/install.sh` writes and `/bin/PackageManager -l` prints:
    # an image baked with the app should answer "which ports are installed" the way an image installed into does.
    if [ -f "$STAGE/share/doc/cadcraft/VERSION" ]; then
        version=$(cat "$STAGE/share/doc/cadcraft/VERSION")
    else
        version=$(git -C "$REPO" describe --tags --always 2>/dev/null || echo 0.0.0)
    fi
    mkdir -p "$STAGE/usr/Ports"
    db="$STAGE/usr/Ports/installed.db"
    if [ -f "$db" ]; then
        grep -v "^manual CadCraft " "$db" > "$db.tmp" || true
        printf 'manual CadCraft %s\n' "$version" >> "$db.tmp"
        mv "$db.tmp" "$db"
    else
        printf 'manual CadCraft %s\n' "$version" > "$db"
    fi
    chmod 644 "$db"
    echo "launcher: CadCraft.af + app-cadcraft icons (installed.db: manual CadCraft $version)"
elif [ -d "$ICONS" ]; then
    echo "launcher: skipped (no bin/cadcraft-serenity in the image)"
fi

chmod 664 "$STAGE/etc/WindowServer.ini" 2>/dev/null || true
for pair in "su:4750" "passwd:4755" "ping:4755" "traceroute:4755" "keymap:4750" "shutdown:4750" \
            "reboot:4750" "pls:4750" "Escalator:4750" "utmpupdate:2755" "timezone:4750"; do
    name="${pair%%:*}"; mode="${pair##*:}"
    [ -f "$STAGE/bin/$name" ] && chmod "$mode" "$STAGE/bin/$name"
done
[ -f "$STAGE/res/kernel.map" ] && chmod 0400 "$STAGE/res/kernel.map"
[ -f "$STAGE/boot/Kernel" ] && chmod 0400 "$STAGE/boot/Kernel"

mke2fs -q -t ext2 -b 4096 -I 256 -d "$STAGE" -F "$OUT" "$SIZE"

# owner: uid:gid:path  (window = 13, wheel = 1, phys = 3, utmp = 5, anon = 100 — Base/etc/group, Base/etc/passwd)
own() { debugfs -w -R "sif $3 uid $1" "$OUT" >/dev/null 2>&1 || true; debugfs -w -R "sif $3 gid $2" "$OUT" >/dev/null 2>&1 || true; }
for path in /home/anon /home/anon/.config /home/anon/.cache /home/anon/.local /home/anon/.local/share \
            /home/anon/Desktop /home/anon/Documents /home/anon/Downloads /home/anon/Music \
            /home/anon/Pictures /home/anon/Source /home/anon/Tests /home/anon/Videos; do
    own 100 100 "$path"
done
own 13 13 /etc/WindowServer.ini
own 0 1 /bin/su;      own 0 1 /bin/passwd;    own 0 1 /bin/ping;      own 0 1 /bin/traceroute
own 0 1 /bin/pls;     own 0 1 /bin/Escalator
own 0 3 /bin/keymap;  own 0 3 /bin/shutdown;  own 0 3 /bin/reboot;    own 0 3 /bin/timezone
own 0 5 /bin/utmpupdate
own 0 0 /res/kernel.map; own 0 0 /boot/Kernel
