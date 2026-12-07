#!/bin/sh
# Build the precompiled SerenityOS package of CadCraft: a tarball a person installs WITHOUT compiling, plus its
# SHA-256 and an external Serenity port that installs the same tarball.
#
#   packaging/serenity/package.sh                     # build the target binary if needed, then package it
#   NO_BUILD=1 packaging/serenity/package.sh          # package the binary already at BIN
#   VERSION=0.8.2-rust.1 packaging/serenity/package.sh # name the artifact for a release (the tag is v0.8.2-rust.1)
#   BIN=/path/to/cadcraft-serenity packaging/serenity/package.sh
#
# What lands in dist/:
#   cadcraft-serenity-<version>-x86_64-serenity.tar.gz         bin/, res/, share/doc/cadcraft/, install.sh, VERSION
#   cadcraft-serenity-<version>-x86_64-serenity.tar.gz.sha256  for `sha256sum -c`
#   Ports/CadCraft/package.sh                                  an external Serenity port, URL and hash filled in
set -eu
. "$(dirname "$0")/../common.sh"

VERSION=$(pkg_version)
BIN=${BIN:-$ROOT/target/x86_64-unknown-serenity/debug/cadcraft-serenity}

if [ ! -x "$BIN" ]; then
    if [ "${NO_BUILD:-0}" = 1 ]; then
        die "no SerenityOS binary at $BIN (unset NO_BUILD to build it, or pass BIN=...)"
    fi
    say "no SerenityOS binary at $BIN: building it with ports/serenity/build-gui.sh"
    "$ROOT/ports/serenity/build-gui.sh"
    [ -x "$BIN" ] || die "the build did not produce $BIN"
fi

DIST=$(pkg_dist)
NAME="cadcraft-serenity-$VERSION-x86_64-serenity"
STAGE="$DIST/$NAME"
say "packaging $BIN as $NAME"

rm -rf "$STAGE"
stage_file "$BIN" "$STAGE/bin/cadcraft-serenity" 755
stage_file "$ROOT/ports/serenity/appicons/app-cadcraft-16.png" "$STAGE/res/icons/16x16/app-cadcraft.png" 644
stage_file "$ROOT/ports/serenity/appicons/app-cadcraft-32.png" "$STAGE/res/icons/32x32/app-cadcraft.png" 644
stage_file "$ROOT/README.md" "$STAGE/share/doc/cadcraft/README.md" 644
stage_file "$ROOT/LICENSE" "$STAGE/share/doc/cadcraft/LICENSE" 644
stage_file "$ROOT/NOTICE" "$STAGE/share/doc/cadcraft/NOTICE" 644
stage_file "$ROOT/packaging/serenity/install.sh" "$STAGE/install.sh" 755
# The binary is linked against libcxxrt.so (ports/serenity/build-cxxrt.sh), which no SerenityOS image has unless it was
# built by this port's recipe: without it the loader says "Could not find required shared library: libcxxrt.so"
# (measured on a GNU-toolchain image). It travels with the package and the installers put it in /usr/lib.
CXXRT=${CXXRT:-${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}/Build/x86_64clang/Root/usr/lib/libcxxrt.so}
[ -f "$CXXRT" ] || die "no libcxxrt.so at $CXXRT (run ports/serenity/build-cxxrt.sh, or pass CXXRT=...)"
stage_file "$CXXRT" "$STAGE/lib/libcxxrt.so" 644
printf '%s\n' "$VERSION" > "$STAGE/VERSION"

# The launcher: no Arguments (an end user has no /home/anon/plan.dxf). Category is the tree's own spelling, ampersand
# included, because the category string is the Taskbar menu's key (SER138).
mkdir -p "$STAGE/res/apps"
cat > "$STAGE/res/apps/CadCraft.af" <<AF
[App]
Name=CadCraft
Executable=/bin/cadcraft-serenity
Description=CadCraft (Rust test version): a 2D CAD drawing application
Category=Gra&phics
IconPath=/res/icons/16x16/app-cadcraft.png
AF
chmod 644 "$STAGE/res/apps/CadCraft.af"

# The all-apps window: the egui interface (every app, the 3D ones included) drawn by Mesa's software OpenGL
# (ports/serenity/softgl/README.md). It ships when its binary and the Mesa library are there; EGUI=require makes
# their absence an error (a release), EGUI=0 leaves it out.
EGUI_BIN=${EGUI_BIN:-$ROOT/target/x86_64-unknown-serenity/release/cadcraft-egui}
OSMESA=${OSMESA:-$HOME/cadcraft-port/mesa-src/build-serenity-llvm/src/gallium/targets/osmesa/libOSMesa.so.8.0.0}
STRIP=${STRIP:-/usr/lib/llvm-21/bin/llvm-strip}
if [ "${EGUI:-auto}" != 0 ] && [ -x "$EGUI_BIN" ] && [ -f "$OSMESA" ]; then
    say "adding the all-apps window: $EGUI_BIN with $OSMESA"
    mkdir -p "$STAGE/bin" "$STAGE/lib"
    "$STRIP" -o "$STAGE/bin/cadcraft-egui" "$EGUI_BIN" && chmod 755 "$STAGE/bin/cadcraft-egui"
    "$STRIP" -o "$STAGE/lib/libOSMesa.so.8" "$OSMESA" && chmod 644 "$STAGE/lib/libOSMesa.so.8"
    cat > "$STAGE/res/apps/CadCraftStudio.af" <<AF
[App]
Name=CadCraft Studio
Executable=/bin/cadcraft-egui
Description=CadCraft Studio (Rust test version): all eight apps, 2D and 3D
Category=Gra&phics
IconPath=/res/icons/16x16/app-cadcraft.png
AF
    chmod 644 "$STAGE/res/apps/CadCraftStudio.af"
elif [ "${EGUI:-auto}" = require ]; then
    die "the all-apps window is required but missing: $EGUI_BIN or $OSMESA (see ports/serenity/softgl/README.md)"
else
    say "no all-apps window in this package ($EGUI_BIN and $OSMESA are needed)"
fi

# The tarball has one top-level directory, so `tar xzf` never writes into the current directory and a Serenity port can
# use that directory as its workdir.
( cd "$DIST" && rm -f "$NAME.tar.gz" "$NAME.tar.gz.sha256" && tar -czf "$NAME.tar.gz" --owner=0 --group=0 --numeric-owner "$NAME" )
SHA=$( cd "$DIST" && sha256sum "$NAME.tar.gz" | cut -d' ' -f1 )
( cd "$DIST" && printf '%s  %s\n' "$SHA" "$NAME.tar.gz" > "$NAME.tar.gz.sha256" )

# The external Serenity port: `SERENITY_PORT_DIRS=<dist>/Ports` then `Ports/CadCraft/package.sh` (see the template).
PORTDIR="$DIST/Ports/CadCraft"
mkdir -p "$PORTDIR"
URL=$(pkg_url "$VERSION" "$NAME.tar.gz")
sed -e "s|@VERSION@|$VERSION|g" -e "s|@SHA256@|$SHA|g" -e "s|@URL@|$URL|g" \
    "$ROOT/packaging/serenity/Ports/CadCraft/package.sh.in" > "$PORTDIR/package.sh"
chmod +x "$PORTDIR/package.sh"
# and the port as a small downloadable bundle, for a release page: one file, one checksum
PORTBUNDLE="cadcraft-serenity-$VERSION-port.tar.gz"
( cd "$DIST" && rm -f "$PORTBUNDLE" "$PORTBUNDLE.sha256" && tar -czf "$PORTBUNDLE" Ports )
PORT_SHA=$( cd "$DIST" && sha256sum "$PORTBUNDLE" | cut -d' ' -f1 )
( cd "$DIST" && printf '%s  %s\n' "$PORT_SHA" "$PORTBUNDLE" > "$PORTBUNDLE.sha256" )

# The installers are part of the artifact, so the package checks them (packaging/serenity/selftest.sh): each has to write
# the port database line /bin/PackageManager -l prints, keep other ports' lines, and be re-runnable. The guest-side proof
# that the OS agrees is ports/serenity/os-packagemanager.png.
say ""
say "checking the installers"
"$ROOT/packaging/serenity/selftest.sh" "$DIST/$NAME.tar.gz" || die "the installers failed their selftest; not shipping this artifact"

say ""
say "artifact: $DIST/$NAME.tar.gz"
say "sha256:   $SHA"
say "port:     $PORTDIR/package.sh (bundle: $DIST/$PORTBUNDLE)"
say "ports sha256: $PORT_SHA"
say ""
say "install into an existing image (from the host, no compiler):"
say "  packaging/serenity/install-into-image.sh --image <disk.ext2> --tarball $DIST/$NAME.tar.gz"
say "install inside SerenityOS, as root: tar -x -f $NAME.tar.gz && cd $NAME && ./install.sh"
say "publish: upload the tarball, its .sha256 and Ports/ to the GitHub release $(pkg_tag "$VERSION")"
