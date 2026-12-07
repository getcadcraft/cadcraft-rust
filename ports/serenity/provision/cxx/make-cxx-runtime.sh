#!/bin/sh
# make-cxx-runtime.sh — the five C++ pieces a clang-21 SerenityOS build needs, from stock LLVM.
#
# None of them is shipped in this repo; all are built here from public sources:
#
#   $WORK/libcxx-headers/v1         LLVM ${LLVM_VERSION}'s libc++ headers + one line in __config
#   $WORK/cadcraft-rt/libclang_rt.builtins.a
#                                   compiler-rt builtins for x86_64-serenity
#   $WORK/llvm-src/build-libcxxabi/lib/libc++abi.a
#                                   libc++abi for x86_64-serenity, no exceptions, PIC
#   $WORK/serenity-stubs/unwind.o   the two libgcc_s symbols std's abort printer names (link/unwind.c)
#   $WORK/bin/x86_64-serenity-gcc   rustc's linker driver (link/x86_64-serenity-gcc)
#
#   ports/serenity/provision/cxx/make-cxx-runtime.sh
#   LLVM=… LLVM_PROJECT=… SERENITY_ROOT=… WORK=… make-cxx-runtime.sh
#
# LLVM_PROJECT is a checkout of llvm-project at ${LLVM_PROJECT_TAG} (runtimes + compiler-rt are used);
# this host keeps it at ~/cadcraft-port/llvm-src/llvm-project-llvmorg-21.1.8 (2.0 GB).
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../../../.." && pwd)
WORK=${WORK:-$HOME/cadcraft-port}
SERENITY=${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}
ROOT="$SERENITY/Build/x86_64clang/Root"
LLVM=${LLVM:-/usr/lib/llvm-21}
LLVM_PROJECT=${LLVM_PROJECT:-$WORK/llvm-src/llvm-project-llvmorg-21.1.8}
JOBS=${JOBS:-$(nproc)}

say() { printf '\n== %s\n' "$1"; }
[ -d "$LLVM_PROJECT/runtimes" ] || { echo "make-cxx-runtime: no llvm-project at $LLVM_PROJECT (set LLVM_PROJECT=)" >&2; exit 2; }

say "1/5 libc++ headers + the __serenity__ line in __config"
WORK="$WORK" LLVM="$LLVM" "$HERE/make-libcxx-headers.sh"

[ -d "$ROOT/usr/lib" ] || { echo "make-cxx-runtime: no sysroot at $ROOT (build the OS first: ports/serenity/build-os.sh)" >&2; exit 2; }

say "2/5 compiler-rt builtins for x86_64-serenity"
cmake -S "$LLVM_PROJECT/compiler-rt/lib/builtins" -B "$WORK/llvm-src/build-builtins" -GNinja \
    -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_C_COMPILER="$LLVM/bin/clang" \
    -DCMAKE_C_COMPILER_TARGET=x86_64-serenity \
    -DCMAKE_C_FLAGS=-D__serenity__=1 \
    -DCMAKE_SYSROOT="$ROOT" \
    -DCOMPILER_RT_BUILD_BUILTINS=ON \
    -DCOMPILER_RT_DEFAULT_TARGET_ONLY=ON \
    -DLLVM_DIR="$LLVM/lib/cmake/llvm"
cmake --build "$WORK/llvm-src/build-builtins" -j "$JOBS"
mkdir -p "$WORK/cadcraft-rt"
cp "$WORK/llvm-src/build-builtins/lib/linux/libclang_rt.builtins-x86_64.a" "$WORK/cadcraft-rt/libclang_rt.builtins.a"

say "3/5 libc++abi for x86_64-serenity"
cmake -S "$LLVM_PROJECT/runtimes" -B "$WORK/llvm-src/build-libcxxabi" -GNinja \
    -DCMAKE_BUILD_TYPE=Release \
    -DLLVM_ENABLE_RUNTIMES=libcxxabi \
    -DCMAKE_C_COMPILER="$LLVM/bin/clang" \
    -DCMAKE_CXX_COMPILER="$LLVM/bin/clang++" \
    -DCMAKE_C_COMPILER_TARGET=x86_64-serenity \
    -DCMAKE_CXX_COMPILER_TARGET=x86_64-serenity \
    -DCMAKE_C_FLAGS="-D__serenity__=1 -isystem $WORK/libcxx-headers/v1 -fPIC" \
    -DCMAKE_CXX_FLAGS="-D__serenity__=1 -isystem $WORK/libcxx-headers/v1 -fno-exceptions -fPIC" \
    -DCMAKE_SYSROOT="$ROOT" \
    -DCMAKE_INSTALL_PREFIX="$ROOT/usr" \
    -DLIBCXXABI_ENABLE_SHARED=OFF \
    -DLIBCXXABI_USE_LLVM_UNWINDER=OFF \
    -DLIBCXXABI_ENABLE_EXCEPTIONS=OFF
cmake --build "$WORK/llvm-src/build-libcxxabi" -j "$JOBS"
[ -f "$WORK/llvm-src/build-libcxxabi/lib/libc++abi.a" ] || { echo "make-cxx-runtime: libc++abi.a did not build" >&2; exit 1; }

say "4/5 the unwinder stubs"
mkdir -p "$WORK/serenity-stubs"
"$LLVM/bin/clang" --target=x86_64-serenity -O2 -c "$REPO/ports/serenity/link/unwind.c" -o "$WORK/serenity-stubs/unwind.o"

say "5/5 rustc's linker driver"
mkdir -p "$WORK/bin"
cp "$REPO/ports/serenity/link/x86_64-serenity-gcc" "$WORK/bin/x86_64-serenity-gcc"
chmod 755 "$WORK/bin/x86_64-serenity-gcc"

echo
echo "C++ runtime pieces ready under $WORK"
echo "next: ports/serenity/provision/check.sh && ports/serenity/build-os.sh"
