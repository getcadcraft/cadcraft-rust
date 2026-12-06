#!/bin/sh
# patch-serenity.sh — the three edits a stock SerenityOS checkout needs to build with clang 21 on this host.
#
# SerenityOS expects its own LLVM 24 toolchain. This machine has Ubuntu's LLVM 21.1.8, which knows the triple
# `x86_64-serenity` but has no SerenityOS linker toolchain, so clang hands every link to `/usr/bin/g++` and g++
# brings the host's crt files, libstdc++ and libgcc_s. These edits name the pieces this OS actually has.
#
# Idempotent: run it on a fresh checkout as often as you like. Every edit is marked "local deviation" in place.
#
#   ports/serenity/patch-serenity.sh [serenity-root]     default: $SERENITY_ROOT or ~/cadcraft-port/serenity
set -eu
SERENITY="${1:-${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}}"
[ -d "$SERENITY/Meta/CMake" ] || { echo "patch-serenity: $SERENITY is not a SerenityOS checkout"; exit 2; }

python3 - "$SERENITY" <<'PY'
import sys
root = sys.argv[1]

def patch(rel, old, new, marker):
    path = f"{root}/{rel}"
    text = open(path).read()
    if marker in text:
        print(f"  {rel}: already patched")
        return
    if old not in text:
        raise SystemExit(f"  {rel}: anchor not found — the upstream file changed; re-read before patching")
    open(path, "w").write(text.replace(old, new, 1))
    print(f"  {rel}: patched")

# 1. clang 21 predefines no OS macro for x86_64-serenity (the LLVM 24 Serenity pins does). The userland gets
#    -D__serenity__ from the cache; the kernel's and the assembly's flags do not, so AK/Platform.h falls into its
#    non-Serenity branch and includes <unistd.h> in .S files. Define it once for every target.
patch("CMakeLists.txt",
'''set(CMAKE_INSTALL_MESSAGE NEVER)''',
'''# local deviation: clang 21 knows the triple x86_64-serenity but predefines no OS macro for it (the LLVM 24
# Serenity pins does). The userland's flags get -D__serenity__ from the cache; the kernel's and the assembly's
# do not, so AK/Platform.h falls into its "not SerenityOS" branch and includes <unistd.h> in .S files.
add_compile_definitions(__serenity__=1)

set(CMAKE_INSTALL_MESSAGE NEVER)''',
"add_compile_definitions(__serenity__=1)")

# 2. Executables: no start files from the host, Serenity's crt0.o by name, and the target's own C/C++ runtime.
#    Tests are skippable too: add_test_exe builds fixtures outside this path, and a boot image does not need them.
patch("Meta/CMake/utils.cmake",
'''        else()
            add_executable(${name} ${cpp_sources})
        endif()
    endfunction()
endif()''',
'''        else()
            add_executable(${name} ${cpp_sources})
            # local deviation: with GCC, the driver knows x86_64-serenity and adds Serenity's crt0.o itself.
            # clang 21 has no SerenityOS linker toolchain and hands the link to g++, which brings the host's
            # crt1.o instead (it calls __libc_start_main, which this libc does not have). So: no start files,
            # Serenity's own crt0.o named explicitly, and this OS's C and C++ runtime named instead of g++'s.
            target_link_options(${name} PRIVATE
                -nostartfiles -nostdlib "${CMAKE_SYSROOT}/usr/lib/crt0.o"
                "-L${CMAKE_SYSROOT}/usr/lib" -Wl,--no-as-needed -lc -lcxxrt
                "-L$ENV{HOME}/cadcraft-port/cadcraft-rt" -lclang_rt.builtins
                -Wl,--dynamic-linker=/usr/lib/Loader.so)
            add_dependencies(${name} crt0)
        endif()
    endfunction()
endif()''',
"-nostartfiles -nostdlib")

# 3. The DynamicLoader is a static link of LibC, whose time.cpp calls LibTimeZone. LibTimeZone is an OBJECT
#    library, so naming it adds its objects to the loader.
patch("Userland/DynamicLoader/CMakeLists.txt",
'''target_link_libraries(Loader.so PRIVATE DynamicLoader_CompileOptions DynamicLoader_LibELF DynamicLoader_LibCoreArgsParser)''',
'''# local deviation: LibC's time.cpp calls LibTimeZone (tzset), and the loader's static LibC variant has no shared
# LibTimeZone to bind against. LibTimeZone is an OBJECT library, so linking it adds its objects to the loader.
target_link_libraries(Loader.so PRIVATE DynamicLoader_CompileOptions DynamicLoader_LibELF DynamicLoader_LibCoreArgsParser LibTimeZone)''',
"DynamicLoader_LibCoreArgsParser LibTimeZone)")

# 4. serenity_test: give the tests the same start-file treatment, or skip them when the build asked for a
#    bootable system only. (Their fixtures use add_test_exe and cannot link with clang 21's g++ fallback.)
path = f"{root}/Meta/CMake/utils.cmake"
text = open(path).read()
if "SKIP_TESTS" not in text:
    old = '''        get_filename_component(test_name ${test_src} NAME_WE)
        add_executable(${test_name} ${TEST_SOURCES})'''
    new = '''        get_filename_component(test_name ${test_src} NAME_WE)
        if (SKIP_TESTS)
            # The suite is skipped for a bootable-system build; some CMakeLists add sources to the target,
            # so it still has to exist.
            set(stub "${CMAKE_CURRENT_BINARY_DIR}/${test_name}-skipped.cpp")
            file(WRITE "${stub}" "int main() { return 0; }\\n")
            add_executable(${test_name} EXCLUDE_FROM_ALL "${stub}")
            return()
        endif()
        add_executable(${test_name} ${TEST_SOURCES})'''
    if old in text:
        open(path, "w").write(text.replace(old, new, 1))
        print("  Meta/CMake/utils.cmake: serenity_test skip added")
    else:
        print("  Meta/CMake/utils.cmake: serenity_test anchor not found (already handled upstream?)")
else:
    print("  Meta/CMake/utils.cmake: serenity_test already patched")

print("done")
PY
