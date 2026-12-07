#!/bin/sh
# serenity-host.sh — the host-side substitutions a stock SerenityOS checkout needs for a clang-21 build.
#
# SerenityOS builds with its own LLVM 24 toolchain. That toolchain does not build on this host, so the
# build tree uses Ubuntu's LLVM 21 behind a `Toolchain/Local/clang` whose binaries are symlinks and whose
# two compiler drivers are wrappers that add `--target`. Nothing is patched here (patch-serenity.sh does
# the source edits); this only creates the toolchain directory the build expects.
#
#   ports/serenity/provision/serenity-host.sh
#   LLVM=… SERENITY_ROOT=… serenity-host.sh
#
# Third-party pieces this script does NOT create (see README.md): the SerenityOS source tree itself,
# and jakt (`Toolchain/Local/jakt`) — either build it from source, or configure with -DENABLE_JAKT=OFF.
set -eu
SERENITY=${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}
LLVM=${LLVM:-/usr/lib/llvm-21}
LIBCXX=${CADCRAFT_LIBCXX:-$HOME/cadcraft-port/libcxx-headers/v1}
SYSROOT=${SERENITY_SYSROOT:-$SERENITY/Build/x86_64clang/Root}
TC="$SERENITY/Toolchain/Local/clang"

[ -d "$SERENITY/Meta/CMake" ] || { echo "serenity-host: $SERENITY is not a SerenityOS checkout" >&2; exit 2; }
[ -d "$LLVM/bin" ] || { echo "serenity-host: no clang at $LLVM" >&2; exit 2; }

mkdir -p "$TC/bin"
ln -sfn "$LLVM/include" "$TC/include"
ln -sfn "$LLVM/lib" "$TC/lib"

# Every tool under its own name: Serenity's CMake asks for `${TOOLCHAIN_PATH}/llvm-ar`, `llvm-tblgen` and
# so on (see Toolchain/CMake/ClangToolchain.txt.in), and those tools do not take --target.
for t in "$LLVM"/bin/*; do
    ln -sfn "$t" "$TC/bin/$(basename "$t")"
done

# The two compilers are the exception: they are wrappers that name the target, under the prefixed names and
# the plain ones. The plain ones matter: Serenity's Toolchain/CMake/ClangToolchain.txt.in sets
# CMAKE_CXX_COMPILER to ${TOOLCHAIN_PATH}/clang++, and a *serenity-built* clang there knows the triple and the
# headers already. A system LLVM does not, and some build steps call the compiler outside CMAKE_CXX_FLAGS (the
# jakt C++ interop probe is one: it compiles <new> with only --target), so both names must be the wrapper.
# `rm` first: an older run may have left a symlink at these paths.
for driver in clang clang++; do
    for name in "$driver" "x86_64-serenity-$driver"; do
        rm -f "$TC/bin/$name"
        cat > "$TC/bin/$name" <<EOF
#!/bin/sh
# --target: the triple clang 21 knows but does not select for this OS; -D__serenity__: the macro AK/Platform.h
# and the patched libc++ __config both key on (clang predefines none for this OS); -isystem: the *patched*
# libc++ headers; --sysroot: without it a target compile falls through to the HOST's /usr/include (libc++'s
# <stdlib.h> then pulls in glibc's bits/floatn.h, which does not compile for this target); -fPIC: the jakt
# runtime archives are linked into the userland, and Serenity's own toolchain is PIC by default - a non-PIC
# archive fails the link with "R_X86_64_32 ... recompile with -fPIC".
exec $LLVM/bin/$driver --target=x86_64-unknown-serenity -D__serenity__=1 -fPIC --sysroot=$SYSROOT -isystem $LIBCXX "\$@"
EOF
        chmod 755 "$TC/bin/$name"
    done
done

echo "toolchain: $TC -> $LLVM ($(find "$TC/bin" -maxdepth 1 -type l | wc -l) tool links, 2 driver wrappers)"
echo "next: ports/serenity/patch-serenity.sh && ports/serenity/build-os.sh"
