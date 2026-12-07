#!/bin/bash
# Mesa spike (llvmpipe): LLVM 21.1.8 libraries for the PR-recipe SerenityOS sysroot. Static, X86 only, no tools.
# Source: $P/llvm-src/serenity-port (the release tarball + SerenityOS's Toolchain/Patches/llvm/0002 and 0005).
# The table generator is the Ubuntu llvm-21 package's (same version), so nothing is built for the host.
#   @SOFTGL@/llvm-serenity-configure.sh     then: ninja -C $P/llvm-src/build-llvm -j 8
set -euo pipefail
P=$HOME/cadcraft-port
ROOT=$P/serenity/Build/x86_64clang/Root
SRC=$P/llvm-src/serenity-port
B=$P/llvm-src/build-llvm
CXX=$P/libcxx-serenity
export PATH="$HOME/.local/bin:$PATH"
C="-D__serenity__=1 -D__unix__=1 -fPIC"
CPP="$C -nostdinc++ -isystem $CXX/include/c++/v1 -fno-exceptions"
# A real link for configure checks, the way the port links everything: no driver defaults (clang 21 has no SerenityOS
# driver and would fall back to the host's gcc and its start files), the target's own libraries named. CMake repeats
# these flags within one link line, so crt0.o is given as an archive ($P/cadcraft-rt/libcrt0serenity.a, made with
# `llvm-ar rcs` from the sysroot's crt0.o) and pulled in once by -u _start; lld does not care about archive order.
LINK="-fuse-ld=lld -nostdlib -nostartfiles -Wl,-dynamic-linker,/usr/lib/Loader.so -Wl,-u,_start -L$ROOT/usr/lib -L$P/cadcraft-rt -lcrt0serenity -Wl,--no-as-needed -lc -lm -lpthread -lcxxrt $CXX/lib/libc++.a -lclang_rt.builtins"
cmake -G Ninja -S "$SRC/llvm" -B "$B" "$@" \
  -DCMAKE_BUILD_TYPE=Release -DCMAKE_INSTALL_PREFIX="$P/llvm-serenity" \
  -DCMAKE_SYSTEM_NAME=SerenityOS -DCMAKE_SYSTEM_PROCESSOR=x86_64 \
  -DCMAKE_C_COMPILER=/usr/lib/llvm-21/bin/clang -DCMAKE_CXX_COMPILER=/usr/lib/llvm-21/bin/clang++ \
  -DCMAKE_AR=/usr/lib/llvm-21/bin/llvm-ar -DCMAKE_NM=/usr/lib/llvm-21/bin/llvm-nm -DCMAKE_RANLIB=/usr/lib/llvm-21/bin/llvm-ranlib \
  -DCMAKE_C_COMPILER_TARGET=x86_64-serenity -DCMAKE_CXX_COMPILER_TARGET=x86_64-serenity -DCMAKE_ASM_COMPILER_TARGET=x86_64-serenity \
  -DCMAKE_SYSROOT="$ROOT" -DCMAKE_FIND_ROOT_PATH="$ROOT" \
  -DCMAKE_FIND_ROOT_PATH_MODE_PROGRAM=NEVER -DCMAKE_FIND_ROOT_PATH_MODE_LIBRARY=ONLY -DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=ONLY \
  -DCMAKE_C_FLAGS="$C" -DCMAKE_CXX_FLAGS="$CPP" -DCMAKE_ASM_FLAGS="$C" \
  -DCMAKE_EXE_LINKER_FLAGS="$LINK" -DCMAKE_POSITION_INDEPENDENT_CODE=ON \
  -DLLVM_TABLEGEN=/usr/lib/llvm-21/bin/llvm-tblgen -DLLVM_NATIVE_TOOL_DIR=/usr/lib/llvm-21/bin \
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
