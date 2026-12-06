#!/bin/sh
# build-os.sh — build a bootable SerenityOS with clang 21 on this host, from a stock checkout.
#
# The whole chain, in order:
#   1. patch-serenity.sh            four small edits (see that script) so clang 21's g++ fallback stops
#                                   injecting the host's crt/libstdc++
#   2. configure                    x86_64 + Clang, -nostdlib -lc -lcxxrt on every shared link
#   3. LibC, Loader, builtins       the sysroot a C++ userland needs (libcxxrt.so is built separately)
#   4. Kernel                      473 objects; links against compiler-rt builtins
#   5. install (SKIP_TESTS=ON)      ~350 binaries + 27 libs into Build/<...>/Root
#   6. make-image.sh                Base + Root + the symlinks /init and /bin/sh need -> ext2 image
#
# Prerequisites (measured):
#   * serenity/Toolchain/Local/clang -> a clang 21 (here: symlinks to /usr/lib/llvm-21)
#   * libc++abi built for the target  (ports/serenity/build-cxxrt.sh produces libcxxrt.so from it)
#   * compiler-rt builtins for the target at ~/cadcraft-port/cadcraft-rt/libclang_rt.builtins.a
#   * a PATH with a `ld.lld` (gcc's -fuse-ld=lld looks for it) and the x86_64-serenity-gcc Rust wrapper
#
#   ports/serenity/build-os.sh            build everything and the image
#   ports/serenity/build-os.sh kernel     stop after the kernel (the quick check)
set -eu
SERENITY="${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}"
BUILD="${SERENITY_BUILD_DIR:-$SERENITY/Build/x86_64clang}"
ROOT="$BUILD/Root"
HERE="$(cd "$(dirname "$0")" && pwd)"
JOBS="${JOBS:-12}"
STAGE="${1:-all}"

export PATH="$HOME/cadcraft-port/bin:$HOME/.local/bin:$PATH"
[ -x "$HOME/.local/bin/ld.lld" ] || ln -sf /usr/lib/llvm-21/bin/ld.lld "$HOME/.local/bin/ld.lld" 2>/dev/null || true

"$HERE/patch-serenity.sh" "$SERENITY"

# The build tree may live on another disk: Build/x86_64clang can be a symlink to it (this host keeps it on
# /media/BNG/serenity-build). CMake paths stay valid because the path string is unchanged.
if [ ! -f "$BUILD/CMakeCache.txt" ]; then
    PATH="$HOME/.local/bin:$PATH" cmake -S "$SERENITY" -B "$BUILD" -GNinja \
        -DSERENITY_TOOLCHAIN=Clang -DSERENITY_ARCH=x86_64 -DSKIP_TESTS=ON
fi
python3 - "$BUILD/CMakeCache.txt" "$ROOT" <<'PY'
import re, sys
cache, root = sys.argv[1], sys.argv[2]
text = open(cache).read()
shared = (f"-nostdlib -L{root}/usr/lib -Wl,--no-as-needed -lc -lcxxrt -lclang_rt.builtins")
if "CMAKE_SHARED_LINKER_FLAGS:STRING=" in text:
    text = re.sub(r"CMAKE_SHARED_LINKER_FLAGS:STRING=.*", f"CMAKE_SHARED_LINKER_FLAGS:STRING={shared}", text, count=1)
else:
    text += f"\nCMAKE_SHARED_LINKER_FLAGS:STRING={shared}\n"
open(cache, "w").write(text)
PY
PATH="$HOME/.local/bin:$PATH" cmake -S "$SERENITY" -B "$BUILD" -DSKIP_TESTS=ON >/dev/null

# libcxxrt.so: the target's C++ runtime (libc++abi + the two pieces nobody provides), built by build-cxxrt.sh.
[ -f "$ROOT/usr/lib/libcxxrt.so" ] || "$HERE/build-cxxrt.sh"

echo "[build-os] kernel"
PATH="$HOME/.local/bin:$PATH" ninja -C "$BUILD" -j "$JOBS" Kernel
[ "$STAGE" = "kernel" ] && exit 0

echo "[build-os] userland + install"
PATH="$HOME/.local/bin:$PATH" ninja -C "$BUILD" -j "$JOBS" install

echo "[build-os] image"
"$HERE/make-image.sh" "${IMAGE_OUT:-/media/BNG/serenity-build/disk.ext2}"
