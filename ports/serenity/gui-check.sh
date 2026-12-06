#!/bin/sh
# gui-check.sh — what the SerenityOS GUI binary promises at load time, checked statically.
#
# A linked ELF is not a running program: this walks the binary's DT_NEEDED list, collects every undefined
# dynamic symbol in it and in those DSOs, and reports which ones nothing in the set defines. What should be
# left is exactly two things, both provided by SerenityOS's Loader rather than by a library:
#   __dlopen/__dlsym/__dladdr/__dl_iterate_phdr/__dlclose   the loader's own hooks (weak in LibC)
#   __call_fini_functions/__create_new_tls_region/__free_tls_region/__environ_value   the same
# Anything else is a real gap.
#
#   ports/serenity/gui-check.sh [binary]      default: target/…/cadcraft-serenity from the repo root
set -eu
cd "$(dirname "$0")/../.."
BIN="${1:-target/x86_64-unknown-serenity/debug/cadcraft-serenity}"
ROOT="${SERENITY_ROOT:-$HOME/cadcraft-port/serenity}/Build/x86_64clang/Root"
export LC_ALL=C
[ -f "$BIN" ] || { echo "gui-check: no binary at $BIN (build it first: ports/serenity/build-gui.sh)"; exit 2; }

python3 - "$BIN" "$ROOT" <<'PY'
import os, subprocess, sys

binary, sysroot = sys.argv[1], sys.argv[2]

def dynamic_symbols(path, want_defined):
    out = subprocess.run(["readelf", "-Ws", path], capture_output=True, text=True).stdout
    result = set()
    for line in out.splitlines():
        parts = line.split()
        if len(parts) < 8:
            continue
        ndx, name = parts[6], parts[7].split("@")[0]
        if not name:
            continue
        if want_defined and ndx != "UND":
            result.add(name)
        elif not want_defined and ndx == "UND":
            result.add(name)
    return result

def needed(path):
    out = subprocess.run(["readelf", "-d", path], capture_output=True, text=True).stdout
    names = []
    for line in out.splitlines():
        if "(NEEDED)" in line and "[" in line and "]" in line:
            names.append(line[line.index("[") + 1 : line.index("]")])
    return names

defined = dynamic_symbols(binary, True)
undefined = dynamic_symbols(binary, False)
closure = [binary]
bogus = []
seen = set()
queue = needed(binary)
while queue:
    name = queue.pop()
    path = os.path.join(sysroot, "usr/lib", name)
    if not os.path.exists(path):
        # Measured 2026-11-08: Serenity's clang driver falls back to g++ when linking for a triple it has no
        # toolchain for (clang 21 knows no SerenityOS linker), and g++ adds -lstdc++/-lgcc_s unconditionally,
        # so the DSOs carry two NEEDED names that this target has no libraries for. They are *names only*:
        # the symbol pass below proves nothing in the closure references a symbol from either. Recorded, not
        # hidden: the boot test needs them satisfied (see ports/serenity/CXX-RUNTIME.md).
        bogus.append(name)
        continue
    if path in seen:
        continue
    seen.add(path)
    closure.append(path)
    defined |= dynamic_symbols(path, True)
    undefined |= dynamic_symbols(path, False)
    queue.extend(needed(path))

loader_hooks = {
    "__dlopen", "__dlsym", "__dladdr", "__dl_iterate_phdr", "__dlclose",
    "__call_fini_functions", "__create_new_tls_region", "__free_tls_region", "__environ_value",
    "__cxa_thread_atexit_impl",
}
# weak hooks the compiler emits and nothing needs to define
weak = {"_ITM_deregisterTMCloneTable", "_ITM_registerTMCloneTable", "__gmon_start__",
        "__cxa_finalize", "__cxa_atexit"}

missing = sorted(undefined - defined - loader_hooks - weak)
if bogus:
    print(f"NEEDED names with no library in the sysroot: {', '.join(sorted(set(bogus)))}")
print(f"closure: {len(closure)} objects ({', '.join(os.path.basename(p) for p in closure[1:])})")
print(f"undefined across the closure: {len(undefined)}; resolved: {len(undefined & defined)}; "
      f"loader hooks: {len(undefined & loader_hooks)}; missing: {len(missing)}")
for m in missing:
    print("  missing:", m)
sys.exit(1 if missing else 0)
PY
