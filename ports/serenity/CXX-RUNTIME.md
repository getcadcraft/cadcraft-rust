# The C++ runtime on this target — measured, not assumed

CadCraft's SerenityOS frontend is C++ at the edge (LibGUI owns the window) and Rust everywhere else. SerenityOS
ships **no prebuilt C++ runtime for a clang build**: its `gcc` toolchain brings `libstdc++.so.6`, and building
that cross-GCC is the step that failed four times on this machine (see `STATUS.md`). So the GUI rung needed the
missing half of a C++ toolchain, and this note records what it is, how it was built, and how it was checked.

## What the libraries actually need

`LibGUI` + `LibGfx` + their 19 dependencies leave **1068** dynamic symbol references unresolved inside the
closure. SerenityOS's `libc.so` and the other userland libraries resolve 1056 of them. Nine more are hooks the
**Loader** provides at process start (`__dlopen`, `__dlsym`, `__dladdr`, `__dl_iterate_phdr`, `__dlclose`,
`__call_fini_functions`, `__create_new_tls_region`, `__free_tls_region`, `__environ_value`) — they are `weak` in
`LibC` and bound by the loader, exactly as on the real system.

That leaves **the C++ ABI**, 8 symbols:

| Symbol | What provides it |
|---|---|
| `__dynamic_cast` | libc++abi `private_typeinfo.cpp` |
| `_ZTVN10__cxxabiv117__class_type_infoE` | libc++abi `stdlib_typeinfo.cpp` |
| `_ZTVN10__cxxabiv120__si_class_type_infoE` | ” |
| `_ZTVN10__cxxabiv121__vmi_class_type_infoE` | ” |
| `__cxa_guard_acquire` / `__cxa_guard_release` | libc++abi `cxa_guard.cpp` |
| `__cxa_demangle` | libc++abi `cxa_demangle.cpp` |
| `__cxa_thread_atexit` | libc++abi `cxa_thread_atexit.cpp` |

`__cxa_atexit`, `__cxa_finalize`, `__cxa_pure_virtual` and `operator new`/`delete` are already in SerenityOS's
`LibC` — that is why the list is this short.

### The 14 symbols, who defines them here, and who calls them

Measured by intersecting each DSO's undefined dynamic symbols with the host libraries' exports, then finding the
call sites in the disassembly (`objdump -d`, call to `<sym>@plt`, mapped back to the containing function).

| Symbol | Defined in this closure by | Referenced by | Call site (source) |
|---|---|---|---|
| `__dynamic_cast` | **the executable** (libc++abi `private_typeinfo.cpp`) | `libgui.so`, `libriff.so` | `AK/TypeCasts.h:23` (`AK::downcast`), reached from `verify_cast<>` all over LibGUI (`Widget.cpp:159`, `TabWidget.cpp:177`, …); `RIFF::Detail::OwnedChunk::read_from_stream` |
| `_ZTVN10__cxxabiv117__class_type_infoE` | **the executable** | 19 of 23 DSOs | data only — the RTTI table every polymorphic type points at; no call |
| `_ZTVN10__cxxabiv120__si_class_type_infoE` | **the executable** | 17 DSOs | data only |
| `_ZTVN10__cxxabiv121__vmi_class_type_infoE` | **the executable** | 8 DSOs | data only (multiple/virtual inheritance) |
| `__cxa_guard_acquire` / `__cxa_guard_release` | **the executable** (libc++abi `cxa_guard.cpp`) | 8 DSOs incl. `libgui.so` | function-local `static`s: `LibGUI/DisplayLink.cpp:34` (`static HashMap<…> s_map;`), `GUI::ObjectClassRegistration::find`, `FileIconProvider::icon_for_executable` |
| `__cxa_demangle` | **the executable** (libc++abi `cxa_demangle.cpp`) | `libelf.so` | `AK/Demangle.h:20` ← `LibELF/Image.cpp:355` (`Image::find_demangled_function`) |
| `__cxa_thread_atexit` | **the executable** (libc++abi) → `__cxa_thread_atexit_impl` in `cxxrt.cpp` | `libcorebasic.so`, `libc.so` | `thread_local` with a real destructor: `LibCore/EventLoop.cpp:22`, `EventLoopImplementationUnix.cpp:33-34`; called from `Core::EventLoop::current/exec/spin_until` |
| `__cxa_pure_virtual` | `libc.so` | 14 DSOs | a pure virtual called at run time (a bug path) |
| `_Znwm`, `_ZdlPvm`, `_ZnwmRKSt9nothrow_t` | `libc.so` | 14–19 DSOs | every `new`/`delete`, and `new (nothrow)` (`adopt_nonnull_ref_or_enomem(new (nothrow) …)`) |
| `_ZSt7nothrow` | `libc.so` | 10 DSOs | the tag object for `new (std::nothrow)` |
| `__extendhfsf2` | **the executable** (`cxxrt.cpp`) | `libgfx.so` | `LibGfx/ImageFormats/JPEGXL/Common.h:75` (`bit_cast<_Float16>`), used by `Gfx::JPEGXL::LoadingContext::decode_image_header` and `read_frame` |

## Building libc++abi for x86_64-serenity

LLVM 21.1.8 (the same version as the host clang that compiles the tree), `runtimes` build, exceptions **off**
(SerenityOS compiles with `-fno-exceptions` — measured in `Meta/CMake/common_compile_options.cmake:61`), PIC on
(the archive goes into a PIE executable):

```sh
ROOT=$HOME/cadcraft-port/serenity/Build/x86_64clang/Root
CXXH=$HOME/cadcraft-port/libcxx-headers/v1
cmake -G Ninja -S llvm-project-llvmorg-21.1.8/runtimes -B build-libcxxabi \
  -DLLVM_ENABLE_RUNTIMES=libcxxabi \
  -DCMAKE_C_COMPILER=/usr/lib/llvm-21/bin/clang \
  -DCMAKE_CXX_COMPILER=/usr/lib/llvm-21/bin/clang++ \
  -DCMAKE_C_COMPILER_TARGET=x86_64-serenity -DCMAKE_CXX_COMPILER_TARGET=x86_64-serenity \
  -DCMAKE_SYSROOT=$ROOT \
  -DCMAKE_C_FLAGS="-D__serenity__=1 -isystem $CXXH -fPIC" \
  -DCMAKE_CXX_FLAGS="-D__serenity__=1 -isystem $CXXH -fno-exceptions -fPIC" \
  -DLIBCXXABI_ENABLE_EXCEPTIONS=OFF -DLIBCXXABI_USE_LLVM_UNWINDER=OFF \
  -DLIBCXXABI_ENABLE_SHARED=OFF -DLIBCXXABI_ENABLE_STATIC=ON \
  -DCMAKE_POSITION_INDEPENDENT_CODE=ON
ninja -C build-libcxxabi
cp build-libcxxabi/lib/libc++abi.a $ROOT/usr/lib/
```

It compiles on the first try, 20 translation units, 1.2 s — SerenityOS's libc is close enough to a POSIX libc
for libc++abi's non-exception subset. Two symbols are still nobody's, and live in `ports/serenity/gui-shim/cxxrt.cpp`:

* **`__extendhfsf2`** — a compiler-rt builtin (`_Float16` → `float`) that LibGfx's colour code calls. Written out
  in full, subnormals and NaNs included.
* **`__cxa_thread_atexit_impl`** — libc++abi's thread-local destructors call it; SerenityOS's LibC implements the
  process-wide `__cxa_atexit`, not the per-thread one. Implemented as one LIFO list per thread on a `pthread_key_t`
  whose destructor drains it.

## How the executable finds the ABI

The first arrangement here was static: libc++abi linked into the executable, and the eight symbols exported with
`-Wl,--export-dynamic-symbol` + `-Wl,--undefined` so `libgui.so` could resolve them from the main program
(`-rdynamic` alone also worked but kept every `_Unwind_*` reference alive, and this target has no `libgcc_s`).
It linked, and `gui-check.sh` reported 0 missing — but it was the wrong shape: a second copy of `__dynamic_cast`
and of the typeinfo objects in the process would break RTTI identity across the DSO boundary. It is now a shared
runtime (`libcxxrt.so`, below) and the executable exports nothing.

## Closed: one shared C++ runtime, and no `libstdc++` anywhere (SER38)

The DSOs used to carry `DT_NEEDED libstdc++.so.6` / `libgcc_s.so.1`. **That is gone.** Every GUI library now
names `libc.so` and `libcxxrt.so` and nothing else it does not have:

```
libgui.so.serenity  NEEDED  libc.so libcxxrt.so libelf… libgfx… libcore… (no stdc++, no gcc_s)
libgfx.so.serenity  NEEDED  libc.so libcxxrt.so libcompress… libcrypto… (no stdc++, no gcc_s)
libc.so             NEEDED  libc.so libcxxrt.so libsystem.so
```

Three things made that work, and the first is the one that mattered:

1. **`-nostdlib` on the shared link.** clang 21 hands `--target=x86_64-serenity` to `/usr/bin/g++`, which appends
   `-lstdc++ -lm -lgcc_s -lgcc -lc`; those come *before* `-lc`, so the symbols Serenity's libc also defines
   (`std::nothrow`, `operator new`, `__cxa_pure_virtual`, the typeinfo vtables) bound to the **host** libstdc++
   and the DSO kept it as a dependency. `-nostdlib` drops the defaults and keeps only what is named. (Measured
   along the way: `-nostdlib` alone makes the link *fail* — Serenity's own `-Wl,--no-allow-shlib-undefined`
   then finds `libc.so`'s and `libunicode.so`'s references to `__cxa_thread_atexit` and the typeinfo vtables
   unresolved. That is the proof the entries were real at link time, not decorative.)
2. **One shared runtime, `libcxxrt.so`** (`build-cxxrt.sh`): `libc++abi.a` (whole archive) + `cxxrt.cpp`,
   linked `-nostdlib -L$ROOT/usr/lib … -lc -lpthread`, so it names only the target's `libc.so`. Shared, not
   static, because RTTI identity across a DSO boundary needs **exactly one** `__dynamic_cast` and one set of
   typeinfo objects in the process — a static copy in the executable next to a copy in each DSO would compare
   unequal typeinfos and `dynamic_cast` would quietly start returning null.
3. **`libc.so` itself needed relinking** with the same flags: it carried the stale `libstdc++` dependency from
   the first build, and it is the last `DT_NEEDED` in the closure.

Reproduce, from a configured SerenityOS clang build tree:

```sh
ports/serenity/build-cxxrt.sh                 # libc++abi + cxxrt.cpp -> Root/usr/lib/libcxxrt.so
ports/serenity/enable-cxxrt-link.sh           # CMAKE_SHARED_LINKER_FLAGS += -nostdlib … -lcxxrt
ninja -C serenity/Build/x86_64clang -j 8 LibGUI \
      Userland/Libraries/LibC/install Userland/Libraries/LibGUI/install …   # relink + install
ports/serenity/build-gui.sh check             # rebuild the app, check the closure
```

What that leaves: the executable needs `libcxxrt.so` and the GUI libraries in the image, like any SerenityOS
binary needs its libraries. What it no longer needs is a `libstdc++` that does not exist.

The two fixes that would have avoided all of this are still the same, and still worth doing upstream: a clang
that knows `x86_64-serenity` (LLVM 24) — then the driver never falls back to g++ — or a SerenityOS CMake that
names its link line instead of inheriting a compiler's defaults.
