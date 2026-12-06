#!/bin/sh
# Build the precompiled Linux package: the desktop app, a desktop entry, the code-drawn icon and a one-command
# installer. Runs on the machine that publishes the release (or in CI); end users never compile.
#
#   packaging/linux/package.sh
#   VERSION=0.8.2-rust.1 packaging/linux/package.sh
#
# dist/cadcraft-<version>-linux-<arch>.tar.gz holds:
#   bin/cadcraft
#   share/applications/cadcraft.desktop
#   share/icons/hicolor/256x256/apps/cadcraft.png
#   share/doc/cadcraft/{README.md,LICENSE,NOTICE,VERSION}
#   install.sh                      (--prefix /usr/local, or --user for ~/.local)
set -eu
. "$(dirname "$0")/../common.sh"
[ "$(uname -s)" = Linux ] || die "this package builds on Linux (found $(uname -s))"

VERSION=$(pkg_version)
ARCH=$(uname -m)
case "$ARCH" in
    x86_64 | aarch64) ;;
    *) die "unsupported architecture '$ARCH' (x86_64 or aarch64)" ;;
esac
NAME="cadcraft-$VERSION-linux-$ARCH"
DIST=$(pkg_dist)
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}

say "building the desktop app (release)"
cargo build --release --locked -p cadcraft

# The icon is code, like every other asset: the app writes the PNG/ICO/ICNS from `cc_serenity_gui::appicon`.
say "drawing the icon (host build of the icon writer)"
cargo build --locked -p cadcraft-serenity
ICONS="$DIST/.icons-$VERSION"
rm -rf "$ICONS"
mkdir -p "$ICONS"
"$TARGET/debug/cadcraft-serenity" "$ROOT/assets/samples/base-plan.dwg" --write-icons "$ICONS" --shot /dev/null >/dev/null
[ -f "$ICONS/app-cadcraft-256.png" ] || die "the icon writer made no 256 px icon"

STAGE="$DIST/$NAME"
rm -rf "$STAGE"
stage_file "$TARGET/release/cadcraft" "$STAGE/bin/cadcraft" 755
stage_file "$ICONS/app-cadcraft-256.png" "$STAGE/share/icons/hicolor/256x256/apps/cadcraft.png" 644
stage_file "$ROOT/README.md" "$STAGE/share/doc/cadcraft/README.md" 644
stage_file "$ROOT/LICENSE" "$STAGE/share/doc/cadcraft/LICENSE" 644
stage_file "$ROOT/NOTICE" "$STAGE/share/doc/cadcraft/NOTICE" 644
stage_file "$ROOT/packaging/linux/install.sh" "$STAGE/install.sh" 755
printf '%s\n' "$VERSION" > "$STAGE/share/doc/cadcraft/VERSION"

mkdir -p "$STAGE/share/applications"
cat > "$STAGE/share/applications/cadcraft.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=CadCraft
GenericName=CAD drawing application
Comment=CadCraft (Rust test version): 2D CAD drawing
Exec=cadcraft %F
Icon=cadcraft
Terminal=false
Categories=Graphics;Engineering;VectorGraphics;
MimeType=application/dwg;application/dxf;image/vnd.dwg;image/vnd.dxf;
DESKTOP
chmod 644 "$STAGE/share/applications/cadcraft.desktop"

( cd "$DIST" && rm -f "$NAME.tar.gz" && tar -czf "$NAME.tar.gz" "$NAME" )
SHA=$( cd "$DIST" && sha256sum "$NAME.tar.gz" | cut -d' ' -f1 )
( cd "$DIST" && printf '%s  %s\n' "$SHA" "$NAME.tar.gz" > "$NAME.tar.gz.sha256" )

say ""
say "artifact: $DIST/$NAME.tar.gz"
say "sha256:   $SHA"
say "install:  tar xzf $NAME.tar.gz && cd $NAME && sh install.sh --user   (or sudo sh install.sh for /usr/local)"
