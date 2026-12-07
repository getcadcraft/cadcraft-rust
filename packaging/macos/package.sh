#!/bin/sh
# Build the precompiled macOS package: a CadCraft.app bundle (with the code-drawn .icns) zipped and in a .dmg.
# Runs on macOS, on the release machine or in CI; end users never compile.
#
#   packaging/macos/package.sh
#   CODESIGN_IDENTITY="Developer ID Application: ..." packaging/macos/package.sh   # sign when a certificate is present
#   NOTARY_PROFILE=... packaging/macos/package.sh                                  # also notarise the dmg (needs xcrun setup)
set -eu
. "$(dirname "$0")/../common.sh"
[ "$(uname -s)" = Darwin ] || die "this package builds on macOS (found $(uname -s))"

VERSION=$(pkg_version)
ARCH=$(uname -m)
NAME="cadcraft-$VERSION-macos-$ARCH"
DIST=$(pkg_dist)
TARGET=${CARGO_TARGET_DIR:-$ROOT/target}

say "building the desktop app (release)"
cargo build --release --locked -p cadcraft
say "drawing the icon (host build of the icon writer)"
cargo build --locked -p cadcraft-serenity
ICONS="$DIST/.icons-$VERSION"
rm -rf "$ICONS"
mkdir -p "$ICONS"
"$TARGET/debug/cadcraft-serenity" "$ROOT/assets/samples/base-plan.dwg" --write-icons "$ICONS" --shot /dev/null >/dev/null
[ -f "$ICONS/app-cadcraft.icns" ] || die "the icon writer made no .icns"

APP="$DIST/$NAME/CadCraft.app"
rm -rf "$DIST/$NAME"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$TARGET/release/cadcraft" "$APP/Contents/MacOS/cadcraft"
chmod 755 "$APP/Contents/MacOS/cadcraft"
cp "$ICONS/app-cadcraft.icns" "$APP/Contents/Resources/CadCraft.icns"
chmod 644 "$APP/Contents/Resources/CadCraft.icns"
cp "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE"
cp "$ROOT/NOTICE" "$APP/Contents/Resources/NOTICE"
printf '%s\n' "$VERSION" > "$APP/Contents/Resources/VERSION"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>CadCraft</string>
    <key>CFBundleDisplayName</key><string>CadCraft</string>
    <key>CFBundleIdentifier</key><string>com.getcadcraft.cadcraft</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleExecutable</key><string>cadcraft</string>
    <key>CFBundleIconFile</key><string>CadCraft</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSHumanReadableCopyright</key><string>CadCraft. Apache-2.0; see NOTICE.</string>
</dict>
</plist>
PLIST
chmod 644 "$APP/Contents/Info.plist"

# An unsigned app is fine to build but Gatekeeper will quarantine it; signing is the release machine's decision.
if [ -n "${CODESIGN_IDENTITY:-}" ]; then
    say "signing with $CODESIGN_IDENTITY"
    codesign --force --deep --options runtime --timestamp --sign "$CODESIGN_IDENTITY" "$APP"
fi

( cd "$DIST/$NAME" && ditto -c -k --sequesterRsrc --keepParent CadCraft.app "$DIST/$NAME.zip" )
hdiutil create -quiet -volname "CadCraft $VERSION" -srcfolder "$DIST/$NAME" -ov -format UDZO "$DIST/$NAME.dmg"
if [ -n "${NOTARY_PROFILE:-}" ] && [ -n "${CODESIGN_IDENTITY:-}" ]; then
    xcrun notarytool submit "$DIST/$NAME.dmg" --keychain-profile "$NOTARY_PROFILE" --wait
    xcrun stapler staple "$DIST/$NAME.dmg"
fi

SHA=$( cd "$DIST" && shasum -a 256 "$NAME.dmg" | cut -d' ' -f1 )
( cd "$DIST" && printf '%s  %s\n' "$SHA" "$NAME.dmg" > "$NAME.dmg.sha256" )
say ""
say "artifacts: $DIST/$NAME.zip, $DIST/$NAME.dmg (sha256 $SHA)"
say "install:   open the .dmg and drag CadCraft.app to Applications"
