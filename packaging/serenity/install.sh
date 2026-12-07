#!/bin/sh
# Install CadCraft from this package into a SerenityOS root.
#
# Into a SerenityOS root you can write (a staged tree, or a root mounted writable), inside SerenityOS as root:
#
#     tar -x -f cadcraft-serenity-<version>-x86_64-serenity.tar.gz
#     cd cadcraft-serenity-<version>-x86_64-serenity
#     ./install.sh --root /some/writable/root
#
# A *running* SerenityOS mounts /bin read-only (/etc/fstab: immutable,ro), so the normal install is into the disk
# image, from the host:  packaging/serenity/install-into-image.sh --image <disk.ext2> --tarball <this tarball>
#
# Run it as `./install.sh` (or `/bin/sh install.sh`), not `sh install.sh`: SerenityOS's default Shell aliases
# `sh` to `Shell` in /etc/shellrc, which it reads when interactive or given `-c` (a script file skips the rc files,
# which is why the same command can seem to work from inside a script). The alias makes the alias target, `Shell`,
# parse the file - and `Shell`'s non-POSIX dialect has no `case`, so it is a syntax error. The shebang's `/bin/sh`
# (a symlink to the same program, invoked by that name) selects the POSIX parser.
#
# On the host, into a staged tree (no root, no SerenityOS source tree):
#
#     ./install.sh --root /tmp/serenity-root
#
# The package is self-contained: the binary is precompiled for x86_64-serenity, and the art is drawn in code.
#
# This is written for SerenityOS's own Shell as well as POSIX sh: it uses no `set -e`, no `${var%...}` expansions,
# and no `pwd` in a command substitution (the Shell's `$(cd ... && pwd)` loses the output and prints a job message).
# `dirname` is enough: the directory of the script is where its bin/ and res/ live.
HERE=$(dirname "$0")
ROOT=
while [ $# -gt 0 ]; do
    case "$1" in
        --root)
            [ $# -ge 2 ] || { echo "install: --root needs a directory" >&2; exit 2; }
            ROOT=$2
            shift 2
            ;;
        -h|--help)
            echo "usage: install.sh [--root DIR]"
            echo "  install CadCraft into / (inside SerenityOS, as root) or into the staged tree DIR"
            echo "  the package must stay next to this script: bin/ and res/ are read from its directory"
            exit 0
            ;;
        *)
            echo "install: unknown argument '$1'" >&2
            exit 2
            ;;
    esac
done
# "/" means the real root, and "" is how the paths below spell it; --root DIR creates DIR when it is missing.
# The checks compare prefixed strings because this Shell drops an empty quoted word, which would turn `[ "" = / ]`
# into a malformed test.
case "$ROOT" in
    /) ROOT= ;;
esac
if [ "x$ROOT" != x ]; then
    mkdir -p "$ROOT" || { echo "install: cannot create $ROOT" >&2; exit 1; }
fi
[ -x "$HERE/bin/cadcraft-serenity" ] || { echo "install: this is not a CadCraft package (no bin/cadcraft-serenity)" >&2; exit 1; }

# install_file <package path> <path under ROOT> <mode>
install_file() {
    src=$1
    dst=$2
    mode=$3
    if [ "x$mode" = x ]; then
        mode=644
    fi
    mkdir -p "$ROOT$(dirname "$dst")" || { echo "install: cannot create the directory for $ROOT$dst" >&2; exit 1; }
    cp "$HERE/$src" "$ROOT$dst" || {
        echo "install: cannot write $ROOT$dst" >&2
        echo "install: a running SerenityOS mounts /bin read-only; install into the disk image instead:" >&2
        echo "install:   packaging/serenity/install-into-image.sh --image <disk.ext2> --tarball <this tarball>" >&2
        exit 1
    }
    chmod "$mode" "$ROOT$dst" || { echo "install: cannot set the mode of $ROOT$dst" >&2; exit 1; }
    # /res and /bin belong to root; a staged tree on the host need not be owned by the person running this
    if [ "x$(id -u)" = x0 ]; then
        chown -R 0:0 "$ROOT$dst" || true
    fi
}

install_file bin/cadcraft-serenity /bin/cadcraft-serenity 755
install_file res/apps/CadCraft.af /res/apps/CadCraft.af 644
install_file res/icons/16x16/app-cadcraft.png /res/icons/16x16/app-cadcraft.png 644
install_file res/icons/32x32/app-cadcraft.png /res/icons/32x32/app-cadcraft.png 644
# the C++ runtime the binary needs; a system built by the port's own recipe has it already, and gets the same file again
if [ -f "$HERE/lib/libcxxrt.so" ]; then
    install_file lib/libcxxrt.so /usr/lib/libcxxrt.so 644
fi
# the all-apps window and the software OpenGL it draws with, when the package carries them
if [ -f "$HERE/bin/cadcraft-egui" ]; then
    install_file bin/cadcraft-egui /bin/cadcraft-egui 755
    install_file lib/libOSMesa.so.8 /usr/lib/libOSMesa.so.8 644
    install_file res/apps/CadCraftStudio.af /res/apps/CadCraftStudio.af 644
fi
mkdir -p "$ROOT/share/doc/cadcraft" || { echo "install: cannot create $ROOT/share/doc/cadcraft" >&2; exit 1; }
for doc in README.md LICENSE NOTICE; do
    if [ -f "$HERE/share/doc/cadcraft/$doc" ]; then
        cp "$HERE/share/doc/cadcraft/$doc" "$ROOT/share/doc/cadcraft/$doc" || {
            echo "install: cannot write $ROOT/share/doc/cadcraft/$doc" >&2
            exit 1
        }
    fi
done
version=0.0.0
if [ -f "$HERE/VERSION" ]; then
    cp "$HERE/VERSION" "$ROOT/share/doc/cadcraft/VERSION" || { echo "install: cannot write the version file" >&2; exit 1; }
    version=$(cat "$HERE/VERSION")
fi

# SerenityOS's package database. A port's install is its files *plus* one `manual <port> <version>` line in
# /usr/Ports/installed.db (`Ports/.port_include.sh`'s addtodb); /bin/PackageManager -l is what reads that file back, and
# without the line a working install is invisible to it. The port path calls this script and then addtodb, which sees
# the line already there and skips it, so a port install does not end up with two.
dbdir=$ROOT/usr/Ports
db=$dbdir/installed.db
mkdir -p "$dbdir" || { echo "install: cannot create $dbdir" >&2; exit 1; }
if [ -f "$db" ]; then
    # replacing a previous line makes a reinstall (and a version bump) one entry, not two
    grep -v "^manual CadCraft " "$db" > "$db.tmp" || true
    echo "manual CadCraft $version" >> "$db.tmp"
    mv "$db.tmp" "$db" || { echo "install: cannot update $db" >&2; exit 1; }
else
    echo "manual CadCraft $version" > "$db" || { echo "install: cannot write $db" >&2; exit 1; }
fi
chmod 644 "$db" || true

echo "CadCraft installed:"
echo "  $ROOT/bin/cadcraft-serenity"
echo "  $ROOT/res/apps/CadCraft.af  (Start menu: Graphics)"
echo "  $ROOT/usr/Ports/installed.db  (manual CadCraft $version; /bin/PackageManager -l lists it)"
echo "Log out and back in (or reboot) and the entry appears; run it from a terminal with: cadcraft-serenity"
