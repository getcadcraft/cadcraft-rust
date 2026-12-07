#!/bin/bash
# Mesa spike (llvmpipe): a static libc++ for the PR-recipe SerenityOS sysroot, from LLVM 21.1.8 with
# SerenityOS's own libc++ patch (Toolchain/Patches/llvm/0005, three hunks placed by hand for this version).
# The sysroot had libc++ headers only. Output: $P/libcxx-serenity/{include/c++/v1,lib/libc++.a}
#   env JOBS=8 @SOFTGL@/libcxx-build.sh
set -euo pipefail
P=$HOME/cadcraft-port
ROOT=$P/serenity/Build/x86_64clang/Root
SRC=$P/llvm-src/serenity-port
B=$P/llvm-src/build-libcxx
OUT=$P/libcxx-serenity
export PATH="$HOME/.local/bin:$PATH"
FLAGS="-D__serenity__=1 -D__unix__=1 -fPIC"
cmake -G Ninja -S "$SRC/runtimes" -B "$B" \
  -DLLVM_ENABLE_RUNTIMES="libcxx" \
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$OUT" \
  -DCMAKE_C_COMPILER=/usr/lib/llvm-21/bin/clang -DCMAKE_CXX_COMPILER=/usr/lib/llvm-21/bin/clang++ \
  -DCMAKE_AR=/usr/lib/llvm-21/bin/llvm-ar -DCMAKE_NM=/usr/lib/llvm-21/bin/llvm-nm -DCMAKE_RANLIB=/usr/lib/llvm-21/bin/llvm-ranlib \
  -DCMAKE_C_COMPILER_TARGET=x86_64-serenity -DCMAKE_CXX_COMPILER_TARGET=x86_64-serenity \
  -DCMAKE_SYSROOT="$ROOT" \
  -DCMAKE_C_FLAGS="$FLAGS" -DCMAKE_CXX_FLAGS="$FLAGS" \
  -DCMAKE_TRY_COMPILE_TARGET_TYPE=STATIC_LIBRARY -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
  -DLIBCXX_ENABLE_SHARED=OFF -DLIBCXX_ENABLE_STATIC=ON -DLIBCXX_ENABLE_STATIC_ABI_LIBRARY=OFF \
  -DLIBCXX_CXX_ABI=system-libcxxabi -DLIBCXX_CXX_ABI_INCLUDE_PATHS="$SRC/libcxxabi/include" -DLIBCXX_HAS_PTHREAD_API=ON -DLIBCXX_USE_COMPILER_RT=ON \
  -DLIBCXX_ENABLE_EXCEPTIONS=OFF -DLIBCXX_ENABLE_RTTI=ON \
  -DLIBCXX_ENABLE_LOCALIZATION="${LOCALIZATION:-ON}" -DLIBCXX_ENABLE_FILESYSTEM="${FILESYSTEM:-ON}" \
  -DLIBCXX_ENABLE_TIME_ZONE_DATABASE=OFF -DLIBCXX_ENABLE_RANDOM_DEVICE=ON -DLIBCXX_ENABLE_MONOTONIC_CLOCK=ON \
  -DLIBCXX_INCLUDE_BENCHMARKS=OFF -DLIBCXX_INCLUDE_TESTS=OFF -DLIBCXX_HARDENING_MODE=none
ninja -C "$B" -j "${JOBS:-8}" -k 0 cxx
ninja -C "$B" install-cxx install-cxx-headers
ls -la "$OUT/lib/libc++.a"
