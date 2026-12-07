#!/bin/sh
# make-jakt.sh — Jakt, which SerenityOS's distribution needs.
#
# Some userland is written in Jakt (Weather, hello-world in this checkout), and `Meta/CMake/jakt.cmake` does
# not fail without the compiler: it *silently* forces `ENABLE_JAKT` off, so the image is built without those
# programs. Disabling it is therefore not a configuration of the distribution. This runs the tree's own
# `Toolchain/BuildJakt.sh`, which pins the Jakt commit (`JAKT_COMMIT_HASH`) and builds it for the target,
# rather than a substitute compiler.
#
#   ports/serenity/provision/make-jakt.sh
#
# Needs: the host clang toolchain (provision/serenity-host.sh), the patched libc++ headers
# (provision/cxx/make-libcxx-headers.sh), and network (it fetches that Jakt commit from GitHub).
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
SERENITY=${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}
JAKT="$SERENITY/Toolchain/Local/jakt"
TRIPLE=x86_64-unknown-serenity-unknown

[ -x "$SERENITY/Toolchain/BuildJakt.sh" ] || { echo "make-jakt: no $SERENITY/Toolchain/BuildJakt.sh" >&2; exit 2; }
[ -x "$SERENITY/Toolchain/Local/clang/bin/x86_64-serenity-clang++" ] || {
    echo "make-jakt: no host clang toolchain (run provision/serenity-host.sh first)" >&2
    exit 2
}

if [ -x "$JAKT/bin/jakt" ] && [ -f "$JAKT/usr/local/lib/$TRIPLE/libjakt_main_$TRIPLE.a" ] && [ -f "$JAKT/usr/local/lib/$TRIPLE/libjakt_runtime_$TRIPLE.a" ]; then
    echo "jakt: already built ($JAKT/bin/jakt, target runtime in usr/local/lib/$TRIPLE)"
    exit 0
fi

# PATH: provision/bin/install is the same-inode pass-through the header step needs, and the toolchain's bin
# comes before the system one so any bare `clang++` lookup during the support-lib build is the target wrapper
# (a host clang++ there produces non-PIC objects, which fail the userland link with "R_X86_64_32 ... -fPIC").
( PATH="$HERE/bin:$SERENITY/Toolchain/Local/clang/bin:$PATH"; CXX="$SERENITY/Toolchain/Local/clang/bin/x86_64-serenity-clang++"; \
  cd "$SERENITY/Toolchain" && bash ./BuildJakt.sh )

[ -x "$JAKT/bin/jakt" ] || { echo "make-jakt: BuildJakt.sh finished but $JAKT/bin/jakt is missing" >&2; exit 1; }
[ -f "$JAKT/usr/local/lib/$TRIPLE/libjakt_main_$TRIPLE.a" ] || {
    echo "make-jakt: no target runtime in $JAKT/usr/local/lib/$TRIPLE (jakt.cmake needs libjakt_main_*.a and libjakt_runtime_*.a)" >&2
    exit 1
}
echo "jakt: $JAKT/bin/jakt (target runtime: usr/local/lib/$TRIPLE)"
