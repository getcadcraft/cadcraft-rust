#!/bin/sh
# enable-cxxrt-link.sh — make a SerenityOS clang build tree link its userland C++ against libcxxrt.so.
#
# Why: clang 21 has no SerenityOS linker toolchain, so for `--target=x86_64-serenity` it hands the link to
# `/usr/bin/g++`, which appends its own `-lstdc++ -lm -lgcc_s -lgcc -lc`. Those defaults come before `-lc`, so
# the symbols Serenity's libc also defines (`std::nothrow`, `operator new`, `__cxa_pure_virtual`, the typeinfo
# vtables) bind to the *host* libstdc++ and every GUI library ends up with `DT_NEEDED libstdc++.so.6` — a library
# this target does not have. (`libgcc_s.so.1` came the same way, for `__extendhfsf2`.)
#
# `-nostdlib` on the shared link drops those defaults and keeps only what is named; naming `-lcxxrt` (the C++
# runtime built by build-cxxrt.sh) and `-lc` gives every DSO the ABI it needs and nothing it doesn't.
#
#   ports/serenity/enable-cxxrt-link.sh [serenity-root]     default: $SERENITY_ROOT or ~/cadcraft-port/serenity
set -eu
SERENITY="${1:-${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}}"
CACHE="$SERENITY/Build/x86_64clang/CMakeCache.txt"
ROOT="$SERENITY/Build/x86_64clang/Root"
[ -f "$CACHE" ] || { echo "enable-cxxrt-link: no $CACHE (configure the serenity clang build first)"; exit 2; }
[ -f "$ROOT/usr/lib/libcxxrt.so" ] || { echo "enable-cxxrt-link: no libcxxrt.so in $ROOT/usr/lib (run build-cxxrt.sh first)"; exit 2; }

FLAGS="-nostdlib -L$ROOT/usr/lib -Wl,--no-as-needed -lc -lcxxrt"
python3 - "$CACHE" "$FLAGS" <<'PY'
import re, sys
path, flags = sys.argv[1], sys.argv[2]
text = open(path).read()
key = "CMAKE_SHARED_LINKER_FLAGS:STRING="
if key in text:
    text = re.sub(re.escape(key) + r".*", key + flags, text, count=1)
else:
    text += f"\n{key}{flags}\n"
open(path, "w").write(text)
print("CMakeCache: CMAKE_SHARED_LINKER_FLAGS =", flags)
PY
PATH="$HOME/.local/bin:$PATH" cmake "$SERENITY/Build/x86_64clang" >/dev/null
echo "reconfigured; now rebuild the userland libraries, e.g.:"
echo "  ninja -C $SERENITY/Build/x86_64clang -j 8 LibGUI \\"
echo "        Userland/Libraries/LibC/install Userland/Libraries/LibGUI/install ..."
