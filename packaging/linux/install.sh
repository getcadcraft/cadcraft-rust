#!/bin/sh
# Install CadCraft from this package.
#
#   sh install.sh            # /usr/local, needs root (sudo sh install.sh)
#   sh install.sh --user     # ~/.local, no root
#   sh install.sh --prefix /opt/cadcraft
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
PREFIX=/usr/local
PREFIX_SET=0
while [ $# -gt 0 ]; do
    case "$1" in
        --user) PREFIX="$HOME/.local"; PREFIX_SET=1; shift ;;
        --prefix)
            [ $# -ge 2 ] || { echo "install: --prefix needs a directory" >&2; exit 2; }
            PREFIX=$2; PREFIX_SET=1; shift 2 ;;
        -h|--help) sed -n '2,7p' "$0"; exit 0 ;;
        *) echo "install: unknown argument '$1'" >&2; exit 2 ;;
    esac
done
PREFIX=${PREFIX%/}
[ -x "$HERE/bin/cadcraft" ] || { echo "install: this is not a CadCraft package" >&2; exit 1; }
if [ "$PREFIX_SET" = 0 ] && [ "$(id -u)" != 0 ]; then
    echo "install: $PREFIX needs root; run 'sudo sh install.sh', or 'sh install.sh --user' for ~/.local" >&2
    exit 1
fi
mkdir -p "$PREFIX/bin" "$PREFIX/share/applications" "$PREFIX/share/icons/hicolor/256x256/apps" "$PREFIX/share/doc/cadcraft"
cp "$HERE/bin/cadcraft" "$PREFIX/bin/cadcraft"
chmod 755 "$PREFIX/bin/cadcraft"
cp "$HERE/share/applications/cadcraft.desktop" "$PREFIX/share/applications/cadcraft.desktop"
cp "$HERE/share/icons/hicolor/256x256/apps/cadcraft.png" "$PREFIX/share/icons/hicolor/256x256/apps/cadcraft.png"
for doc in README.md LICENSE NOTICE VERSION; do
    [ -f "$HERE/share/doc/cadcraft/$doc" ] && cp "$HERE/share/doc/cadcraft/$doc" "$PREFIX/share/doc/cadcraft/$doc"
done
# caches are optional: a desktop without them still finds the entry on the next login
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -t -f "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true
echo "CadCraft installed in $PREFIX"
echo "  $PREFIX/bin/cadcraft"
echo "  $PREFIX/share/applications/cadcraft.desktop"
echo "Run 'cadcraft' (or open CadCraft from your application menu)."
