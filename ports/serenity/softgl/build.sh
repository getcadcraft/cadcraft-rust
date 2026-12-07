#!/bin/bash
# Build the software OpenGL the all-apps window draws with, for the port's SerenityOS sysroot:
#   a static libc++ -> LLVM 21.1.8 (static, X86, no tools) -> Mesa 25.0.7 with llvmpipe and softpipe as libOSMesa.so.8
#
#   ports/serenity/softgl/build.sh [fetch|libcxx|llvm|mesa|all]        (default: all)
#
# Needs what the port already needs (the sysroot under $PORT/serenity/Build/x86_64clang/Root, the C++ runtime in
# $PORT/cadcraft-rt, clang/lld/llvm 21 in /usr/lib/llvm-21, cmake, ninja) plus meson and Python's mako:
#   MESON="meson" by default; set MESON="python3 /path/to/meson.py" and PYTHONPATH for unpacked copies.
# Network: `fetch` downloads the two source tarballs (checked against the sha256 below); the first `mesa` configure
# lets meson fetch its zlib 1.3.1 wrap (checksummed by the wrap file in Mesa's tree).
# Rebuild when the SerenityOS commit, LLVM, Mesa or one of the two patches here changes; not per CadCraft release.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
PORT=${CADCRAFT_PORT:-$HOME/cadcraft-port}
ROOT=$PORT/serenity/Build/x86_64clang/Root
JOBS=${JOBS:-8}
MESON=${MESON:-meson}
LLVM_VERSION=21.1.8
LLVM_SHA256=4633a23617fa31a3ea51242586ea7fb1da7140e426bd62fc164261fe036aa142
MESA_VERSION=25.0.7   # the last series with OSMesa (removed in 25.1.0)
MESA_SHA256=592272df3cf01e85e7db300c449df5061092574d099da275d19e97ef0510f8a6
W=$PORT/softgl
LLVM_SRC=$W/llvm-project-$LLVM_VERSION.src
MESA_SRC=$W/mesa-$MESA_VERSION
CXX=$PORT/libcxx-serenity
export PATH="$HOME/.local/bin:$PATH"
BIN=/usr/lib/llvm-21/bin
TOOLS=(-DCMAKE_C_COMPILER=$BIN/clang -DCMAKE_CXX_COMPILER=$BIN/clang++ -DCMAKE_AR=$BIN/llvm-ar -DCMAKE_NM=$BIN/llvm-nm
       -DCMAKE_RANLIB=$BIN/llvm-ranlib -DCMAKE_C_COMPILER_TARGET=x86_64-serenity -DCMAKE_CXX_COMPILER_TARGET=x86_64-serenity
       -DCMAKE_SYSROOT="$ROOT" -DCMAKE_BUILD_TYPE=Release -DCMAKE_POSITION_INDEPENDENT_CODE=ON)
C="-D__serenity__=1 -D__unix__=1 -fPIC"

fetch() {
    mkdir -p "$W"
    [ -f "$W/llvm.tar.xz" ] || curl -sSfL -o "$W/llvm.tar.xz" \
        "https://github.com/llvm/llvm-project/releases/download/llvmorg-$LLVM_VERSION/llvm-project-$LLVM_VERSION.src.tar.xz"
    [ -f "$W/mesa.tar.xz" ] || curl -sSfL -o "$W/mesa.tar.xz" "https://archive.mesa3d.org/mesa-$MESA_VERSION.tar.xz"
    echo "$LLVM_SHA256  $W/llvm.tar.xz" | sha256sum -c -
    echo "$MESA_SHA256  $W/mesa.tar.xz" | sha256sum -c -
    if [ ! -d "$LLVM_SRC" ]; then
        tar -C "$W" -xJf "$W/llvm.tar.xz" llvm-project-$LLVM_VERSION.src/{cmake,runtimes,libcxx,libcxxabi,libunwind,llvm,third-party,libc}
        patch -d "$LLVM_SRC" -p1 --no-backup-if-mismatch < "$HERE/llvm-$LLVM_VERSION-serenity.patch"
    fi
    if [ ! -d "$MESA_SRC" ]; then
        tar -C "$W" -xJf "$W/mesa.tar.xz"
        patch -d "$MESA_SRC" -p1 --no-backup-if-mismatch < "$HERE/mesa-$MESA_VERSION-serenity.patch"
    fi
}

# A static libc++ (the sysroot has headers only), with SerenityOS's own libc++ patch as carried in the LLVM patch.
libcxx() {
    cmake -G Ninja -S "$LLVM_SRC/runtimes" -B "$W/build-libcxx" "${TOOLS[@]}" \
        -DLLVM_ENABLE_RUNTIMES=libcxx -DCMAKE_INSTALL_PREFIX="$CXX" -DCMAKE_C_FLAGS="$C" -DCMAKE_CXX_FLAGS="$C" \
        -DCMAKE_TRY_COMPILE_TARGET_TYPE=STATIC_LIBRARY \
        -DLIBCXX_ENABLE_SHARED=OFF -DLIBCXX_ENABLE_STATIC=ON -DLIBCXX_ENABLE_STATIC_ABI_LIBRARY=OFF \
        -DLIBCXX_CXX_ABI=system-libcxxabi -DLIBCXX_CXX_ABI_INCLUDE_PATHS="$LLVM_SRC/libcxxabi/include" \
        -DLIBCXX_HAS_PTHREAD_API=ON -DLIBCXX_USE_COMPILER_RT=ON -DLIBCXX_ENABLE_EXCEPTIONS=OFF -DLIBCXX_ENABLE_RTTI=ON \
        -DLIBCXX_ENABLE_LOCALIZATION=ON -DLIBCXX_ENABLE_FILESYSTEM=ON -DLIBCXX_ENABLE_TIME_ZONE_DATABASE=OFF \
        -DLIBCXX_ENABLE_RANDOM_DEVICE=ON -DLIBCXX_ENABLE_MONOTONIC_CLOCK=ON \
        -DLIBCXX_INCLUDE_BENCHMARKS=OFF -DLIBCXX_INCLUDE_TESTS=OFF -DLIBCXX_HARDENING_MODE=none
    ninja -C "$W/build-libcxx" -j "$JOBS" cxx
    ninja -C "$W/build-libcxx" install-cxx install-cxx-headers
}

# LLVM's libraries. Configure checks are really linked, the way the port links everything: no driver defaults
# (clang 21 has no SerenityOS driver and would use the host's start files), the target's own libraries named.
# CMake repeats the flags within one link line, so crt0.o goes in as an archive pulled once by -u _start.
llvm() {
    "$BIN/llvm-ar" rcs "$PORT/cadcraft-rt/libcrt0serenity.a" "$ROOT/usr/lib/crt0.o"
    local link="-fuse-ld=lld -nostdlib -nostartfiles -Wl,-dynamic-linker,/usr/lib/Loader.so -Wl,-u,_start -L$ROOT/usr/lib -L$PORT/cadcraft-rt -lcrt0serenity -Wl,--no-as-needed -lc -lm -lpthread -lcxxrt $CXX/lib/libc++.a -lclang_rt.builtins"
    cmake -G Ninja -S "$LLVM_SRC/llvm" -B "$W/build-llvm" "${TOOLS[@]}" \
        -DCMAKE_INSTALL_PREFIX="$PORT/llvm-serenity" -DCMAKE_SYSTEM_NAME=SerenityOS -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
        -DCMAKE_ASM_COMPILER_TARGET=x86_64-serenity -DCMAKE_FIND_ROOT_PATH="$ROOT" \
        -DCMAKE_FIND_ROOT_PATH_MODE_PROGRAM=NEVER -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY \
        -DCMAKE_C_FLAGS="$C" -DCMAKE_ASM_FLAGS="$C" \
        -DCMAKE_CXX_FLAGS="$C -nostdinc++ -isystem $CXX/include/c++/v1 -fno-exceptions" -DCMAKE_EXE_LINKER_FLAGS="$link" \
        -DLLVM_TABLEGEN=$BIN/llvm-tblgen -DLLVM_NATIVE_TOOL_DIR=$BIN \
        -DLLVM_HOST_TRIPLE=x86_64-pc-serenity -DLLVM_DEFAULT_TARGET_TRIPLE=x86_64-pc-serenity \
        -DLLVM_TARGETS_TO_BUILD=X86 -DLLVM_ENABLE_PROJECTS= \
        -DBUILD_SHARED_LIBS=OFF -DLLVM_BUILD_LLVM_DYLIB=OFF -DLLVM_LINK_LLVM_DYLIB=OFF -DLLVM_ENABLE_PIC=ON \
        -DLLVM_BUILD_TOOLS=OFF -DLLVM_INCLUDE_TOOLS=OFF -DLLVM_BUILD_UTILS=OFF -DLLVM_INCLUDE_UTILS=OFF \
        -DLLVM_INCLUDE_TESTS=OFF -DLLVM_INCLUDE_EXAMPLES=OFF -DLLVM_INCLUDE_BENCHMARKS=OFF -DLLVM_INCLUDE_DOCS=OFF \
        -DLLVM_ENABLE_ZLIB=OFF -DLLVM_ENABLE_ZSTD=OFF -DLLVM_ENABLE_LIBXML2=OFF -DLLVM_ENABLE_TERMINFO=OFF \
        -DLLVM_ENABLE_LIBEDIT=OFF -DLLVM_ENABLE_LIBPFM=OFF -DLLVM_ENABLE_CURL=OFF -DLLVM_ENABLE_HTTPLIB=OFF \
        -DLLVM_ENABLE_BINDINGS=OFF -DLLVM_ENABLE_OCAMLDOC=OFF -DLLVM_ENABLE_PLUGINS=OFF \
        -DLLVM_ENABLE_THREADS=ON -DLLVM_ENABLE_RTTI=OFF -DLLVM_ENABLE_EH=OFF -DLLVM_ENABLE_ASSERTIONS=OFF \
        -DLLVM_ENABLE_LIBCXX=OFF -DLLVM_ENABLE_WARNINGS=OFF -DLLVM_ENABLE_BACKTRACES=OFF -DLLVM_ENABLE_CRASH_OVERRIDES=OFF
    ninja -C "$W/build-llvm" -j "$JOBS"
    ninja -C "$W/build-llvm" install > /dev/null
}

# Mesa: both software drivers in one libOSMesa.so.8; llvm-config-serenity stands in for the SerenityOS LLVM's own.
mesa() {
    mkdir -p "$W/build-mesa-cfg"
    sed -e "s|@PORT@|$PORT|g" -e "s|@SOFTGL@|$HERE|g" "$HERE/serenity-cross-llvm.ini.in" > "$W/build-mesa-cfg/serenity-cross-llvm.ini"
    ( cd "$MESA_SRC" && CADCRAFT_PORT="$PORT" $MESON setup "$W/build-mesa" --cross-file "$W/build-mesa-cfg/serenity-cross-llvm.ini" \
        --buildtype=release -Dstrip=false -Db_lundef=false -Db_ndebug=true -Ddefault_library=shared \
        -Dgallium-drivers=llvmpipe,softpipe -Dvulkan-drivers= -Dplatforms= \
        -Dosmesa=true -Dglx=disabled -Degl=disabled -Dgbm=disabled \
        -Dllvm=enabled -Dshared-llvm=disabled -Ddraw-use-llvm=true -Dcpp_rtti=false \
        -Dopengl=true -Dgles1=disabled -Dgles2=disabled -Dshared-glapi=enabled \
        -Dxmlconfig=disabled -Dexpat=disabled -Dzstd=disabled -Dshader-cache=disabled \
        -Dvalgrind=disabled -Dlibunwind=disabled -Dlmsensors=disabled \
        -Dgallium-va=disabled -Dgallium-vdpau=disabled -Dgallium-xa=disabled -Dgallium-nine=false \
        -Dzlib:default_library=static -Dbuild-tests=false -Dvideo-codecs= -Dmesa-clc=auto -Dintel-rt=disabled )
    CADCRAFT_PORT="$PORT" ninja -C "$W/build-mesa" -j "$JOBS"
    ls -la "$W/build-mesa/src/gallium/targets/osmesa/libOSMesa.so.8.0.0"
    echo "for the app build and the package: CC_OSMESA_DIR=$W/build-mesa/src/gallium/targets/osmesa  OSMESA=$W/build-mesa/src/gallium/targets/osmesa/libOSMesa.so.8.0.0"
}

case "${1:-all}" in
fetch) fetch ;;
libcxx) libcxx ;;
llvm) llvm ;;
mesa) mesa ;;
all) fetch; libcxx; llvm; mesa ;;
*) echo "usage: $0 [fetch|libcxx|llvm|mesa|all]" >&2; exit 2 ;;
esac
