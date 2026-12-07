#!/bin/bash
# Mesa spike: configure Mesa 25.0.7 (softpipe + OSMesa, nothing else) for the SerenityOS sysroot.
#   @SOFTGL@/mesa-configure.sh [--wipe]
set -euo pipefail
P=$HOME/cadcraft-port
export PYTHONPATH=$P/pytools/site
export PATH="$HOME/.local/bin:$PATH"
cd "$P/mesa-src/mesa-25.0.7"
python3 "$P/pytools/meson-1.12.1/meson.py" setup "$P/mesa-src/build-serenity-llvm" "$@" \
    --cross-file "$P/mesa-src/serenity-cross-llvm.ini" \
    --buildtype=release -Dstrip=false -Db_lundef=false -Db_ndebug=true \
    -Ddefault_library=shared \
    -Dgallium-drivers=llvmpipe,softpipe -Dvulkan-drivers= -Dplatforms= \
    -Dosmesa=true -Dglx=disabled -Degl=disabled -Dgbm=disabled -Dllvm=enabled -Dshared-llvm=disabled -Ddraw-use-llvm=true -Dcpp_rtti=false \
    -Dopengl=true -Dgles1=disabled -Dgles2=disabled -Dshared-glapi=enabled \
    -Dxmlconfig=disabled -Dexpat=disabled -Dzstd=disabled -Dshader-cache=disabled \
    -Dvalgrind=disabled -Dlibunwind=disabled -Dlmsensors=disabled \
    -Dgallium-va=disabled -Dgallium-vdpau=disabled -Dgallium-xa=disabled -Dgallium-nine=false \
    -Dzlib:default_library=static -Dbuild-tests=false -Dvideo-codecs= -Dmesa-clc=auto -Dintel-rt=disabled
