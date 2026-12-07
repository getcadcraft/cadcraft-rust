#!/bin/sh
# make-libcxx-headers.sh — the patched libc++ headers, on their own.
#
# Split out of make-cxx-runtime.sh because the OS build needs them *before* there is a sysroot: they are on
# every C++ compile line (`-isystem`), and without the __serenity__ line in __config a target compile stops
# with "No thread API". The rest of the C++ runtime (builtins, libc++abi) needs the sysroot, so it stays in
# make-cxx-runtime.sh.
#
#   ports/serenity/provision/cxx/make-libcxx-headers.sh
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
WORK=${WORK:-$HOME/cadcraft-port}
LLVM=${LLVM:-/usr/lib/llvm-21}

rm -rf "$WORK/libcxx-headers"
mkdir -p "$WORK/libcxx-headers"
cp -a "$LLVM/include/c++/v1" "$WORK/libcxx-headers/v1"
patch -p1 -d "$WORK/libcxx-headers" < "$HERE/__config.patch"
grep -q '__serenity__' "$WORK/libcxx-headers/v1/__config" || {
    echo "make-libcxx-headers: __config patch did not apply" >&2
    exit 1
}
echo "libc++ headers: $WORK/libcxx-headers/v1 (patched)"
