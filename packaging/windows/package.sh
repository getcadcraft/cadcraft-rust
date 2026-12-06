#!/bin/sh
# Build the precompiled Windows package: a portable zip, and a setup wizard when Inno Setup is installed (the
# windows-latest runner has it). Runs on Windows under Git Bash, on the release machine or in CI.
#
#   packaging/windows/package.sh
set -eu
. "$(dirname "$0")/../common.sh"
case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*) ;;
    *) die "this package builds on Windows (found $(uname -s))" ;;
esac

VERSION=$(pkg_version)
NAME="cadcraft-$VERSION-windows-x86_64"
DIST=$(pkg_dist)
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}

say "building the desktop app (release)"
cargo build --release --locked -p cadcraft
say "drawing the icon (host build of the icon writer)"
cargo build --locked -p cadcraft-serenity
ICONS="$DIST/.icons-$VERSION"
rm -rf "$ICONS"
mkdir -p "$ICONS"
"$TARGET/debug/cadcraft-serenity.exe" "$ROOT/assets/samples/base-plan.dwg" --write-icons "$ICONS" --shot "$ICONS/.frame.ppm" >/dev/null || \
    "$TARGET/debug/cadcraft-serenity" "$ROOT/assets/samples/base-plan.dwg" --write-icons "$ICONS" --shot "$ICONS/.frame.ppm" >/dev/null
[ -f "$ICONS/app-cadcraft.ico" ] || die "the icon writer made no .ico"

STAGE="$DIST/$NAME"
rm -rf "$STAGE"
stage_file "$TARGET/release/cadcraft.exe" "$STAGE/cadcraft.exe" 755
stage_file "$ICONS/app-cadcraft.ico" "$STAGE/app-cadcraft.ico" 644
stage_file "$ICONS/app-cadcraft-256.png" "$STAGE/app-cadcraft-256.png" 644
stage_file "$ROOT/README.md" "$STAGE/README.md" 644
stage_file "$ROOT/LICENSE" "$STAGE/LICENSE" 644
stage_file "$ROOT/NOTICE" "$STAGE/NOTICE" 644
printf '%s\n' "$VERSION" > "$STAGE/VERSION"

( cd "$DIST" && rm -f "$NAME.zip" )
powershell -NoProfile -Command "Compress-Archive -Path '$(cygpath -w "$STAGE")\\*' -DestinationPath '$(cygpath -w "$DIST/$NAME.zip")' -Force" >/dev/null
say "zip: $(cygpath -w "$DIST/$NAME.zip")"

# The wizard: Inno Setup's compiler may or may not be on this machine; the portable zip is always there.
ISCC=""
for candidate in \
    "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" \
    "/c/Program Files/Inno Setup 6/ISCC.exe"; do
    [ -x "$candidate" ] && ISCC=$candidate && break
done
if [ -z "$ISCC" ] && command -v iscc >/dev/null 2>&1; then ISCC=$(command -v iscc); fi
if [ -n "$ISCC" ]; then
    say "building the setup wizard with $ISCC"
    "$ISCC" "/DMyVersion=$VERSION" "/DMySourceDir=$(cygpath -w "$STAGE")" "$ROOT/packaging/windows/cadcraft.iss" >/dev/null
    say "setup: $(cygpath -w "$DIST/cadcraft-$VERSION-windows-setup.exe")"
else
    say "no Inno Setup compiler found: the portable zip is the artifact (the release runner has ISCC)"
fi

SHA=$( cd "$DIST" && sha256sum "$NAME.zip" | cut -d' ' -f1 )
( cd "$DIST" && printf '%s  %s\n' "$SHA" "$NAME.zip" > "$NAME.zip.sha256" )
say "sha256: $SHA"
