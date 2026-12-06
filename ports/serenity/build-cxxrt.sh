#!/bin/sh
# build-cxxrt.sh — the one C++ runtime library this target has, built here.
#
# SerenityOS ships no C++ runtime for a clang build (its gcc toolchain brings libstdc++.so.6, and that
# cross-GCC does not build on this machine). The GUI libraries need the ABI: __dynamic_cast, the typeinfo
# vtables, the guard variables, the demangler, __cxa_thread_atexit. So this script produces `libcxxrt.so`:
#
#   libc++abi.a (built with -fno-exceptions, PIC, see CXX-RUNTIME.md)
#   + ports/serenity/gui-shim/cxxrt.cpp   (__extendhfsf2, __cxa_thread_atexit_impl — nobody else has them)
#   = one shared library, so every DSO and the executable bind the same __dynamic_cast and the same typeinfo
#     objects. RTTI identity across a shared-library boundary requires exactly one copy.
#
# It is linked with -nostdlib against the target sysroot on purpose: the clang driver falls back to g++ for
# this triple and would otherwise add the host's libstdc++/libgcc_s to the line.
#
#   ports/serenity/build-cxxrt.sh            build and install into the sysroot
set -eu
ROOT="${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}/Build/x86_64clang/Root"
LIBCXXABI="${LIBCXXABI:-$HOME/cadcraft-port/llvm-src/build-libcxxabi/lib/libc++abi.a}"
CLANG="${SERENITY_CLANG:-/usr/lib/llvm-21/bin/clang++}"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="${1:-$ROOT/usr/lib/libcxxrt.so}"

[ -f "$LIBCXXABI" ] || { echo "build-cxxrt: no libc++abi.a at $LIBCXXABI (see CXX-RUNTIME.md)"; exit 2; }

"$CLANG" --target=x86_64-serenity --sysroot="$ROOT" \
    -shared -nostdlib -fPIC -fno-exceptions -O2 \
    -L"$ROOT/usr/lib" -Wl,-soname,libcxxrt.so -o "$OUT" \
    -Wl,--whole-archive "$LIBCXXABI" -Wl,--no-whole-archive \
    "$HERE/gui-shim/cxxrt.cpp" \
    -Wl,--no-as-needed -lc -lpthread

echo "libcxxrt.so: $(stat -c%s "$OUT") bytes"
LC_ALL=C readelf -d "$OUT" | grep NEEDED | sed 's/^/  /'
for symbol in __dynamic_cast __cxa_guard_acquire __cxa_demangle __cxa_thread_atexit_impl __extendhfsf2; do
    printf '  %-28s ' "$symbol"
    if LC_ALL=C nm -D --defined-only "$OUT" | grep -q " $symbol\$"; then echo present; else echo MISSING; fi
done
