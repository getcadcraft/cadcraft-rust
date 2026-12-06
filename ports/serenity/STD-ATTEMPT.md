# Trying the std branch (rust-lang/rust#165303) — what happened

> **Outcome (2026-12-06):** this recipe is what the port now ships — `std` is built for the target in the ordinary
> build (`build.sh`, `run-tests.sh`, `build-gui.sh` all pass `-Zbuild-std=std,panic_abort`) — and the `no_std` shims
> this document describes as the alternative were removed in SER243. Read it as the record of how the toolchain was
> made, not as a description of the current tree.

Attempted 2026-11-07. Goal: build **real `std`** for SerenityOS from ADKaster's in-flight PRs and compile the suite
against it, instead of the `no_std` shims.

## What was set up

1. **Toolchain**: `rustup toolchain install nightly-2026-11-07` (closest to the PR head, which is `main` as of
   2026-11-07), copied to `~/cadcraft-port/toolchains/serenity-std`, linked as `rustup toolchain link serenity-std`.
2. **The std PR**: fetched `https://github.com/rust-lang/rust/pull/165303.diff` (32 files, +332/−14) and applied the
   **19 `library/` hunks** to that nightly's own `rust-src` — i.e. compiler and library from the same date, plus the
   PR's changes. (Copying the PR's whole `library/` tree failed: it is ahead of every released nightly —
   `#[rustc_never_returns_null_ptr]` unknown — so the diff-onto-matching-nightly route is the one that works.)
3. **libc**: the std PR depends on rust-lang/libc#5681, whose published branch `serenity-on-main` is
   **`1.0.0-alpha.5`**, while rust's `library/Cargo.toml` pins **`libc 0.2.191`**. The fork also has a
   `serenity-port` branch on **0.2.131** (what the PR author says they tested with). Took the 0.2.131 serenity
   module, grafted it onto a real **libc 0.2.191** (crates.io) with the two cfg hooks, bumped its version to satisfy
   `>=0.2.191`, and path-patched it into the std workspace.
4. Built with the JSON target (`ports/serenity/targets/x86_64-unknown-serenity.json`),
   `-Z build-std=std,panic_abort -Z build-std-features=compiler-builtins-mem`, `CARGO_INCREMENTAL=0`,
   `CARGO_PROFILE_DEV_DEBUG=0`, `-j 10`.

## What worked

- **`core` and `alloc` compile for the target**, and so do all of std's small dependencies
  (`cfg-if`, `compiler_builtins`, `hashbrown`, `panic_abort`, `rustc-demangle`, `rustc-literal-escaper`,
  `rustc-std-workspace-*`).
- The PR's library hunks apply cleanly to a matching nightly (one hunk off by 23 lines, fuzz handled it).
- Two libraries the patch expects exist as-is; the `os::serenity` module and `sys::pal::unix` tweaks need no changes.

## What worked, second attempt (the important part)

The first graft (0.2.131 module onto libc 0.2.191) stalled. The second attempt used the author's **newest** libc
(`serenity-on-main`, **1.0.0-alpha.5**) and bridged the version gap instead:

1. relaxed the `libc` requirement in the seven `library/*/Cargo.toml` manifests from `0.2.x` to `1.0.0-alpha.5`
   (path-patched to the fork);
2. one cast, because libc 1.0 changed `execvp`'s argv to `*const *mut c_char`:
   `libc::execvp(..., self.get_argv().as_ptr().cast())` in `std/src/sys/process/unix/unix.rs`;
3. **nothing else.** An earlier attempt also excluded serenity from `libc/src/new/mod.rs`'s `unistd` re-export; that
   was wrong and made it worse (it removed `STDIN_FILENO`/`STDOUT_FILENO`/`STDERR_FILENO`), so `libc-main` is used
   **pristine**. The only std edit is the cast below.

Result: **`std` builds for `x86_64-unknown-serenity`**, and a probe crate using `fs`, `env`, `SystemTime`, `thread`,
`Arc`/`Mutex` and `io::Write` compiles against it:

```
Compiling std v0.0.0 (.../library/std)
Compiling std-probe v0.1.0
Finished `dev` profile ... in 20.01s
```

Reproduced twice from a clean `target/`; the exact configuration is: nightly-2026-11-07 toolchain copy, the PR's
library hunks, **pristine** `libc-main` (`serenity-on-main`), the pin relaxation, the `execvp` cast, and
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 -j 8`.

With real `std`, dependencies that could never be converted to `no_std` now compile for the target:
**`jiff`** (time zones), **`encoding_rs`**, and `cc-clock` itself. That is the std PR proving itself on the thing the
`no_std` port had to work around.

## What blocked it (first attempt)

**libc 0.2.131's serenity module does not compile against 0.2.191 unmodified.** Fixed, in order:

| Error | Fix |
|---|---|
| `safe_f!` unknown (module written for 0.2.131's macros) | rewrote the eight `W*` helpers as plain `const fn`s |
| `f!` invocation without a `safe`/`unsafe` marker hit the macro's `compile_error!` fallback | rewrote the four `FD_*` helpers as plain fns |
| `src/new/mod.rs` re-exports a `unistd` module that does not exist for serenity | excluded `target_os = "serenity"` from that `cfg` block |

After those, **libc compiles without diagnostics but does not terminate**: >10 minutes at 99.9% CPU, RSS flat at
~65 MB, `wchan: futex_do_wait`, both under `setsid` and in the foreground (killed at 700 s). Earlier attempts also hit
two rustc crashes on `core` for this JSON target (SIGSEGV, and a DefIndex-out-of-range ICE) that
`CARGO_INCREMENTAL=0` avoids.

So the honest state, after the second attempt: **the std PR works**, and the published-branch mismatch is bridgeable
with two edits (a pin relaxation and one cast). What remains is not std but the suite's own Rayon fallbacks (see
below) and the final link.

## The CLI compiles for SerenityOS (2026-11-07, later the same day)

With real `std`, `cadcraft-cli` now gets through **every crate and its own compilation**; the build stops at the last
step with exactly one error:

```
error: linker `x86_64-serenity-gcc` not found
```

Zero type errors. The recipe (`ports/serenity/build-cli.sh`):

```sh
CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo +serenity-std build \
    --target ports/serenity/targets/x86_64-unknown-serenity.json \
    -Zjson-target-spec -Zbuild-std=std,panic_abort \
    -Zbuild-std-features=compiler-builtins-mem -j 6 -p cadcraft-cli
```

What it took, beyond the std toolchain:

| Item | Fix |
|---|---|
| workspace `libc` | the fork's coherent **0.2.131** branch (the 0.2.191 graft hangs rustc: even `-j 1` sits in `futex_do_wait` forever) |
| `libc` lints | three `Copy` derives in its serenity module (`missing_copy_implementations` is denied) |
| `getrandom` | vendored (`ports/serenity/vendor/getrandom`) with a serenity backend over `getentropy`, plus `inner_u32`/`inner_u64` |
| `socket2` | not available (needs `SOCK_RAW`, `IPV6_RECVHOPLIMIT`, … from libc); the CLI's LAN live server is gated off for the target and says so |
| `cc-io-dwg`'s `obj!` | no longer names `::alloc` (a std caller does not link it); uses a hidden `$crate::__macro_rt::Cow` |
| collection types | `hashbrown` at the boundaries with the no_std crates (`io-takeoff` script, `engine`'s `ws3d`), `m3d-tools` returned to std |
| rayon | back for the std-path crates (`detail`, `engine`, `io-cad`, `io-civil`, `io-ifc`, `ui-egui`), still off for the no_std set |
| clock/once gates | `cc-clock`, `cc-io-civil`, `cc-mcp`, `cc-live` un-gated (std provides them now) |

## The link, attempted (2026-11-08)

Two routes were tried to get a linker and a sysroot; both are blocked on this host, for concrete reasons.

**GNU cross-toolchain (`Meta/serenity.sh` GNU path).** The build dies in the *host* compiler, not in Serenity code:

```
[gcc/build] gimple-match-6.cc:68282: internal compiler error: Segmentation fault
[gcc/build]   during GIMPLE pass: local-fnsummary
[gcc/build] make[1]: *** [Makefile:1218: gimple-match-6.o] Error 1
```

This is host `gcc 15.2.0` (Ubuntu) crashing while compiling **gcc-16.2.0's own** `gimple-match-6.cc`. Reproduced at
`-O2` and at `-O1` (`CFLAGS`/`CXXFLAGS` patched in `Toolchain/BuildGNU.sh`), at `-j 32` and `-j 12`, on a clean tree —
so it is deterministic, not the earlier "flaky machine" story. It is a host-compiler bug (or a hardware fault), and
either way it is above SerenityOS's code.

**Clang toolchain (`Meta/serenity.sh build x86_64 Clang ...`).** Serenity's Clang path wants its own LLVM, fetched
from `https://github.com/llvm/llvm-project/archive/<pkg>` and built locally. The download returned 107 bytes
(`tar: this does not look like a tar archive`), and even a successful fetch would mean building LLVM from source —
hours, not a step in a port session. Clang 21.1.8 + LLD 21.1.8 *are* installed (`/usr/lib/llvm-21/bin`), so a
`.so`/`crt0.o`/`Loader` built by hand against them remains plausible, but Serenity's own driver insists on its
downloaded LLVM.

**What would unblock it:** a prebuilt `x86_64-serenity` toolchain (the project publishes none), a working GNU build on
a healthy host, or a sysroot extracted from any SerenityOS image (`/usr/lib/{libc.so,crt0.o,Loader.so}`) — after
which linking is a matter of `-C linker=... --sysroot=Build/x86_64/Root`. `ports/serenity/build-sysroot.sh` is ready
for that sysroot step.

## The Clang sysroot attempt, in detail (2026-11-08, second try)

With system LLVM 21.1.8 + LLD 21.1.8 (`/usr/lib/llvm-21/bin`) and the project's own driver bypassed, the chain got
much further than expected, and each gate is now named:

| Gate | What it wanted | What was done |
|---|---|---|
| `Toolchain/Local/clang` | the project builds its own LLVM 24.0.0git | created as a directory of symlinks to `/usr/lib/llvm-21/bin`, so `serenity.sh` skips `BuildClang.sh` |
| `x86_64-serenity-clang{,++}` | target-prefixed drivers `BuildJakt.sh` probes for | wrapper scripts adding `--target=x86_64-unknown-serenity` |
| Jakt | 1.3 MB tarball from `github.com/.../archive/` (503) | fetched via `codeload.github.com` (works) and extracted where the script expects it |
| Jakt's configure | static clang libs (`libclangBasic.a`) | `apt install libclang-21-dev liblld-21-dev` |
| Jakt's build | built with host gcc 15, which ICEs | `CC`/`CXX` = clang 21 → **zero ICEs** |
| LLVM version pin | exact `24.0.0git` commit | `CMakeLists.txt` check relaxed to a warning (documented local patch) |
| Raspberry Pi DTB | download, fails | `ENABLE_RASPBERRY_PI_DTB_DOWNLOAD=OFF` |
| CLDR data | 46 MB release download, times out in the build's fetcher | pre-fetched by hand, **SHA-256 verified** (`ba934cdd…`), placed in `Build/caches/CLDR/` |
| superbuild plumbing | inner `CMakeToolchain.txt` deleted with the build dir | regenerated by re-running the superbuild configure |

**Result: the inner CMake configure SUCCEEDS** (`Configuring done (34.6s)`). The build then stops compiling the
target's own sources at:

```
AK/StdShim.h:110:18: fatal error: 'memory' file not found
```

That is the real shape of the Clang path: Serenity compiles its userland against **its own libc++**, built for
`x86_64-serenity` by `BuildClang.sh` — which we skipped. So the Clang route needs libc++ (headers *and* a target
library) and then libc and the loader, i.e. the same chain the GNU toolchain would give in one go. It is not a
matter of flags.

## THE CLI LINKS (2026-11-08)

`cadcraft-cli` now produces a SerenityOS executable. Everything below was built on this host with **system clang 21 +
lld 21**, because the GNU cross-toolchain cannot be built here (host gcc-15 crashes — see ENVIRONMENT.md).

**What was built, from Serenity's own sources:**

| Artefact | Size | Notes |
|---|---|---|
| `libc.so` | 2.5 MB | `ninja -C Build/x86_64clang LibC` |
| `crt0.o` | 3 KB | target `crt0` |
| `Loader.so` | — | **not built** (see caveats) |

**The deviations that made it build** (all local, all in this repo's record):

1. `Toolchain/Local/clang` = symlinks to `/usr/lib/llvm-21`, so `serenity.sh` skips building LLVM 24.
2. Jakt fetched via `codeload.github.com` (the `archive/` host returns 503), plus `libclang-21-dev` for its static libs,
   and `CC`/`CXX` = clang so it stops hitting the crashing gcc.
3. `CMakeLists.txt`: the exact-LLVM-commit check relaxed to a warning.
4. `ENABLE_RASPBERRY_PI_DTB_DOWNLOAD=OFF`; CLDR pre-fetched and SHA-256 verified into `Build/caches/CLDR/`.
5. C/C++ flags: `-D__serenity__=1` (clang 21 does not know the serenity triple at all, so Serenity's own code paths
   were not being selected), `-isystem <patched libc++>`, `-Wno-error=sign-compare`, `-fuse-ld=lld`.
6. The patched libc++ copy (`~/cadcraft-port/libcxx-headers/v1`) adds `defined(__serenity__)` to `__config`'s
   thread-API cascade, which otherwise hard-errors for an unknown OS.

**The link** (`ports/serenity/link/x86_64-serenity-gcc`): clang does not know `x86_64-serenity`, so asking for it makes
clang fall back to the host `g++`. The wrapper therefore drives a **known ELF triple** with `-nostdlib`, and supplies
what the target needs explicitly: Serenity's `crt0.o`, `-Wl,--dynamic-linker=/usr/lib/Loader.so`, and
`-lm -lpthread -ldl -lc` (the latter three are Serenity's `INPUT(libc.so)` linker scripts).

**Result:**

```
cadcraft-cli: ELF 64-bit LSB pie executable, x86-64, dynamically linked
INTERP: /usr/lib/Loader.so          (0x13 bytes)
NEEDED: libc.so
87,832 symbols, 67 MB (debug build)
```

**Caveats, stated plainly:** `Loader.so` fails to link (libc's `time.cpp` now references `LibTimeZone`, which the
loader does not link), so the binary **cannot run yet** — it needs a SerenityOS image with a loader. `_Unwind_GetIP` /
`_Unwind_Backtrace` are **stubbed** (`ports/serenity/link/unwind.c`), because libgcc_s was never built; panics abort,
so only backtrace printing is affected. The binary is a debug build with `std` statically included.

## What still stands in the way

- **Rayon fallbacks.** The earlier blanket rewrite of `#[cfg(not(target_arch = "wasm32"))]` into
  `not(any(..., serenity))` removed some bindings that the following code still uses (`io-ifc`'s `reads`/`parts`,
  already fixed the same way in `io-dwg` and `io-skp`). Mechanical, one site at a time.
- **Linking.** This is now the *only* remaining blocker for a running CLI: the final link needs `x86_64-serenity-gcc`
  and SerenityOS's `libc.so`/crt objects, which come from the cross toolchain this host could not build (`cc1` ICE).
  Everything before the link now succeeds.
- **rustc stability at high parallelism.** `-j 10` produced SIGSEGV/ICE on `encoding_rs` and `jiff`; `-j 4` and
  `-j 8` compiled them. Use the lower setting. Whether `-j 10` is a memory-pressure rustc bug or a bad DIMM was
  checked: EDAC exposes **no** counters here (`/sys/devices/system/edac/mc/mc*/ce_count` does not exist) and the
  kernel log has no MCE/EDAC error lines, so there is no evidence of memory errors — but no proof either way either.
  A memtest86+/`stressapptest` run of an hour or more is the only way to settle it, and it is not installed.

## What this means

- The PRs are usable **today** with two edits, and this document is the recipe. That is a better contribution than
  waiting: it tells the author exactly what a consumer had to change.
- Reportable finding: **libc#5681 is based on libc `1.0.0-alpha.5`, but the std PR pins `0.2.191`**, and crates.io's
  libc has no serenity at all. Anyone reproducing #165303 hits this; the fix is the pin relaxation plus the
  `execvp` cast.
- Nothing here changes the `no_std` port's status: the thirteen converted crates and the engine staticlib stand on
  their own, and they are what gets deleted once `std` lands.

## Files left behind

- `~/cadcraft-port/toolchains/serenity-std` — nightly-2026-11-07 + PR library hunks + libc path patch (663 MB)
- `~/cadcraft-port/libc-0191` — libc 0.2.191 + the serenity module and the three fixes above
- `~/cadcraft-port/libc-serenity` — the fork's `serenity-port` branch (0.2.131), untouched reference
- `~/cadcraft-port/std-probe` — the crate that exercises fs/env/thread/sync to force a full std build
