# CadCraft on SerenityOS

The Rust suite — `cadcraft-rust` — ported to [SerenityOS](https://serenityos.org). This directory holds the
port's infrastructure: the target, the missing libc bindings, the conversion tool, and the OS layer.

**Scope, measured:** the eight CadCraft apps ship as *one* frontend. `cc-ui-egui` holds every app's view
(BimCraft's `bimedit`, PartCraft's `partview`, TakeoffCraft's `autocount`, …) and `apps/` has one app binary
(`cadcraft`, plus `-cli`, `-shot`, `-web`). What exists per app today is its **engine** crate (`cc-bim`,
`cc-civil`, `cc-detail`, `cc-part`, `cc-markup`, `cc-takeoff`, `cc-m3d`), all at parity per `docs/roadmap.md`
(M6/M7/M9+). So the SerenityOS port has one GUI to bring up, not eight — and the engine crates this port converts
are shared by all of them.

Status: **the headless core builds for SerenityOS** (L0–L2: math, geometry, the document model, the 3D
kernel, booleans, i18n, and the OS layer). The UI, the file-format readers above L2, and the apps are not
ported yet; the reasons are measured below, not guessed.

## Why this is not `cargo build --target` away

Rust on SerenityOS is not in the state it is for Linux, and three facts decide the whole shape of the port.

| Fact | Evidence | Consequence |
|---|---|---|
| `rustc` ships **no SerenityOS target** | `rustc --print target-list` has no `*-serenity`; upstream re-adds `x86_64`/`aarch64` in [rust-lang/rust#164483](https://github.com/rust-lang/rust/pull/164483), still open | The port carries its own target spec: `targets/x86_64-unknown-serenity.json`, transcribed from that PR's `base/serenity.rs` + `x86_64_unknown_serenity.rs` |
| There is **no upstream `std`** for the target, but `std` can be *built for it here* | Same PR: `core` only ("`std` is not yet supported"); the 2022 std work "has bitrotted". This port compiles `libstd` itself with `-Zbuild-std` against its own target spec, so the frontend has `std::fs`, `std::rc`, `std::cell` and runs - see [RUST-STD.md](RUST-STD.md) | Both the engine and the frontend use `std` now, which is why "Rust has no std on SerenityOS" is the wrong summary |
| The **`libc` crate has no SerenityOS support** | [rust-lang/libc#5681](https://github.com/rust-lang/libc/issues/5681), open | `serenity-sys` exists: the C ABI, transcribed from SerenityOS's own headers |

SerenityOS itself is 64-bit (x86_64, aarch64, riscv64), so the port targets `x86_64`, not the old i686 target.

## What is here

```
ports/serenity/
  targets/x86_64-unknown-serenity.json   the target spec (works: builds core, alloc, compiler_builtins)
  serenity-sys/                          the missing libc bindings (unsafe, isolated, the only such crate)
  abi-check/                             C-vs-Rust struct/constant verification against SerenityOS headers
  build.sh                               the exact working cargo invocation (see below for the flags' reasons)
crates/platform/                         cc-platform: files, directories, time, env, std streams; std and
                                         SerenityOS backends behind one API
  smoke/                                 a deliberately no_std probe: writes, stats, reads, clocks, unlinks on target
  link-smoke.sh                          builds it with the cross linker and fails if the ELF is a Linux one
  verify.sh                              one command: ABI check + target builds + host tests + report
```

### `serenity-sys`

Hand-written bindings for the parts of SerenityOS libc the suite needs: `fcntl`, `stat`, `dirent`, `pthread`,
`unistd`, `time`, `signal`, `poll`, `mman`, plus the `errno` table. It is the only crate in the workspace that
uses `unsafe`, and it is deliberately **not** opted into `[lints] workspace = true`, because that lint set
contains `unsafe_code = "forbid"`. Everything above it (`cc-platform`, the engine) stays unsafe-free.

ABI differences from Linux that bite if copied from the `libc` crate, each one now pinned by a test:

- **`O_RDONLY` is `1`, not `0`.** `O_ACCMODE` is `O_RDONLY | O_WRONLY`, so testing `flags & O_ACCMODE == 0`
  for "read-only" never matches.
- **`mode_t` is `u16`**, not `u32`.
- **errno numbers are SerenityOS's own dense sequence** (`EDEADLK` is 68, not Linux's 35), defined by
  `ENUMERATE_ERRNO_CODES` order.
- **`struct stat` puts `st_rdev` before `st_size`**; `struct dirent.d_name` starts at offset 19; `struct tm` has
  no `tm_gmtoff`/`tm_zone`.

`abi-check/compare.sh` compiles `abi-check/layout.c` against **SerenityOS's real headers** and diffs its
sizeof/offsetof/constant output against the Rust structs: **64 measurements match**.

The ABI matters visibly, not just in theory. `smoke/` builds with `cargo`'s default linker before the cross
toolchain existed, and the result was a *Linux* binary (its ELF interpreter was `/lib64/ld-linux-x86-64.so.2`)
whose calls reached glibc with SerenityOS's numbers. It ran, and its own output showed the mismatch:

```
fstat rc=0 size=21 is_file=no      <- struct stat read at the wrong offsets
read 0 bytes:                      <- O_RDONLY=1 is O_WRONLY on Linux
EDEADLK=68 O_RDONLY=1              <- correct for SerenityOS
```

That is why the target spec now names the linker (`"linker": "x86_64-serenity-gcc"`): a missing toolchain must
fail the link, not silently produce a binary for the wrong ABI.

### `cc-platform`

One small API — `File`, `metadata`, `read_dir`, `read`/`write`, `rename`, `remove_file`, `create_dir_all`,
`monotonic_ms`, `sleep_ms`, `args`, `var`, `print`/`eprint` — with two backends:

- **host**: `std`, so the normal `cargo test` exercises the whole API (it does: the round-trip and seek tests
  run on the host);
- **SerenityOS**: SerenityOS libc through `serenity-sys`.

The dual backend is the point: a port whose only implementation is the exotic one cannot be tested.

## What is ported

These crates are converted and **compile for `x86_64-unknown-serenity`**:

| Crate | Layer | What it is |
|---|---|---|
| `cc-geom` | L0 | points, vectors, transforms, tolerances, BVH |
| `cc-lang` | L0 | the app language (en, es-MX) and the 0.5 catalogs |
| `cc-platform` | L0 | the OS layer (this port's addition) |
| `cc-drawing` | L0 | linetypes, hatch, layer and style values |
| `cc-cad` | L1 | the editable drafting document (`doc.js` in Rust) |
| `cc-m3d` | L1 | the 3D model kernel (`model3d.js`) |
| `cc-manifold` | L1 | the boolean kernel |
| `cc-part` | L4 | PartCraft's engine: families, templates, rebuilds, kernel commands |
| `cc-takeoff` | L4 | TakeoffCraft's engine: sheets, quantities, measured marks, bids |
| `cc-gcons` | L2 | the constraint solver (`gcons.js`) |
| `cc-io-dwg` | L3 | the DWG reader and writer |
| `cc-io-m3d` | L3 | the m3d/OBJ/DAE/STL/3MF readers and writers |
| `cc-cad-geom` | L2 | drafting geometry: walk, dims, snapping, display |
| `cc-tools` | L2 | the tool state machines' shared geometry |

The host build and its test suite are unchanged and green: `cargo test -p cc-geom -p cc-drawing -p cc-cad
-p cc-cad-geom -p cc-lang -p cc-m3d -p cc-manifold -p cc-platform` passes.

**The port used to be `no_std`, and is not any more (SER243).** It began before SerenityOS had `std`: the engine
crates were converted mechanically to `core` + `alloc` (`no-stdify.py`), each carried a `__prelude` module that
re-created the `std` prelude, and the `f64` methods `std` provides came from `cc_geom::FloatExt` over `libm`. Once
`std` could be built for the target the scaffolding had no consumer, and half of it had already rotted: five of the
fourteen crates called `std`'s inherent `f64` methods anyway, so the `core`+`alloc` path failed on them. All of it
is gone - no `no_std` attributes, no `__prelude`, no `FloatExt`, no `no-stdify.py` - and every crate builds the way
it builds on the host. The collections went back as well: `hashbrown` was the `no_std` stand-in for `std::collections`
and had no reason to stay once `std` was on the target, so `HashMap`/`HashSet` are std's again (SER246) - which is
what upstream uses, so the diff against it shrinks. `once_cell` and `spin` went with the scaffolding
(`std::sync::OnceLock` and `std::sync` replace them), and the `alloc::`/`core::` spellings are `std::` now.

## What the no-std port was missing, and what is still missing

Measured while the engine crates were `core`-only (before SER243), so read it as the record of what a *no-std* build
needed, not as a list of today's gaps. With `std` built for the target, `fs`, `io`, `path`, `env`, `process` and the
`regex` row are met by `std`; three rows are still real: `std::thread` is avoided on the target (`cc-io-dwg` frees
its records inline there rather than spawning, `read.rs`), the network row stands (`socket2` needs libc constants the
fork does not carry, so the CLI's LAN live server is gated for the target and says so), and `catch_unwind` cannot
work because the target binary is `panic = "abort"`.

| Gap | Crates | What it needs |
|---|---|---|
| `std::fs` / `std::env` / `std::process` / `std::path` | all `io-*`, `engine`, `bim`, `detail`, `part`, `recovery`, the apps | rewiring onto `cc-platform` (mechanical, per call site) |
| `std::io` (`Read`/`Write` traits) | `io-cad`, `io-civil`, `io-ifc`, `io-markup`, `mcp`, `recovery` | an `io` trait pair in `cc-platform`, or `alloc`-shaped readers |
| `regex` / `fancy-regex` | `bim`, `civil`, `mcp`, `io-civil`, `m3d-tools` | a no_std regex engine, or replacing the patterns with hand-written matchers |
| `std::thread` | `io-dwg`, `io-ifc`, `io-skp`, `cv-lang`, `mcp`, apps | a thread layer over SerenityOS `pthread_*` (already bound in `serenity-sys`) |
| `std::net` | `live`, `mcp`, `cadcraft-cli` | sockets (SerenityOS has BSD sockets; bindings not written yet) |
| `std::panic::catch_unwind` | `ui-egui`, `cadcraft` | `panic = "abort"` on this target; the crash guard needs a different strategy there |

### The GUI, honestly

**Update (2026-11-07):** the webview route is *possible* — SerenityOS ships `LibWebView`
(`WebView::OutOfProcessWebView`, used by its own Browser and Help), so a chromeless shell is tens of lines of C++.
An earlier version of this section said SerenityOS has "no embeddable webview API"; that was wrong, and
[WEBVIEW-ROUTE.md](WEBVIEW-ROUTE.md) records the correction and compares the two routes; the engine is a Ladybird
fork carried in-tree, so the risk is the app's platform assumptions (fonts, storage origin, dialogs), not rendering. What is not portable is
Tauri as written, which drives WebView2/WebKitGTK/WKWebView. The Rust-native route below remains the one this
branch serves.

`cc-ui-egui` is the whole egui frontend, and egui's native backend is `eframe` → `winit` + `wgpu`. SerenityOS has
neither X11 nor Wayland nor Vulkan, so `winit` and `wgpu` do not run there. The realistic route, in order:

1. **`egui` core + a software raster.** egui is backend-agnostic: it produces tessellated triangles. The repo
   already depends on `lyon_tessellation`, and SerenityOS has `LibGfx` for blitting. Rasterising egui's triangles
   in Rust and presenting them in a `LibGUI` window removes the GPU question entirely.
2. **A `LibGUI` window and event loop** in a small C++ shim (SerenityOS's own GUI API), called over a C ABI from a
   `libgui-sys` crate.
3. Text through SerenityOS's font stack (`LibGfx`/`LibCore` text layout) or a Rust stack (`skrifa` + `harfrust`,
   which are already dependencies).

That is a UI port in its own right, not a build flag, and it starts only once `std` or a `cc-platform`-shaped
`io` exists underneath it (`cc-ui-egui` needs `std::io`, `fs`, `path`, `sync`, `thread`).

### `desktop-shell` (Tauri 2) is not portable as written

The other Rust repo, `desktop-shell`, is a Tauri 2 window around the apps' browser build: it serves `app/` over
a custom protocol and drives a system webview (WebView2 / WebKitGTK / WKWebView). SerenityOS has `LibWeb` and
`Ladybird`, but **no webview embedding API** that a Rust process can drive. Porting the shell would mean adding
that API to SerenityOS first. The apps' own GUI path above is the one that does not depend on it.

On the visual question — whether CadCraft's look clashes with Serenity's 90s motif — [DESIGN-NOTES.md](DESIGN-NOTES.md)
has the measured answer: Serenity's default window face is `#d4d0c8` (the Win95 3D face) and it ships `Redmond`,
`Redmond 2000` and `Silver` themes, so the app's bevelled chrome is idiom rather than contrast. The real risk is font
metrics (a dense 11 px UI inheriting the browser's default face), not the palette.

## What builds for the target today

`cargo build --workspace --exclude cc-ui-egui --exclude cadcraft --exclude cadcraft-web --exclude cadcraft-shot` (with
the std toolchain from `STD-ATTEMPT.md`) finishes with no errors: every engine crate, `cc-live`'s crypto half,
`cc-render`'s CPU half and the CLI. The four excluded crates are the GPU/windowing stack (`wgpu`, `winit`, `x11rb`),
which has no SerenityOS backend; a native UI replaces it rather than porting it.

Two deliberate scopes, both honest gaps rather than silent:

- `cc-render`'s wgpu renderers sit behind the `gpu` feature, which only the host UI enables. The CPU half
  (`build_geometry`, `View2D`) — what the CLI uses — builds everywhere.
- `cc-live`'s network half (mDNS, WebSocket, LAN server) is host-only for now: `socket2` needs `SOCK_RAW`, `msghdr`,
  `ip_mreqn` and ~16 more declarations the serenity libc module does not have. Its crypto half (keys, envelopes,
  assertions) builds on the target.

## The headless engine as a target artifact

`engine-smoke/` builds the converted engine as a **SerenityOS static library** — a C entry point over
`cc-io-dwg`'s `read_dwg`:

```sh
cd ports/serenity/engine-smoke
cargo +serenity-std-cadcraft build --target ../targets/x86_64-unknown-serenity.json -Zjson-target-spec \
    -Z build-std=std,panic_abort -Z build-std-features=compiler-builtins-mem
# → target/x86_64-unknown-serenity/debug/libcadcraft_engine.a
```

Measured: 46 MB, 378 ELF 64-bit x86-64 relocatable objects, exporting `cadcraft_dwg_object_count` and
`cadcraft_dwg_version`. That archive can be linked by a SerenityOS C++ program today; **only the final executable
link needs the cross toolchain** (which this host could not build — `cc1` ICE). So "the engine is ported" is a
checkable claim; "CadCraft runs" still needs that link and a UI.

Linking a staticlib into a C program still needs the C side's memory, so the crate declares `malloc`/`free` as
`extern "C"` and builds its `#[global_allocator]` on top of them (a `std` staticlib brings its own `panic_unwind`,
so there is no `#[panic_handler]` to write).

## The GUI ladder

"Unlock the GUI gradually" has a concrete shape from here. Each rung is usable on its own:

| Rung | What works | What it needs |
|---|---|---|
| 0. engine | DWG parsing/writing, documents, geometry, takeoff, booleans — as a staticlib | done (above) |
| 1. CLI | `open/export/info` headless, like `cadcraft-cli` | the executable link (cross toolchain); `fs` on `cc-platform` for the CLI's file args |
| 2. 2D viewer | one LibGUI window, `LibGfx` bitmap, pan/zoom, a DWG on screen | a rasteriser for `cc-cad-geom`'s display pieces (lines/arcs/text) into `Gfx::Bitmap`; `LibGUI` window + event loop; `libgui-sys` FFI |
| 3. viewer + input | draw/edit with the command line, snapping, selection | key/mouse events from `LibGUI` into the engine's command layer; `cc-engine` converted |
| 4. full UI | panels, ribbons, dialogs — the egui frontend | see "egui against Serenity" below |

Rungs 2 and 3 are the ones that turn "the engine runs" into "a CAD app runs", and neither depends on the egui
frontend being portable.

## egui against Serenity

Checked against the crates on disk (0.37): **egui has no `no_std` support** — `egui`, `epaint`, `emath` and `ecolor`
declare no `no_std`, and none of them ship a feature for it. So "egui on `no_std`" is not a configuration that exists
today; an earlier line here implied it did. What the port would actually face, measured by counting the `std::` uses
in their sources:

| Crate | std surface |
|---|---|
| `egui` | ~11 × `std::collections`, 5 × `std::path`, 3 × `std::task`, 3 × `std::any`, 2 × `std::sync` |
| `epaint` | ~7 × `std::thread` (font loading), 3 × `std::collections`, 1 × `std::sync`, 1 × `std::path` |
| `emath` | 4 × `std::f` (→ `core::f`) |
| `ecolor` | none |

That is roughly **40 call sites across four crates**, and most are mechanical (`core::task`, `core::any`,
`core::f`, `alloc::sync::Arc`, `hashbrown`/`BTreeMap`). So the three real options are:

1. **Port `std`** — already **in flight upstream**, not a solo job. The SerenityOS maintainer (ADKaster) has the whole
   stack open as pull requests (checked 2026-11-07):

   | PR | What | State |
   |---|---|---|
   | [rust-lang/rust#164483](https://github.com/rust-lang/rust/pull/164483) | the `{x86_64,aarch64}-unknown-serenity` targets | open, updated 2026-10-23 |
   | [rust-lang/libc#5681](https://github.com/rust-lang/libc/pull/5681) | `serenity: Add initial support for SerenityOS` | open **draft**, updated 2026-10-30 |
   | [rust-lang/rust#165303](https://github.com/rust-lang/rust/pull/165303) | `std: Add support for serenity targets` | open **draft**, updated 2026-11-07 (blocked on #164483, depends on libc#5681) |

   When those land, egui, crates.io and the whole suite build **unchanged** — which makes options 2 and 3 below
   unnecessary rather than merely expensive. This port's job in the meantime is to keep the suite compiling without
   them, and to hand upstream the one thing it cannot get from a unit test: a 533 000-line, real-world consumer.
   Two of the pieces here are explicitly stand-ins that the PRs replace: `serenity-sys` for libc#5681, and the target
   JSON for #164483. Both are written to be deleted.
2. **Vendor a `no_std` patch of egui/epaint** — ~40 sites, plus a software raster that turns egui's tessellated
   triangles into a `LibGfx::Bitmap`. Narrower than porting `std`, but it is a fork of a fast-moving UI library that
   has to be re-applied.
3. **Write the UI against `LibGUI`** — native widgets, menus, file dialogs and the SerenityOS look, but `cc-ui-egui`
   is ~127 000 lines of egui code; that is a rewrite of the product's UI, not a port of it.

The ordering that keeps momentum: rungs 2–3 in `LibGUI` give a native viewer without deciding this at all, and they
are the parts a CAD app is judged on. Option 2 is the cheapest route to the *existing* UI; option 1 is the one that
eventually makes options 2 and the shims in this directory unnecessary.

## When a multiprocessor kernel arrives

The port runs one thread. After SER245 the only code that knows it is the *parallelism* — where the host hands work to
Rayon or `std::thread`, the target does it inline. Per-thread state is a plain `thread_local!` on both sides, exactly
as on the host: the `cfg(target_os = "serenity")` atomics that stood in for it, and the two caches they kept off, are
gone.

| Site | Today | With threads |
|---|---|---|
| `cc-cad-geom`'s display walks, `cc-io-dwg`'s record decode and block walk, `cc-io-skp`'s joins, `cc-io-cad`'s page deflate, `cc-engine`'s publish | one thread (the Rayon branches are `cfg`-gated off for the target) | the host's path, unchanged |
| `cc-io-dwg`'s record free | inline on the target | back to `std::thread::spawn` once the OS thread layer is exercised (`cc-io-ifc` still spawns under `not(wasm32)`, but is not built for the target) |
| `cc-part` `kernel_edge.rs` `OFFSET_CACHE`, `script6.rs` `REGENS` | per-thread memo (`thread_local!`; values hold `Rc`, which is not `Send`) | correct as is, but `clear_offset_cache`/`reset` clear only the calling thread's copy |
| `recovery`'s `dir` module | desktop-only: it is the desktop app's autosave store and has no caller in the Serenity app, so it is not built for the target | unchanged — it is plain `std::fs`, which the target has |
| every crate's Rayon dependency | compiled in when a crate is built for the target with only `wasm32` gating it (`engine`, `io-cad`, `io-civil`, `io-ifc`, `detail`, `ui-egui`); still gated off for `serenity` in `cad-geom`, `io-dwg`, `io-skp` | the shipped app's path needs none of it; a parallel step there would start Rayon's pool on SerenityOS's pthreads, which is not exercised |

## The `std` decision, revisited

There are three ways across the gap, and this port uses the first for everything:

- **Build `std` for the target ourselves** - what the whole tree does now (`-Zbuild-std` + the target spec + the
  `libc` fork). It works today: the engine and the app use `std::fs`, `std::rc`, `std::cell`, `f64`'s inherent
  methods and run on the machine. It costs a nightly pin and a spec to maintain, and it is why
  `[patch.crates-io] libc` exists.
- **Keep the engine `no_std`** - what the lower layers did until SER243, and not any more: with `std` in the graph
  the prelude-shim scaffolding had no consumer, so it was removed rather than maintained. `cc-platform` still
  contains the one file that knows which OS it is on.
- **Port `std` upstream** - the 2022 work being re-landed as
  [rust-lang/rust#164483](https://github.com/rust-lang/rust/pull/164483) +
  [rust-lang/libc#5681](https://github.com/rust-lang/libc/pull/5681) + the std patches that follow. Not needed to
  ship, and not something this port should do itself.

The history, the current states and the trap in them ("sync the fork with that PR" is not a bump, because the PR
moved to libc's new layout) are in [RUST-STD.md](RUST-STD.md).

## Building

Everything here is built **on the host, cross-compiled for the target** — `build.sh` drives `cargo` with the target
spec, and even the SerenityOS C++ toolchain and disk image are produced by host-side cross builds. That is the
project's own recommendation (SerenityOS is not a multiprocessing platform), and it is why nothing in this directory
assumes it can build *on* SerenityOS.

### The cross toolchain (for linking and running on target)

Compiling to the target needs only `rustc`. *Linking* needs SerenityOS's own toolchain (GCC patched for
`x86_64-serenity`) and a `libc.so` built from SerenityOS sources, because Rust links against the target's libc:

```sh
Toolchain/BuildGNU.sh          # binutils + gcc + libstdc++ for x86_64-serenity
Meta/serenity.sh build x86_64 LibC
```

On this machine that build did not finish: the host GCC segfaulted compiling GCC's own generated
`gimple-match-*.cc` (`internal compiler error: Segmentation fault`), and the installed nightly rustc segfaulted
compiling `core` earlier in the same session. Two independent compilers crashing on valid input points at the
build host, not at this port; the retry with lower parallelism and without `-mtune=native` got further
(192 MB of objects built) before failing the same way. Everything up to *link* is verified here; the link and
the QEMU boot are the two steps that a healthy builder still owes.

Also note the GMP/MPFR/MPC problem this exposed: `Toolchain/BuildGNU.sh` probes `/usr/local/include` and
`/usr/local/lib` for them, which does not exist on a host without root. `build-toolchain.sh` in this session's
working notes unpacked the distro packages into a private prefix and exported `CPATH`/`LIBRARY_PATH`, which the
probe honours; that is a one-line fix upstream (honour the `CPATH`-style variables, or accept a prefix).

### Building the crates

Requires a nightly with `rust-src` (`rustup component add rust-src`), and `-Zjson-target-spec`:

```sh
# A converted crate, for the target:
ports/serenity/build.sh check -p cc-cad-geom

# The libc bindings and their ABI proof (needs a SerenityOS checkout for its headers):
SERENITY_SRC=/path/to/serenity ports/serenity/abi-check/compare.sh

```

A note on the host check: an earlier version of this file blamed repeated `rustc` SIGSEGV/SIGILL crashes on the
build machine. They were a **corrupted `1.99.0` toolchain** — `rustc +1.99.0 -vV` itself segfaulted. After
`rustup toolchain uninstall 1.99.0 && rustup toolchain install 1.99.0`, the host suite is green: **190 tests** across
the eleven converted crates. (The SerenityOS cross-GCC ICE is a separate problem and is not explained by this.)

`build.sh` turns off debuginfo for the standard library build: the installed nightly (`rustc 1.101.0-nightly
c980177d8`, dated 2026-11-06, from the `nightly-2026-11-07` channel — the port's own copy, made by
`provision/toolchain/make-toolchain.sh`) segfaults compiling `core` for this target with debuginfo on. That is a
toolchain bug, not a port bug; the flag is documented in the script and should be removed when a newer nightly
is pinned.

A one-page version of this, written to hand to the maintainer, is [STATUS.md](STATUS.md).

## The OS itself builds from source, and boots (SER39)

A port that cannot be built from source is not a contribution, so the whole chain is now in the repository:
`patch-serenity.sh` (four edits that teach a stock checkout to link with clang 21 instead of the host's g++),
`build-os.sh` (kernel → 350 userland binaries → ext2 image), `make-image.sh` and `boot.sh`. Measured end to end:
**kernel 473 objects in 35 s, userland ~4 500 edges, image 1.4 GB, and QEMU shows a SerenityOS desktop** —
taskbar, icons, WindowServer framebuffer, all from the locally built image.

![CadCraft's window on SerenityOS](os-cadcraft.png)

Full write-up, the four patches and the remaining issues: [OS-BUILD.md](OS-BUILD.md). In one line: the kernel,
the userland, the image and the desktop all come from this checkout, **and `cadcraft-serenity` runs in it** — the screenshot above is that window, started as `anon`, drawn by
`Ui::paint` and presented through LibGUI.

## Rung 2: the window (SER37)

The GUI route is no longer a plan. A real SerenityOS executable now links: **one LibGUI window, showing a
drawing rasterised on the CPU**, with pan, wheel zoom, resize and `F` to fit.

![rung 2 demo](rung2-demo.png)

*The frame above is not a mockup: it is `cadcraft-serenity --shot` on the host, drawing the same `Ui::paint`
the window calls, from geometry `cc_render::build_geometry` produced.*

| Piece | What it is | Evidence |
|---|---|---|
| `crates/serenity-gui` | L6: `view` (world ↔ window), `raster` (geometry → `0xAARRGGBB`), `ffi` (the C ABI) | **14 host tests**: transforms, zoom-at-cursor, pan direction, ink vs true colour, short-buffer safety |
| `ports/serenity/gui-shim/ccgui.cpp` | the C++ edge: `GUI::Application` + `GUI::Window` + one `Canvas` widget, one `Gfx::Bitmap`, pointer/key/resize forwarded as ints | compiles for the target from the sysroot's LibGUI headers |
| `ports/serenity/gui-shim/cxxrt.cpp` | the two runtime pieces the target has no library for (`__extendhfsf2`, `__cxa_thread_atexit_impl`) | see [CXX-RUNTIME.md](CXX-RUNTIME.md) |
| `apps/cadcraft-serenity` | the binary: `--shot` on a host, a window on SerenityOS | 13.3 MB ELF, `INTERP /usr/lib/Loader.so`, `NEEDED libgui.so`, links with **0 unresolved symbols** in its closure |
| `ports/serenity/gui-check.sh` | the load-time contract, checked: walks the transitive `DT_NEEDED` closure and diffs undefined against defined | **1068 undefined / 1056 resolved / 9 loader hooks / 0 missing** |
| `ports/serenity/build-gui.sh` | the build invocation, one command | |
| `ports/serenity/build-cxxrt.sh` + `libcxxrt.so` | the target's one C++ runtime: libc++abi + the two pieces nobody provides, as a **shared** library (RTTI identity needs exactly one copy) | every GUI library names `libcxxrt.so`; `gui-check.sh` reports **0 missing** |
| `ports/serenity/enable-cxxrt-link.sh` | points a SerenityOS build tree's shared link at `-nostdlib … -lcxxrt`, so clang's g++ fallback stops injecting the host's libstdc++ | `libgui.so`'s `NEEDED` is `libc.so libcxxrt.so …` — no `libstdc++`, no `libgcc_s` |

Why the drawing is Rust's job and the window is C++'s: the raster takes exactly the input the GPU frontend takes
(`SpaceGeometry` — segments as `f32` pairs plus the packed colour byte, fills as triangles), so both frontends
make the same decisions about *what* is drawn and only differ in *how*. That is also why the host can check the
pixels without a SerenityOS machine: `--shot` renders the frame the window would show.

### Rung 3: texts, and real drawings

Rung 3 adds the two things a viewer needs to be worth opening: **annotations** and **files**.

![the sample plan open on SerenityOS](os-plan.png)

*Texts.* They are not in the geometry (`SpaceGeometry` carries segments and fill triangles only), so the raster
walks `Space::batches` once more and draws `Batch::texts` itself. The font is `crates/serenity-gui/src/font.rs`: a
hand-written 5×7 bitmap face — uppercase, digits and the punctuation drawing labels use. It is original work on
purpose, so no font file and no licence question. Rotation (`Text::rot`, radians) and `mirror` are applied about the
text's own frame, so a label down a narrow room reads the way the drawing says it should; what is still missing is
shaping, CJK, and sharing Serenity's own `Gfx::Font` with LibGUI.

*Files.* `apps/cadcraft-serenity/src/load.rs` opens a `.dwg`, `.dxf` or synthetic `.json` through the engine the
repository already ships: `cc_io_dwg` → `doc.load` input → `cc_cad::Doc` → `cc_gcons::finish_load` →
`cc_cad_geom::display::DisplayCache` → the batches the raster draws. No new engine code: the module decides which
spaces to show and what to call them, nothing else.

```sh
cadcraft-serenity plan.dxf          # the model space
cadcraft-serenity plan.dxf --space 1  # a layout
cadcraft-serenity plan.dxf --shot out.ppm   # the same frame, on the host
```

Launched with no drawing and no `--demo` the app starts a **new, empty drawing**, which is how a person sees it from the
Start menu: the menu bar, the tool rows, the docks, the command line and the status row, with the *Start drawing* panel
over an empty grid. `--demo` is the bare viewer instead — the built-in scene, no document, no chrome — and it stays the
path the rung-2/3 screenshots use. The difference is not cosmetic: the viewer has no document to command, so every
band, dock and dialog lives on the document path.

![the app as it starts on SerenityOS: the chrome round an empty drawing, and the Start drawing panel](os-start.png)


`apps/cadcraft-serenity/sample/plan.dxf` is a small metric floor plan generated by `make_plan.py` beside it (walls,
a door swing, furniture, labels) — the drawing in the screenshot above, and the fixture `load.rs` tests against.

**DWG works too**, through the same path (`cc_io_dwg` imports the file itself): the screenshot below is
`assets/samples/kitchen-equipment.dwg` — 174 KB, colours, numbered labels, an image reference and Chinese text —
opened **on SerenityOS**, not on the host.

![a real DWG open on SerenityOS](os-dwg.png)

Two honest limits visible in that frame: the Chinese labels render as boxes (the 5×7 face has no CJK, and a real
font stack is the next rung), and the referenced PNG is not drawn: a DWG names its pictures, and this window draws the
ones whose files it has been given (`IMAGEATTACH` / `IMAGE`, SER146) - it does not search beside the drawing for them,
which is also what the browser build does. `e2e.py` opens this
file too (`--drawing /home/anon/kitchen-equipment.dwg`) and reports 18 596 canvas pixels.

### How fast it is (measured, `ports/serenity/bench.sh`)

Frame time is what a viewer lives on, so the raster is measured apart from loading *and* apart from writing the
PPM (`--timing` prints all three; the first version of this table folded the 3.4 MB file write into "paint", which
is why it read 7.6 ms where the truth is 1.8 ms).

Host, release build, 1200×800:

| Drawing | load + import | paint | encode + write |
|---|---|---|---|
| `sample/plan.dxf` (535 segments) | 0.65 ms | **1.84 ms** | 6.0 ms |
| `kitchen-equipment.dwg` (28 781 segments) | 71 ms | **2.47 ms** | 5.0 ms |
| synthetic 100 000 full-screen lines (`bench.sh`) | 0.65 s | **541 ms** | 4.1 ms |

The target, same files, KVM with 2 vCPUs, `--timing` read off the guest's terminal — **measured again after the window
grew its chrome and its text path**, so these numbers are the whole window (menu, ribbon, tool strip, docks, grid,
drawing) at 1200×800 rather than the bare raster the earlier ones measured:

| Drawing | load + import | paint | encode + write |
|---|---|---|---|
| `plan.dxf` (535 segments) | 44.9 ms | **36.3 ms** | 18.4 ms |
| `kitchen-equipment.dwg` (28 781 segments) | 489.2 ms | **40.6 ms** | 18.3 ms |

`--timing` splits encode from write (SER112): the encode of the PPM is ~15 ms and the write ~4 ms, so the 18-20 ms
figure was the byte loop, not the filesystem - and this image is a debug build, which is most of that 15 ms.

A second run of the same file on the same boot is much faster - `plan.dxf` measured 8.6 ms load / 22.3 ms paint /
20.2 ms write there, so the first run after a boot (above) carries the one-off costs: first-touch page faults, the
libc/libgfx mapping, the font database. Quote the pair, not one number.

The paint figure roughly doubled between the two measurements; the drawing itself did not get slower (the host numbers
above are unchanged), the frame now carries the mockup's bands, the grid and the text runs. `--shot` on the target did
not work at all until SER106: it died with SIGILL inside `Gfx::FontDatabase::default_font()`, because a process with no
GUI has no default font query (`ak_verification_failed`). The shim now answers "no font" with a null and the caller
falls back to the bitmap metrics.

So a real 28 k-segment drawing paints in **2.5 ms on the host and 28 ms on the target** — the target is about 10×
slower per frame, which is more than the virtualisation overhead should cost; the suspicion is SerenityOS's
allocation and page-fault cost for the 3.8 MB frame buffer, but that is a hypothesis, not a measurement.

The pathological case — 100 000 lines, each crossing the whole canvas, all visible at once — is 541 ms on the
host, ≈ 4.7 ns per pixel written. The first version took 689 ms; two changes in `raster.rs` closed the gap: an
opaque fast path in `put`, and a rewritten Wu loop that clips to the window first (Liang-Barsky, which also bounds
a near-vertical segment whose far end is metres away at this zoom), checks bounds once per column instead of twice
per pixel, and replaces the three per-pixel divisions with the exact `div255` approximation. Output is unchanged to
within one AA step (mean difference 0.26/255 against the previous render).

### Checking it, not just looking at it

`ports/serenity/e2e.py` boots the image, waits for `WindowServer`, types the command into the session's terminal
over QMP, screenshots the result and checks how many pixels are the raster's canvas colour (`0x1E1E1E` — the
desktop is `0x505050` and the terminal `0x000000`, so that colour can only come from CadCraft). The last run
reported **19 009 canvas pixels** on a 1024×768 screen and exited 0; an empty desktop fails it.

```sh
ports/serenity/e2e.py --disk /path/disk.ext2 --kernel serenity/Build/x86_64clang/Kernel/Kernel --shot out.png
# a modal in the screenshot: --app-args is typed after the drawing because --shot cannot click a menu
ports/serenity/e2e.py --disk /path/disk.ext2 --kernel …/Kernel --app-args "--dialog help" --shot os-help.png
# a long argument list loses characters across the guest terminal's line wrap, so a screenshot can hand over a script
ports/serenity/e2e.py --disk /path/disk.ext2 --kernel …/Kernel --command "sh /home/anon/blk.sh" --shot os-block.png
```

What rung 3 does not do, honestly: images and paper-space sheets, tools/hit-testing, the command palette, and
anything that talks to the engine's `Session`. The window is a viewer, not yet an editor.

### Rung 5: the engine behind the window

Rung 4 gave the window a command table of its own. Rung 5 replaces the guessing with the real thing: the app builds
`cc_engine::Engine` — the same interpreter the CLI and the browser build run — over the loaded document, and the
window is its frontend through `cc_engine::Host` (`apps/cadcraft-serenity/src/host.rs`). Typing is a command line:
printable characters accumulate, Enter sends the line to the engine, Escape clears it, and the view keys still work
while the line is empty so the two command sets do not fight. The engine's **prompt** becomes the status strip:

```
SELECT OBJECTS:   |   MODEL   100%
```

![rung 5: the engine's prompt in the status strip](os-rung5.png)

That is `LIST` typed into the window **on SerenityOS** — the engine asking for a selection — with the string coming
from CadCraft's own catalog (`assets/lang/cadcraft/en.json`), not from the key. Two things are wired through the host already: the view
(`view_rect`, `view_center`, `view_extents`, and `ZOOM`'s extents/window/factor requests come back as requests the
app applies), and picking (`pick_at` / `pick_window` answer with `cc_cad_geom::pick`, so a click can select). The
same command line runs headless: `cadcraft-serenity plan.dxf --cmd "LIST" --shot out.ppm`.

Not there yet, honestly: the engine's rubber band (`Host::preview`) is dropped, so a command being dragged shows no
preview; selection highlights are not drawn; and the drawing is rebuilt from the document after every command
(a 28 k-segment DWG takes 2.5 ms to flatten, so this is fine, but it is not incremental).

### What still does not hold together on this host

`cargo test --workspace` builds the whole tree, including the UI stack the SerenityOS port does not use
(egui, wgpu, winit). That build fails here, and not because of the port:

```
error: rustc interrupted by SIGSEGV        -- wgpu-hal, wgpu-core, wgpu, winit (a different crate each run)
error: failed to prepare thin LTO module: Invalid record: metadata strings truncated chars   -- egui
```

The second one is a truncated artifact from a crashed run, so the two feed each other. Two `libc` gaps that did
belong to `[patch.crates-io]` are fixed in the fork and verified: `Default` for `timespec`/`timeval` (31e65bc) and
Linux's `MADV_POPULATE_READ/WRITE` (b0a4332, without which `memmap2` does not compile). What is left is the
compiler dying on the largest crates; the port's own gate is per-crate and green, and a clean rebuild of the UI
stack is the next thing to try on a quieter machine.

**Closed, and it was my measurement:** SER121's screenshot showed `19 of 43` for the Quick select default, and the
same file read `18` on the host, which looked like one object's layer decoding differently on the target. `--dump`
(SER127) settled it: the window writes every object's type and layer, plus its own Quick select default, to a file, and
the target's file and the host's are **identical line for line** — 43 objects, 18 on `FURN`, `count="18 of 43"` — and
re-running the SER121 screenshot with the current binary shows `18 of 43` too. So the `19` is withdrawn: it did not
reproduce, and with a per-object dump there is nothing left for it to be. The instrument stayed, because the next
"the target reads this differently" claim should start with it.

### The toolchain, described honestly

There is no upstream `std` target for SerenityOS — not in stable, not in nightly — and the port does not wait for
one: it uses a target spec of its own plus `-Zbuild-std`, which is why the app can use `std::fs` and `std::rc`
here at all. What is upstream and what is ours, with the PRs and the trap in them, is written down in
[RUST-STD.md](RUST-STD.md): the target PR is in review (tier 3), the `libc` PR is a draft **in libc's new
`src/new/` layout** — so "sync our fork with that PR" is not a mechanical bump, and our fork stays on the 0.2 line
while `std` depends on it.

### Rung 6: the window edits

![a line drawn on SerenityOS with two clicks](os-editor.png)

`LINE` started from the command line, two clicks for the two points, Escape to finish — and the line is in the
document (the diagonal from the door to the table above), with `COMMAND: LINE` in the strip. That works because
three pieces landed together:

* `Host::preview` is kept instead of dropped: the engine hands its rubber band over as entities and the app
  flattens them with the same `walk_batches` the document uses. Moving the pointer after the first point draws it:

  ![the rubber band following the pointer](os-preview.png)
* `Ui` has an overlay space drawn after the document in the accent colour — one drawing model, two passes — and it
  carries the rubber band *and* the selection.
* a press/release within 3 px is a click (`Engine::click` with the world point), a longer one pans, and pointer
  moves during a command ask the engine for `preview(cursor)`.

Two things this cost, both worth recording:

* **an empty Enter must do nothing.** It used to clear the prompt; a window opened from the terminal receives that
  terminal's trailing Enter, so `--cmd LINE` showed "TYPE A COMMAND" instead of the engine's question.
* **driving the guest needs the right keycodes.** HMP `sendkey` takes a *qcode*, so `sendkey L` (uppercase) silently
  drops the key — my `--cmd LINE` arrived as `--cmd` and the app complained about a second drawing. The helper in
  [`qmp_type.py`](qmp_type.py) sends `shift-l` for `L`, and uses the guest's **vmmouse** for exact clicks
  (`input-send-event` with absolute axes) instead of relative `mouse_move`.

### Layers, saving, and sheets — on the target

![the layers panel with one layer off](os-layers.png)

`--panel` (or Ctrl+L) shows the document's layer table at the top right; clicking `WALLS` turns it off — the walls leave
the drawing, the row dims with an `off` marker, and the strip counts `LY: 0 of 4, 1 off`. Clicking the *current* layer
is refused, and the strip says so (`CANNOT HIDE THE CURRENT LAYER`).

The toggle is a UI command rather than an engine command, and that is not a shortcut: the engine has **no `LAYER` or
`-LAYER` and no way to toggle a layer from a typed line at all** — every `LAY*` command is pick-first, and `Engine` has
no layer accessor. The repo's own answer is `Doc::set_layer` behind a UI command (the egui frontend's `layer.flag`), so
the panel does the same, which makes the change an undo step and bumps the version the display cache keys on.

But the engine's own path has to work too, and it did not:

![the engine's LAYOFF turning a layer off](os-layoff.png)

`LAYOFF`, a click on an object, Enter — `LAYER WALLS IS TURNED OFF.` and the strip counts `LY: 0 of 8, 3 off`. Two
things were needed: `rebuild` refreshes the panel, so a change the *engine* made shows up in it (the panel reads the
document, it does not keep a copy); and an empty Enter now ends a *pick-first* dialogue, because `Engine::expects()`
says whether the engine wants `Select`/`Entity` (end the loop) or a point/question (where an empty line means "repeat
the last command" — the guard that keeps a stray Enter from the launching terminal harmless).

![Ctrl+S wrote out.dwg](os-save.png)

Ctrl+S saves. The engine never saves a drawing (`Host::save_blob` carries exports only), so this is the app's own door
to `cc_io_cad::save_bytes` — the writer the CLI and the egui app use — writing `.dwg` as DWG 2018 and `.dxf` as R12 via a
temp file and a rename. The strip reported `saved /home/anon/out.dwg (2018, 78 objects, 7212 bytes)` and the shell
above shows the file: **7212 bytes, the same number**, on the guest's disk.

![an A3 sheet showing its viewport's contents](os-sheet-viewport.png)

Paper space shows a sheet: the paper rectangle, its edge, the view fitted to `space.paper` rather than to the linework
on it, and dark ink because paper is light (the first render drew a white title block on white paper). The viewport
rectangle holds the model, transformed by `cc_cad_geom::geom::viewport_matrix` — the same matrix the PDF plot uses — and
clipped to the rectangle: fills as polygons, lines as segments. That pass lives in `raster::draw_viewports` because the
display layer never walks model geometry into a sheet. The twisted "Detail" sheet shows the model turned inside an
untwisted viewport, which is the transform and not a coincidence.

### The window is Richard's mockup

![the drafting window on SerenityOS](os-window.png)

This is the mockup's window, built from measurements of the mockup itself (`docs/ui-notes.md`): a light grey chrome
(`#D4D0C8`) round a dark canvas (`#1D232B`), the menu bar with its ten menus, the ribbon's five tabs, the nine tools
with their shortcuts, the left dock's Layers list with the current layer in brown and a New layer button, the right
dock's Properties table and Download PDF, the `Model | Sheet 1 | +` tabs, the command row and the status row with its
toggles and `CadCraft 0.12.1` (the workspace version, `Cargo.toml`: the row printed `0.8.2`, the release the port
started from, until 2026-12-06 — see SER239).

The controls are not decoration:

| control | what it does |
|---|---|
| tool button | sends that command to the engine, and its check box lights for the command last run - typed or clicked (`Session::command` matches the first word) |
| ribbon tab | each of the five carries its own strip: Draw (nine tools), Modify (Move/Copy/Rotate/Trim/Offset/Erase), Annotate, Blocks, Sheets |
| menu bar | ten menus with drop-downs; every row runs an engine command line or a window action, so the menu is a second way to do what the command row does (File > Quit quits the window through the shim) |
| layer row | makes that layer current through `Doc::set_layer`, as the mockup's hint says |
| New layer | adds a layer to the document |
| left dock tab | Layers lists the layer table, Blocks the drawing's block names, Sheet set its layouts - each with its own hint, so an empty list explains itself, and the button under the tabs says what that tab is for (**New layer** / **Edit block** / **New sheet**) |
| a block row | inserts that block at the next point you click (`INSERT`, the name answered by the row); "Edit block" under the tabs opens one in the block editor instead |
| a sheet row | shows that sheet, the same move as its tab under the canvas (it used to try to make a *layer* of that name current) |
| the block editor | `BEDIT` opens the block in the model's place: the tab under the canvas reads **Editing B1**, the command row carries the engine's own "Editing block \"B1\"..." line, and the canvas draws the block's objects - not the drawing, which is what a blind edit looked like. `BCLOSE` saves the block as one undo step or throws the edits away |
| Model / Sheet N tab | opens that space; `+` sends the engine's new-sheet command |
| Grid / Snap / Ortho | the grid draws; Snap rounds the point a click sends to the grid; Ortho pulls it onto the horizontal or vertical from the previous point |
| LWT | draws the drawing's own lineweights instead of a hairline; the same value the engine's `LWDISPLAY` reads |
| Polar | the engine's polar increment (`Host::polar_inc`, the `POLARANG` sysvar): off is 0 degrees, on is 15, and the pause it puts in the constraint is the engine's own |
| QP | quick properties: shows or hides the Properties dock — the property panel this window has (the same switch as View > Properties panel) |
| (the row is exactly those) | Track and Dyn were in the row with **nothing behind them** - a click only said "not available in this build". They are gone rather than left as boxes that do nothing, and the test `every_status_toggle_has_something_behind_it` pins the row to the wired set |
| Properties | reads the selection and **edits** it: click a value (Layer, Color, Linetype, Weight), type, Enter. One `Doc::change` for the whole selection, so one undo step, and the panel is rebuilt from the document afterwards |
| File > Open, Ctrl+O, the welcome panel's "Open a sample" | the **platform's own file picker** (`GUI::FilePicker`, modal in our window, filtered to .dxf/.dwg/.json) through `ccgui_open_file`; the chosen drawing replaces the open one, with the selection, the pending command and the save path cleared |
| File > New, or `--new-drawing` | starts an empty drawing — and asks first when the open one has unsaved changes: a question with **Save / Discard / Cancel**, where Cancel is the default (Enter and Esc both take it). Save writes the drawing and then goes on; Discard is the only way to lose the work; a cancelled Save dialog does *not* proceed. The dirty flag is the document's own (`Doc::dirty`), so no command has to remember to set it |
| a selected block insert | Properties lists its block and one editable row per attribute value (the row's name is the attribute's tag): type a new value, Enter, and it is one undo step — the only way to edit them, since the engine has `ATTDEF` but no `ATTEDIT` command. The Blocks ribbon strip now offers Attribute (`ATTDEF`) beside Make block / Insert / Edit block / Explode |
| a Blocks dock row | inserts that block: the row answers INSERT's name question, and the insertion point is the next click (the button under the tabs, "Edit block", runs BEDIT and asks for the name instead) |
| the buttons under the dock's tabs | New layer, plus **Rename** and **Delete** on the Layers tab: Rename drives `RENAME` (it answers the kind and the old name, the command row asks for the new one), Delete drives `LAYDEL` (it answers the `N` option and the confirm). Deleting the layer the dot is on moves current to 0 first and says so, because the engine refuses to delete the current layer |
| a layer row's four boxes | plot, lock, freeze, on — click one to set that flag on that layer, through `Doc::set_layer` so each click is its own undo step. A locked layer is not picked, a frozen one is not drawn (the row dims), a layer with plot off is left out of the plot, and the dot still means "new objects go here" |
| the Start menu (Taskbar) | CadCraft is listed under **Graphics** with its own icon: `/res/apps/CadCraft.af` names the binary, its argument, the category and the icon, and `make-image.sh` installs it with `/res/icons/{16x16,32x32}/app-cadcraft.png` (and the `manual CadCraft <version>` line `PackageManager -l` prints). The PNGs are generated by `--write-icons <dir>` from `cc-serenity-gui::appicon`, so the art is still code |
| `VPORTS`, or `--panes 2v\|2h\|3r\|3l\|4` | splits the drawing area into panes of the same drawing: each keeps its own view, the live one is framed in the accent colour and takes the clicks and the crosshair, a click in another pane makes it live (the click is spent on that), the wheel zooms the pane under the pointer, and the divider between two panes can be dragged (kept 10–90 % of the area). `LINKVIEWS ON` ties them together so a pan or a zoom moves every pane |
| the tabs above the command row | one per drawing open in the window: click to switch, `x` to close (which asks the unsaved-work question first), `●` when that drawing has changes. The sheet tabs of the *open* drawing follow them, so the band reads drawings, then sheets. One drawing keeps the old band exactly as it was |
| File > Save as, Ctrl+Shift+S | the platform's **save** dialog (`get_save_filepath`), seeded with the current name; the extension you type picks the writer (.dwg -> 2018, .dxf -> dxf12) and the path becomes the target for Ctrl+S afterwards |
| View > Layers panel / Properties panel | shows or collapses that dock: a collapsed dock is a dock of width zero, so the drawing takes its space and every other band moves by itself. On a 640 px window that is 178 or 148 px of plan back (`--no-docks` collapses both) |
| the tool strip | SerenityOS's toolbar: a **24×24** button per tool with its **16×16** icon centred, icon-only, the tool it last ran filled in the accent colour. The label and the shortcut are in the status row while the pointer is on a button (`Line (L)`), because there are no tooltips here and a 24 px button has no room for words. `--hover-tool 0` names one for a screenshot |
| typing a word in the command field | suggests the commands it could mean, best first, in a popup above the field: from `cc_engine::cmd::suggest`, so the list is the engine's own catalogue with its aliases (typing `co` offers `COPY` first because `CO` *is* its alias). Up/Down move the highlight, Tab completes, a click completes, Esc closes the list. Enter runs what is typed; when the word is not a command at all, it runs the highlighted suggestion instead - so the list can turn a failure into a command but never changes a valid line. `--type dim` opens the window with the list showing, for a screenshot |
| the command field | shows what just happened ("saved /home/anon/fromwin.dwg (2018, 79 objects, 7276 bytes)") and the engine's line ("Specify first point:") while nothing is typed, with the typed text over it - both used to be invisible in the mockup's field |
| Download PDF | opens the Plot dialog: Ink, Pen, **Area** (Sheet / Extents / Display / Window), **Paper** (the engine's thirteen), **Orientation** and **Scale** (Fit or a fixed 1:n), with a **preview of the page** before anything is written. Sheet is the engine's `PUBLISH` (every layout, one PDF); Extents and Display are the page `cc_io_cad::plot::model_sheet` makes, which is what the browser build's dialog does. A drawing with no layout has no sheet, and the dialog says so rather than showing an empty page |
| the canvas | click picks; a left drag draws a selection window (left-to-right encloses, right-to-left crosses); with **Lasso** on (status row, or `LASSOMODE`) the same drag selects freehand instead: a **closed** loop takes what it encloses or cuts, an **open** path only what it crosses (a fence) — the gesture decides, so nothing has to be switched mid-drag, and the path is drawn dotted while it is still a gesture; the middle button pans; a wheel zooms |
| a selected object's grips | a line's ends and middle, a circle's centre and quadrants, a text's insertion point, a polyline's vertices: drag one and the object follows, one undo step on release |
| a dimension | select it: Contents (the override, `<>` = the measurement), Dim scale and Text height are fields in Properties |
| a text | double-click it to edit its string (TEXTEDIT), or select it and type in the **Contents** row of Properties |
| the status row's **OSNAP** control | click it to step all / end,mid / end / off: the marker and the click respect it (`--osnap end,mid` sets it for a screenshot) |
| clicking where objects overlap | the engine takes the nearest; click again in the same spot to take the next one - the command line counts ("pick 2 of 3 at this point") |
| the object snap marker | while a command asks for a point, the snap the click would take is drawn where it is (a small marker and its kind: END, MID, CEN...). The marker and the placement come from the same `cc_cad_geom::pick::snap_best` call, so a click lands on the point the marker promised |
| the "Start drawing" panel | modal over the canvas; "Take the tour" puts it away and opens the Help panel |
| Help > Commands, or `--dialog help` | the Help panel: every command the engine knows, `name` then the aliases the line accepts, from `cc_engine::cmd::COMMANDS` itself so it cannot list a command the command row would refuse. 189 rows (one per `COMMANDS` entry today), scrolled with the panel's own arrows, closed with Esc or Close |
| `--dump <file>` | writes what the reader made of the drawing — one line per object, its id, type and layer, then the layer totals, then the Quick select default's own count — so a host read and a target read of the same file can be compared with `diff` instead of by eye. It is what closed the "19 vs 18" question |
| `QSELECT`, or `--dialog qs` | the **Quick select** dialog: the rule the engine's own `QSELECT` runs — object type with its count, that type's properties, `= <> > < *` or all — plus the two switches the command line has no way to ask for: Include/Exclude, and Append to the current selection. Every row is a control (click it to step it); the Value row is a text field for a length or a string and a list for a layer, a colour or a block name. The count under the rows is live (`18 of 43`), Select applies the rule, Esc closes |
| `FIND`, or `--dialog find --find-text E` | the **Find and replace** dialog: what to find, what to replace it with, match case / whole words / wildcards, and which of text, attribute values and dimension text to look in. The hits list shows each object's text and what it would become; `Select found` selects them, `Replace all` rewrites them as **one** undo step. Both dialogs call the same `cc_engine::cmd::qselect` functions the commands call, so a dialog and a typed line cannot disagree |
| `PLOT`, `PRINT`, `EXPORTPDF` | open the Plot dialog. Before SER121 only the File menu's Plot and the ribbon's Plot button did: the typed command printed that plotting needs the app, in the same window that had the dialog |

Text: the window draws it with **SerenityOS's own font** (`crates/serenity-gui/src/text.rs` records a run per string;
the shim paints them with `Gfx::Painter` and Katica, and answers the width query, so a layout computed in Rust fits the
text the window draws). The host keeps a proportional bitmap face for `--shot` and the tests, which is why the same
code renders a frame without an OS.

Screenshots on the target: `os-window.png` (the window), `os-menu.png` (the Draw menu open), `os-ribbon.png` (the
Modify tab's strip), `os-properties.png` (`--set Layer=FURN`), `os-lwt.png` (lineweights on), `os-open.png` (the
platform file picker in the window), `os-prompt.png` (the engine's prompt in the command field), `os-editor.png` /
`os-select.png` / `os-erase.png` / `os-undo.png` (rung 6), `os-sheet-viewport.png` (a sheet with its viewport),
`os-rotated.png` (rotated text through `Gfx::Painter`), `os-saveas.png` / `os-saved.png` (the save dialog and its
result), `os-snap.png` (the object snap marker on a wall corner), `os-help.png` (the Help panel listing the command catalogue),
`os-block.png` (the block editor: "Editing B1" under the canvas, the block's objects, the Blocks dock),
`os-qselect.png` (the Quick select dialog on the plan), `os-find.png` (Find and replace, its hits listed) `os-palette.png` (the command line suggesting the DIM* commands), `os-new.png` (File > New asking about unsaved
changes), `os-tabs.png` (two drawings open, the plan marked unsaved, the kitchen DWG showing its own sheets) and
`os-layerflags.png` (a row's four cells: WALLS locked, FURN frozen, TEXT not plotting), `os-panes.png` (the 3r
layout with the live pane zoomed) and `os-blocks-insert.png` (a Blocks row's INSERT waiting for its point) and `os-attrs.png` (an insert's attributes as editable rows) and `os-toolbar.png` (the icon toolbar at Serenity's sizes) `os-640.png` (a 640x480 window on the desktop) `os-lasso.png` (a closed lasso and what it selected) `os-plotarea.png` (the plot dialog on Extents, with its page) and `os-nodocks.png` (the 640x480 window with both docks collapsed)
`os-plotwin.png` (the plot dialog on a picked window), `os-appicon.png` (the app icon at both sizes) and
`os-app-icon.png` (the window with its icon in the title bar and on the taskbar), `os-plotpaper.png` (the plot dialog on
A3 portrait), `os-startmenu.png` (the Start menu's Graphics submenu with CadCraft in it) and `os-launcher.png` (CadCraft
launched from that menu) `os-layerrename.png` (the dock's three buttons and the engine's rename prompt) `os-annotate.png` (the Annotate strip with a revision cloud it drew) `os-plotscale.png` (the Plot dialog on a fixed 1:100) `os-leadertext.png` (a leader's text in Properties) `os-statustoggles.png` (the status row after the dummy controls went) and `os-statuscells-compare.png` /
`os-statuscells.png` (the same row as tick cells) and `os-sheetset.png` (`SHEETSET` opening the dock's tab), `os-picture.png` (a PNG attached through the window's picker,
decoded and drawn with its transparency), `os-clipboard.png` (a copy from the first tab pasted into a new second tab) and
`os-properties-compare.png` (`PROPERTIESCLOSE` folding the Properties dock, then `PROPERTIES` bringing it back) and
`os-sheetdate.png` (a new sheet on screen after `LAYOUT`, its title block's DATE cell filled by the host's clock),
`os-installed.png` (the release tarball installed into a stock image, launched from the Start menu) and
`os-serenity-shell.png` (the installer running under SerenityOS's own Shell, into a staged root).

What is honestly short of the mockup, and why:

* **rotated model text** still uses the bitmap face: Serenity's `Gfx::Painter` has no rotated text, so a rotated label
  would have to be rendered to a bitmap and blitted with an affine transform - worth doing, not done.
* **Track and Dyn** were inert because this engine has nothing behind them; rather than say so every time, they are no
  longer in the row. Polar is now the engine's polar increment and QP is the Properties dock, so every toggle that is
  left does something.
* **a second ribbon row** exists in Richard's live browser app and not in his mockup; the window follows the mockup.

Earlier notes on the same subject (fixed-width face, no bold) are in `docs/ui-notes.md`; both were fixed in SER85-SER87.

### When a build lies

Three failures on this host look like code bugs and are not. All of them are fixed by deleting the affected crate's
artifacts and rebuilding, and none of them is worth debugging in the source:

| symptom | what it is |
|---|---|
| `unknown relocation (2864247516)` from `ld.lld`, `LLVM error: st_name … past the end of the string table`, `rustc interrupted by SIGBUS`, `rust-lld: relocation refers to a discarded section` | a truncated object or rlib, usually from a build that was interrupted (a full disk does it too: check `df -h` on the filesystem holding `target/` first) |
| `cargo build` says `Finished` in under a second and the binary's mtime does not change | a stale fingerprint; `touch` the source file and rebuild |
| clippy ICEs on one crate while the same code passes per target | the same artifact problem; `cargo clean -p <crate>` |

The lesson that cost the most: **after an interrupted build, check the binary's mtime before believing a fix works** —
a stale artifact behaves exactly like a code bug, and I spent three VM boots chasing one.

### The tool set is the engine's, not the port's

`CIRCLE`, centre then radius point, on the target: the circle is in the drawing and the strip says `COMMAND: CIRCLE`.

![a circle drawn with two clicks](os-circle.png)

Worth stating plainly, because it is the reason rung 5 came before the editor: the port implements **no tools**. Every
command in the engine's table that asks for points (`LINE`, `CIRCLE`, `ARC`, `RECTANG`, `PLINE`, `MOVE`, `COPY`,
`ERASE`, `ZOOM`, …) is reachable from the command line as long as the `Host` answers clicks — and it is the engine
that decides what the next point means.

### Selecting and deleting, on the target

![a picked wall highlighted in the accent colour](os-select.png)

The accent-coloured line is the *selection highlight*: `ERASE`, a click on the top wall, and the overlay draws the
picked entity over the document while the strip reports `click (4000.0, 5239.7) taken=true`. Enter then finishes
the selection and the engine deletes it:

![one entity erased](os-erase.png)

And typing `U` — the engine's own UNDO alias — puts it back, through the same command line:

![undo restored the wall](os-undo.png)

Three things this needed beyond "the click arrives":

* **pick tolerance is a screen distance, not a drawing distance.** It was a fixed 0.5 units; at the sample plan's
  12 % zoom one pixel is ~8 units, so a click had to land within 0.06 px of the wall. It is `6 px / zoom` now, and
  a test pins both sides (a click 2.4 px away picks, 7 px away does not).
* **an empty Enter finishes a selection but does not repeat a command.** While something is picked it goes to the
  engine ("Select objects" → Enter → delete); with nothing picked it does nothing, because to the engine an empty
  line means "repeat" — which is how a stray Enter turned "Specify first point:" into "Command: LINE".
* **`--timing` reports the last click** (world point and whether the engine took it) in the strip, because a click
  that lands nowhere is otherwise completely invisible.

### Two bugs the target found, and one about the disk

Typing `LIST` into the window did nothing useful at first, for two reasons that only a real desktop exposes:

* **SerenityOS `KeyCode` is not ASCII.** The shim forwarded `event.key()` as an int, and `Key_L` is not `0x4c`, so
  every typed command arrived as the wrong letters (the strip read `> TQL` for `LIST`). It translates to ASCII now
  — `event.code_point()` when the key has one (letters, digits, punctuation, shift applied), and the four control
  keys the command line needs, else nothing.
* **The window did not take the keyboard.** Launched from the terminal, it opened behind it and keys went to the
  terminal. `move_to_front()` after `show()` fixes it (this LibGUI has no "activate" call).

And the reason the rung-5 target build looked impossible for an hour: **`/home` was 98 % full** (12 GB of 512 GB
free, a 14 GB `target/`). A full disk truncates object files, and the compiler reports it as
`unknown relocation (2864247516)`, `symbol '' is already defined`, `unknown start of token: \u{6}` and SIGSEGVs in
a different crate every run — which reads exactly like failing RAM. Clearing `target/debug/incremental` and
`target/release` (7 GB) made the same command build. rustc still dies intermittently on this host and a retry loop
gets through it; that part is real, but it is not corruption.

### Rung 4: keys are commands, and the window says where you are

The keys used to be a `match` inside the event handler. They now resolve through a table
(`crates/serenity-gui/src/commands.rs`, `UI_COMMANDS`) and go through one `dispatch`, which is the shape the rest
of the repository uses for everything a user can do — so a control channel can call `view.fit` later without the
window changing. Five commands so far: `view.fit`, `view.zoom_in`, `view.zoom_out`, `view.reset`, `space.next`,
plus `space.model`. An unknown id is an error naming it, not a silent no-op, and a test walks the table and fails if
any id has no handler.

The frame now carries a **status strip** at the bottom — the space on screen, the zoom, and the keys — drawn into
the raster rather than over it, so `--shot` shows exactly what a user sees and a test can assert on it:

```
MODEL   12%   |   F FIT   +/- ZOOM   1 ONE-TO-ONE   TAB NEXT SPACE   M MODEL
```

![rung 4 on SerenityOS: a fitted plan and a status strip](os-rung4.png)

The C++ runtime is the interesting part of this rung and has its own note: [CXX-RUNTIME.md](CXX-RUNTIME.md). The
short version: SerenityOS has no C++ runtime for a clang build, so `libc++abi` was built for the target here
(exceptions off, PIC on, 20 objects, first try) and shipped as **one shared `libcxxrt.so`** together with the two
symbols nobody else provides. Two `DT_NEEDED` names used to be left over — `libstdc++.so.6` and `libgcc_s.so.1` —
because clang 21 hands the link to `g++`, whose defaults came before `-lc` and captured `std::nothrow`, `operator
new` and friends. `-nostdlib` plus `-lcxxrt` on the shared link removed both, and `libc.so` needed the same
relink. Nothing on this target names a library it does not have.

### Building it

```sh
# once: SerenityOS's clang sysroot with LibGUI (see CXX-RUNTIME.md for the libc++abi half)
ninja -C serenity/Build/x86_64clang -j 10 LibGUI
ninja -C serenity/Build/x86_64clang Userland/Libraries/LibGUI/install Userland/Libraries/LibGfx/install

ports/serenity/build-gui.sh check     # build + the symbol closure check
cargo run -p cadcraft-serenity -- --shot /tmp/frame.ppm   # the same frame, on the host
```

### The command line suggests what it could mean (SER122)

![the command line suggesting the DIM* commands](os-palette.png)

Typing `dim` puts the DIM family above the field, best match first. The ranking lives in the engine
(`cc_engine::cmd::suggest`), not in the window, because what the list offers has to be exactly what the line accepts:
an exact name first, then an exact **alias** (`co` offers `COPY` first, because `CO` *is* the command), then names and
aliases that start with the prefix, then a substring match for prefixes of two letters or more. `_NAME` hidden commands
are not offered unless the prefix starts with `_`. Each suggestion is shown with the aliases that also reach it.

Keys: Up/Down move the highlight (the shim now forwards the arrows - SerenityOS's `KeyCode` ordinals are not ASCII and
not stable, so it maps them to two codes of the window's own), Tab completes with the name and a space for its
arguments, a click on a row does the same, Esc closes the list and then clears the line.

Enter is the interesting one, and it is deliberately conservative: it runs what is typed. Only when the typed word is
**not** a command does it run the highlighted suggestion — so `qse⏎` opens Quick select instead of saying "unknown
command", while `LINE⏎` still starts the engine's LINE and no list can change a valid line. That rule is one test.

There was nothing to port here: the egui build registers `app.palette` on Ctrl+K and routes it to "it is not in this
version" (`ribbon.rs:232`, `:1008`), so this is ahead of the browser build rather than level with it.

### Several drawings in one window (SER124)

![two drawings open, each with its own sheets](os-tabs.png)

New and Open now open beside the drawing that is already there: a tab per drawing at the left of the band, the
sheets underneath belong to the one on screen, and every drawing keeps what belongs to it — its engine (so its
undo history and its pending prompt), its display cache, its view, its file and its save target. Clicking a tab swaps
all of it; `x` closes one — asking the same question SER123 introduced when it has unsaved changes — and `●` marks a
drawing with changes, so the tab strip says what the window is hiding.

Two rules keep the tabs from breeding: New and Open **reuse** the tab of a drawing nobody has touched, and they take a
new tab when the open one is real (`File > New` on an edited plan gives two tabs; on an empty Untitled it replaces it).
The last drawing cannot be closed — a window with no drawing would have to invent one — and the strip only appears at
two, so a single drawing looks exactly as it did before this existed (the sheet-tab geometry is the same code path).

Where the state lives: the open drawing stays in the session's own fields, so the drawing code never has to go through
a map; the others wait in `Slot`s and their place in the tab order is the one `None` in the vector. Switching stashes
the open one into that `None` and takes the target out. That is the whole mechanism, and it is what makes the tab's
engine keep its own unfinished command: switch away mid-`LINE` and back, and the prompt is where you left it.

A tab is named after the file the drawing **saves to** — `plan.dxf` opened without `--save` is titled
`plan-edited.dwg`, because that is the sibling `Ctrl+S` writes — and `●` carries the rest of the story.

### Split screen: several views of one drawing (SER126)

![the 3r layout: the live pane zoomed 2x, the others at fit](os-panes.png)

`VPORTS` (and the `--panes` flag) cuts the drawing area into 1–4 panes of the same drawing: the engine's own layouts
(single, 2v, 2h, 3r, 3l, 4), each pane with its own camera. The live pane is framed in the accent colour and owns the
crosshair, the overlays, the grips and the snap marker; a click in another pane makes it live and is spent on that; the
wheel zooms the pane under the pointer; and the divider can be dragged, with the split kept between 10 % and 90 % of
the area. `LINKVIEWS ON` ties every pane to the live one, so one pan or zoom moves them all.

The mechanism is small on purpose: the live pane's view *is* `Ui::view`, so every existing path that reads the camera
keeps working, and `Ui::canvas_rect()` returns the live pane's rectangle instead of the whole band — which means the
world mapping, grips, snap and fit all follow without one call site changing. The other panes' cameras live in
`SplitPanes::views`, and switching panes swaps the two views, so each pane remembers what it was showing.

The target found a crash in the first version, which is now a regression test: asking for a split before the window had
a size gave `panes::rects` a canvas narrower than the gap and it panicked (`min > max, min = 1, max = -3`). A canvas
with no room for two panes and their gap is one pane.

`SER125`'s layer table is visible in the same frame: the dock's rows end in the four flag cells.

### A block row inserts, and the raster learned about the clip (SER128)

![the Blocks dock: B1 listed, and the row's INSERT asking for the insertion point](os-blocks-insert.png)

A row in the Blocks dock used to open the block editor; it now does the thing a person does more often — it
**inserts** that block. The row answers `INSERT`'s name question and the next click is the insertion point; the button
under the tabs still says "Edit block" and runs `BEDIT` (which asks for the name), and the Blocks ribbon strip now
offers Make block / Insert / Edit block / Explode. The screenshot is the state right after the row acted: the strip is
asking `Specify insertion point [Scale/Rotate]:`, which is the proof that the row answered the name and the engine is
waiting for the point.

Taking that screenshot found a real bug in the raster, and it is the more important half of this increment: **the
anti-aliased line rasteriser checked the window bounds but not the frame's clip.** Every other pixel path goes through
`put`, which respects `set_clip`, but `wu_line` is the hot path and writes its own pixels — so anything the drawing
drew outside the canvas painted over the chrome. The Insert preview in the screenshot's first take drew its blue lines
across the ribbon and the right dock, over the menu bar. On the host the same state looked clean only because nothing
had set a cursor, so there was no preview to spill. The clip is applied in the line loop now, with a raster test that
draws two diagonals across a frame clipped to a 16×16 square and checks that not one pixel outside it changed.

The other bug this increment hit was my own ordering: `--dock-row` ran *before* the `--cmd`s that make the block, so
it asked INSERT for a block that did not exist and the rest of the commands became answers to it. It runs after them
now, with the other "after the commands" hooks.

### The space on screen is the space being edited, and the sheet is dated today (SER149)

![a new sheet after LAYOUT, framed on its title block: the window followed the engine to the sheet, and the DATE cell reads 2026-11-15](os-sheetdate.png)

Two things were wrong around the sheet tabs and the clock, and the first one only showed up because the second one
needed a close-up of a new sheet.

**The tab and the engine did not share a space.** `LAYOUT` switches the *document* to the sheet it makes, but the window
kept its own idea of which space was on screen, so after a new sheet the canvas still showed the model while the next
`LINE` went into the sheet nobody could see. The mirror bug was there too: clicking the Model tab showed the model but
left the engine in the sheet. A click on a sheet tab and a command that changes space now both go through one mapping -
scene index 0 is the model (or the block editor's loose space), index i+1 is layout i, which is exactly the order the
display layer builds the scene in (`space_of_index` / `index_of_space`) - so the tab, the canvas and the engine name the
same space, and `--space N` at start-up is honoured by the engine as well.

**The window did not know the time.** `Host::now_ms()` was not implemented, so `LAYOUT`'s title block was stamped
`1970-01-01`, PUBLISH wrote a 1970 `/CreationDate` into its PDF, and SWBOUT dated its macro the same way. The host now
reads `SystemTime` (std, which the target has). The same pass answers `Host::pick_radius()`: BVSHOW's isolate asks for a
tolerance in drawing units and was given the engine's 1-unit default instead of the window's 6-pixel reach at the current
zoom.

**And framing the close-up found two view bugs.** A `ZOOM Window` given before the window existed was computed against
a 0x0 canvas and then thrown away by the first paint's own fit, so a scripted `--cmd ZOOM W …` did nothing; those
requests are kept and applied by the first paint, which still fits the drawing when there was no request. And
`fit_window` mapped the window onto the whole *window* instead of the canvas, so the zoom was too large and the frame
landed partly under the docks - which is why the first attempt at this screenshot cut the date in half.

The test draws a line straight after `LAYOUT` and asks the document which space holds it, then clicks Model and checks
the engine came back; it bounds the clock to a sane decade, looks for the date text in the new sheet's title block, and
checks the pick reach at a 0.5 zoom; another test builds a session with no window size, runs `ZOOM W`, and checks the
first paint keeps the zoom.

### The Properties commands open and fold the panel they name (SER148)

![before and after: PROPERTIESCLOSE folds the Properties dock and the drawing takes its width, then PROPERTIES brings it back](os-properties-compare.png)

`PROPERTIES` (PR, PROPS, CH, MO, DDMODIFY) and `PROPERTIESCLOSE` (PRCLOSE) are quiet engine commands: all they do is call
`Host::props(open)`. The host did not implement it, so both lines did **nothing at all** - no panel moved, no message
either - while the right dock, which is the Properties panel, belonged to the window and could only be switched from the
status row's QP control or View > Properties panel. `QPMODE` had the same hole: `Host::quick_props()` was ignored even
though the window has exactly that switch.

The host now records the wish and the session drains it, the channel SER143 built for the drafting toggles because a
command cannot rearrange the window from inside itself: `props(open)` sets the dock's shown state and re-applies the
window metrics, `quick_props()` runs the same `toggle_dock("right")` the QP control uses. The test types the command
names and checks the dock's band and the canvas width both ways, plus the `PRCLOSE` alias and `QPMODE` twice.

### One clipboard for every drawing in the window (SER147)

![a copy made in the first tab pasted into an empty second tab: 43 objects on the command line, the pasted plan in the drawing](os-clipboard.png)

`COPYCLIP` in this window was printing a lie. The engine copies into its own clipboard and then offers the same copy to
the *host's* shared store, for another drawing to paste; `Host::clip_put` was not implemented, so it answered `false`,
which the engine reports as "It is too big to share with other tabs: only this tab can paste it." The copy was not too
big - nothing was wrong with it - and a second tab's `PASTECLIP` really did find nothing.

The window now keeps that store (`Shared.clip`), one per window, and every tab's engine is handed the same `Shared`, so
a copy made in one tab is what the next tab pastes. That is also how the browser build behaves: one clipboard for the
whole page. The test copies everything in the plan, starts a new drawing (a new engine, whose own clipboard is empty),
pastes, and finds the copied objects in it - and checks the "too big" line is gone from the first copy's output.

The screenshot needed one hook: `--cmd` runs before `--also-open`, so a command that belongs to the *second* tab has no
way in. `--after-open-cmd` runs after the open (and after `--new-drawing`), the same "after the commands" ordering
`--dock-row` uses.

### The window attaches and draws pictures (SER146)

![a PNG attached through the window's picker, decoded and drawn under the plan's linework - its transparent half shows the drawing through it](os-picture.png)

The engine has had the whole picture path since the browser build: `IMAGEATTACH` asks the host for files, `cc_io_cad`'s
raster decodes them under `image::Limits`, and the display layer already emitted a `SpaceImage` per record. The window
was the missing half: SER145 made `can_pick_files()` true, but `pick_pictures` still answered `Unsupported`, and even a
picture already in the document was never painted. So a drawing with a photograph in it showed a frame and a file name,
and `IMAGEATTACH` said the host had no files.

Now `Host::pick_pictures` queues a request (`Pick::Later`, the drawing picker's own seam), the session opens
`GUI::FilePicker` filtered to PNG / JPEG, reads the file and answers through `Engine::deliver_files` - or with an empty
list when the person cancels, because a picker that never answers leaves the command waiting forever. The app decodes
each `SpaceImage` the space on screen names (`cc_io_cad::raster::decode`, at most 1024 px a side and 48 MB in the cache),
then the raster draws the pixels:

- the record's affine maps *source pixels* to world, so each screen pixel is mapped back through the view and that
  affine to a source pixel - rotation, mirroring and scale come out of the matrix, not out of special cases;
- the picture's own alpha and the record's opacity blend over the canvas (`put`'s usual path), so the transparent half of
  the fixture shows the plan's lines through it;
- a block's clip polygon (IMAGECLIP) is tested in source-pixel space, and the frame's clip holds as it does for lines;
- a sheet's viewport composes its model→paper matrix with the picture's affine and drops the frame's clip to the
  viewport's rectangle, so a picture in the model shows through a viewport at the viewport's scale.

What is still not automatic: a DWG that *names* an image file does not go looking for that file beside the drawing - the
engine's `IMAGE` command lists the missing ones and asks for them, and now the window can answer. The platform's picker
takes one file, so `IMAGE`'s several files are picked one at a time.

Two things the increment needed that are worth keeping in mind. The decode lives in the *app* (`sync_pictures` on the
first paint after a picture version changes), not in `cc-serenity-gui`, so the GUI crate stays free of file formats and
the raster only receives pixels. And `--attach-picture PATH` (the screenshot's stand-in for the dialog) first measured
the *view*, which is not fitted before the first paint - it placed a 1-unit picture at the origin. It measures the
drawing's own bounds now, which is what a person would expect a scripted attach to mean.

### The engine is told about the panel and the picker the window has (SER145)

![SHEETSET opening the dock's Sheet set tab, with the engine's own line in the command row](os-sheetset.png)

The engine asks the *host* whether it has a panel or a dialog before using it, and two of those answers were wrong: the
window was telling the engine "no" about things it owns. That made two commands under-sell the window.

| command | before | now |
|---|---|---|
| `SHEETSET` (SSM) | printed the browser-only line, as if the Sheet Set panel belonged to the web page | opens the dock's **Sheet set** tab and prints the engine's own "The Sheet Set panel is in the left panel" line |
| `XATTACH` / `XREF` Reload | "this host cannot pick files", so attaching a reference was impossible from the window | asks for a drawing, opens the platform picker, and hands the file to the engine |

The host now answers `sheet_set() -> Some(None)` - the panel exists, and no *set file* is open, because this window's
panel lists the drawing's own sheets - and `can_pick_files() -> true` with `pick_drawing()` queueing the request
(`Pick::Later`), because a command runs inside `Engine::text` while the dialog belongs to the frame loop. The session
drains the queue and answers through `Engine::deliver_drawing`.

The part worth being careful about: **a cancelled picker has to answer too**. `XATTACH` waits for `Kind::File` and
`deliver_drawing(None)` is what ends it; without that the command would wait for a file nobody will pick, forever. The
test drives exactly that path, then delivers a real drawing through the same door and checks the reference lands in the
document with its objects.

Three other host capabilities are deliberately still `false`, and the test suite's habits around them stay honest:
`parameters()` (no Parameters panel), `shortcuts()` and `compare_settings()` (no keys editor, no compare dialog),
`has_viewports()` / `has_turn_view()` / `open_in_3d()` (no MSPACE, no UCS view turning, no 3D). Those commands print the
browser-only line, which for this window is the truth.

### The status row's switches are tick cells, not white boxes (SER144)

![before and after: a full-width white well around an "on" control, then a filled tick cell before every label](os-statuscells-compare.png)

The "on" state used to be a **full-width white well** around the label, and it read as a box overlaid on the row rather
than a decision about it. Three things were wrong with it, all visible in the top half of the picture:

- the well was as wide as the word plus padding, so neighbouring controls' boxes nearly touched (`QP` and `OSNAP all` ran
  together) and the row's spacing had to be squeezed to make them fit;
- the label inside a well was drawn **one pixel lower** than the same label outside one (`r.y + 4` against `y + 7`), so
  a toggle jumped as you clicked it;
- the well was `status.h - 9` tall - 9 px - for a font whose glyphs are ~11 px, so the text stuck out of its own box.

Now every control is **a 7×7 tick cell and a label**, the same language the layer rows use: filled when the switch is
on, a hollow outline when it is off, the cell vertically centred on the text, and the label at `cell + gap` so **it never
moves when the switch flips**. Object snap is drawn in the same shape with a filled cell (it is a control with a state,
not a toggle that can be off). Spacing is `cell + gap + label + 12`, so nothing touches anything.

The test `a_status_toggle_is_a_cell_and_a_label_that_never_moves` pins it: the rect of a toggle is identical on and off,
the cell sits inside it and is exactly 7×7, controls do not overlap, and object snap follows the last toggle.

### The status row is only controls that do something (SER143)

![the status row: Grid, Ortho, Polar, Snap, LWT, Lasso, QP and OSNAP - Polar lit, and no Track or Dyn](os-statustoggles.png)

The row had four controls with nothing behind them: **Track** and **Dyn** had no engine seam at all, **Polar** was a
hard-coded `false`, and **QP** was too. Two of the four turned out to have something real to switch:

- **Polar** is the engine's polar increment - `Host::polar_inc` / `POLARANG` - so the toggle sets 0 degrees (off) or 15
  (on) and the constraint comes from the engine.
- **QP** is the Properties dock: the property panel this window has, so the toggle is the same switch as
  **View > Properties panel** (SER134).

**Track** and **Dyn** are gone from the row. A control that says "not available in this build" is honest, but it is still
a box that does nothing, and the row is not a place to advertise the engine's gaps. The test pins the row to exactly
`Grid, Ortho, Polar, Snap, LWT, Lasso, QP` so a fifth dummy cannot creep back in.

While wiring it, a second dead path surfaced: `Host::set_toggle` answered only `lwt`, so the LISP host's
`(setvar "ORTHOMODE" 1)` / `SNAPMODE` / `GRIDMODE` silently did nothing in this window. The window now drains those
requests into its own switches, with a test - and the first version of the `--status-toggle` flag clicked a rect built
from a layout the window had not sized yet (`h = -9`), so it clicked nothing; that is why the flag calls the toggle's
own method.

### A leader's text is editable, and there is no leader-edit command to miss (SER142)

![a leader on the plan with its text, and the Properties panel naming it Leader with its Contents](os-leadertext.png)

The port's last listed gap was the "leader-edit family" - `MLEADEREDIT`, `QLEADER` and friends. Reading the engine
settles it: neither command exists in its catalogue, and the tool that does the job is **`TEXTEDIT`** (aliases `ED`,
`DDEDIT`), which takes a Text *or a leader's text* alike (`draw2::is_texty`). The window already edited a leader's text
twice over - double-clicking it, and its **Contents** row in Properties - and the Annotate tab now also has an
**Edit text** row for the command, so it is discoverable without knowing it exists.

Two things the screenshot fixed:

- the Properties panel called a leader **"Object"**. It says **Leader** now - the row underneath is the leader's text,
  and "Object" told nobody anything.
- the test that guards the claim: a leader is drawn through `MLEADER` (arrowhead, landing, then text, whose prompt is
  multi-line so an empty line ends it), `TEXTEDIT` rewrites it, and `cmd::lookup` must return **None** for
  `MLEADEREDIT`, `QLEADER` and `LEADEREDIT` - so nobody can grow a row for a command the engine does not have.

### The plot dialog chooses the scale (SER141)

![the Plot dialog on a fixed 1:100: the plan small on an A4 page, and the label saying 1:100](os-plotscale.png)

The sixth row is **Scale**: "Fit" first, then the engine's own standard scales (`cc_io_cad::plot::scale_list`, twenty
metric ratios, or architectural first when the drawing is imperial). Fit is what every model plot did before - the area
scaled into the page - and a fixed `1:n` is the browser dialog's other half.

What the row really changes is only the *drawing on the page*: the page, its paper and its orientation stay, and the
label under the preview says which case it is - `1:27.87 (fitted)` for Fit, `1:100` for a fixed scale, and
**`1:10 - too big`** when the area does not fit the page at the chosen ratio (measured on this plan: Fit is about 1:28,
so 1:10 overflows and 1:100 leaves it small). The test measures that: the fixed scale's drawing is under 60 % of the
fit's width in page millimetres, the page dimensions do not change, and 1:1 reports "too big" rather than plotting off
the edge.

### The Annotate tab is as wide as the engine (SER140)

![the Annotate strip: both text commands, the four dimension tools, the leader and a revision cloud drawn on the plan](os-annotate.png)

The tab had Text, Dimension and Leader. The engine has the whole dimension family and the revision cloud, so the strip
is now **Text, MText, Dimension, Aligned, Angular, Radius, Diameter, Leader, Revcloud** - nine buttons, and a test holds
each of them against `cmd::lookup` and against the icon set, so a row cannot be added for a command that is not there or
with an icon that is not drawn.

Three icons are new and drawn in code (`dimangular`, `dimradius`, `revcloud`); TEXT/MTEXT share the "I" glyph and
DIMLIN/DIMALIGNED share the dimension glyph, because the icon belongs to the command family and two buttons reading the
same is honest about what they do - the status row names whichever is hovered.

The screenshot also draws: `--cmd REVCLOUD --cmd P --cmd <points> --cmd ""` puts a revision cloud round the living area,
and the command row says "Revision cloud finished". Nothing about that is window-side; the cloud is the engine's.

### The layers dock renames and deletes (SER139)

![the Layers dock's three buttons, and the engine waiting for the new layer name](os-layerrename.png)

The table could create a layer and set its four flags, and that was all: `RENAME` and `LAYDEL` existed and had no row.
The dock's button row is now **New layer | Rename | Delete** on the Layers tab (one button on Blocks and Sheets), and both
new ones drive the engine's own commands rather than re-implementing them:

- **Rename** sends `RENAME`, answers its first two questions (`LA`, then the current layer's name) and leaves the third
  to the person - the command row shows the engine's **"Rename 0 to:"**, which is the screenshot.
- **Delete** sends `LAYDEL`, answers its `N` option with the layer's name, then the confirm.

Two behaviours came out of wiring them honestly. `LAYDEL` **refuses the current layer**, and the dock's table has no
selection separate from the current one - a row click *makes* the layer current - so Delete on the dot's layer would
have been a button that always fails. The window therefore switches current to `0` first and **says so** in the strip
("current layer is now 0 (a layer being deleted cannot be current)"), rather than overriding the engine's rule
silently. And `LAYDEL`'s prompt asks for a *point* or the `N` option, not a name: answering the name directly did
nothing at all until the test caught it.

The engine's refusals still hold and are tested: layer `0` cannot be renamed or deleted.

### The app is in the Start menu, with its icon (SER138)

![the Start menu's Graphics submenu: 3D File Viewer, CadCraft, Image Viewer, Pixel Paint](os-startmenu.png)

![CadCraft launched from the Start menu: the welcome panel, the drawing, and its taskbar button](os-launcher.png)

The icon was on the window but the app was not in the **Start menu**. A Serenity launcher entry is an **`.af`** file in
`/res/apps` (`LibDesktop::AppFile`), not a `.desktop`:

```
[App]
Name=CadCraft
Executable=/bin/cadcraft-serenity
Arguments=/home/anon/plan.dxf
Description=A 2D CAD drawing application
Category=Gra&phics
IconPath=/res/icons/16x16/app-cadcraft.png
```

The one trap: the category carries its **accelerator inside the word** (`Gra&phics` underlines the p, as the tree's own
Graphics apps write it), and the category *string*, `&` included, is the menu's key. Written as `Graphics` or
`&Graphics` the entry becomes a **second "Graphics"** submenu that renders identically - I shipped that state twice
before reading `ImageViewer.af`. A test now holds the file to the keys `AppFile` reads and to the category the tree uses.

The icons are `/res/icons/16x16/app-cadcraft.png` and `/res/icons/32x32/app-cadcraft.png`, written by
`--write-icons <dir>` from `cc-serenity-gui::appicon`: the PNG encoder is in the crate (stored-deflate zlib, Adler-32,
chunk CRCs), so the art stays generated in code with no image library and no third-party asset.
`ports/serenity/appicons/` holds the checked-in output plus the `.af`, and `make-image.sh` installs all three - the
image needs no host build step.

The screenshots are the real proof, and they needed one new instrument: `e2e.py --click X,Y` (the guest's absolute
pointer through QMP `input-send-event`, the same vmmouse path `qmp_type.py` uses) plus `--no-command`. Start > Graphics
> CadCraft launches the app with its arguments, which is the second screenshot.

### The plot dialog chooses the paper and the orientation (SER137)

![the plot dialog on A3 portrait: the two rows that choose the page, and the portrait page they make](os-plotpaper.png)

Two rows were missing: the model areas plotted on one hard-coded A4 landscape, and the engine's `PAPERS` table has
thirteen papers. **Paper** steps through them by their own labels (`ISO A4 (297 × 210 mm)`, `ISO A3 (420 × 297 mm)`, …)
and **Orientation** turns the sheet; the preview box takes the paper's own proportions, so A3 portrait looks like a
portrait page and not like a landscape one, and the scale line follows (a bigger sheet is a smaller 1:n).

The row is the engine's: the index is one into `cc_io_cad::plot::PAPERS` and the key handed to `model_sheet` is that
row's own `key`, so a label the engine cannot make cannot be offered — a test walks every paper and checks
`make_paper(key).key == key`. That test is why the sheet area now says "a sheet plots on its own paper — Paper and
Orientation are for the model areas": `PUBLISH` plots each layout on the paper the sheet carries, so for the Sheet area
these two rows would otherwise be a control that changes nothing.

### The app has an icon (SER136)

![the icon as drawn, 16 and 32 pixels, over a checker so the cut corners show](os-appicon.png)

![the window with its icon in the title bar, and its taskbar button](os-app-icon.png)

A Serenity window's icon is a `Gfx::Bitmap` handed to `Window::set_icon`: the title bar draws it and WindowServer puts
the same bitmap on the taskbar button. The port had none, so `CadCraft` sat in the taskbar as a blank button.

The icon is **drawn, not shipped**, like the toolbar's: `crates/serenity-gui/src/appicon.rs` draws a **16-unit drawing**
at whatever size is asked for — 32 for the window list, 16 for the title bar and the taskbar — so both sizes are the same
mark instead of one bitmap scaled down. It is a room's outline with a stroke being drawn across it, in a warm amber on
the app's own blue, with the corners cut so the taskbar shows a tile and not a block of paint. At 16 px the stroke is
shorter and thicker than at 32, because a full diagonal one pixel wide turns into a dashed line.

The shim grew one entry point, `ccgui_set_icon(pixels, w, h)`: it copies the words into a `Gfx::Bitmap` with the same
`0xAARRGGBB` → RGBA8888 conversion the canvas already uses, keeps a `RefPtr` to it alive and calls `set_icon`. The app
calls it once, on its first paint, when there is a window to give it to (`--icon <path.ppm>` writes the strip above for
this README).

Two things the pixels needed that the raster did not have: `Frame::cut_rect`, because `fill_rect` forces alpha to 255
and so "fill with 0" paints black corners rather than cutting them, and a size-aware stroke, for the reason above.

### The plot window, and two bugs its tests found (SER135)

![the Plot dialog on the Window area: the rectangle picked on the drawing, previewed on its page](os-plotwin.png)

The fourth area is the browser build's `window`: the Plot dialog's **Window** puts the window aside, the next drag on the
drawing is the rectangle, and the dialog comes back on that window with its page previewed — plot it and the PDF is
exactly that rectangle. The engine's hook for it (`Host::plot_window`) is answered too, so a `_PLOTWIN` from the engine
and a drag in the window agree. `--plot-window "minX,minY,maxX,maxY"` picks one for a screenshot.

Two real bugs came out of writing its test and looking at the render:

1. **The page was A3, not A4, and nothing said so.** The paper constant was `"iso_a4"`; the real key is `"iso-a4"`, and
   `make_paper` falls back to `PAPERS[1]` — A3 — for an unknown key. So every model plot was on a 420×297 page. The
   Extents screenshot in SER133 was taken that way (that is why its scale changed from 1:19.51 to 1:27.87 here). The
   test now asserts the page is 297×210.
2. **The preview painted outside its page.** A model area's display list is the *whole drawing transformed*, not just
   what the window holds — the PDF drops the rest at its media box, but the dialog scales millimetres into its own box,
   so segments outside the page were drawn over the dialog's face and the drawing behind it. The preview now clips each
   segment to the page (Liang–Barsky), and the test walks every segment and fails if one leaves the paper.

### A dock can be collapsed (SER134)

![the 640x480 window with both docks collapsed: the plan takes the whole width](os-nodocks.png)

Serenity apps let a side panel be hidden, and on a 640 px screen the two docks were taking 326 of 640 pixels. View >
**Layers panel** and **Properties panel** now collapse them. The mechanism is one line of arithmetic: a collapsed dock
is a dock of *width zero* in the window metrics, and the layout derives every other rectangle from those metrics — the
canvas, the docks, the sheet tabs start, the tool strip's right edge. Nothing else in the window knows a dock can be
gone. At 640 px the drawing goes from ~314 to 640 pixels wide.

Two things this cost. `Metrics` had to become comparable (`PartialEq`) so the viewer could skip a repaint when nothing
changed, and the left dock's contents had to be **extracted into their own function**: the first version zeroed the dock
rect but kept painting its tabs, "New layer" button and layer rows, so they printed straight over the plan that had
taken the space. The dock is now `if l.left.w > 0 { draw_left_dock(…) }`, and the guard is what the screenshot proves.

### The plot dialog plots an area, and shows the page first (SER133)

![the Plot dialog on Extents: the page it would plot, and its scale](os-plotarea.png)

The dialog could set ink and pen and nothing else, and it plotted the sheet — which for a drawing with no layout is
nothing at all. It now has an **Area** row with the three areas the browser build offers, and a **preview of the page**
drawn from the same display list the PDF is made from, so a plot cannot be a surprise: the screenshot is Extents, the
A4 page the plan fits on, and its scale under it (`1:27.87 (fitted)` — see SER135 for why it used to read 1:19.51).

Where each area comes from is the honest part. **Sheet** is the engine's `PUBLISH` — it plots every layout into one
PDF — and stays that. **Extents** and **Display** are *not* engine commands: the engine's `PUBLISH` only knows sheets,
so the window builds the page with `cc_io_cad::plot::model_sheet` + `display_list` + `to_pdf_pages` and saves it through
the same `Host::save_blob` the engine uses. That is exactly what the browser build's dialog does (`plotdlg.rs`
`current_sheet`), so this is a port of a UI-level behaviour, not an invention. Display is the live pane's world
rectangle, which is what "Display" means in CAD.

What was **not** here at first, and is now: the Window area (SER135). What still is not: the **paper** and
**orientation** rows (a model page is A4 landscape here — the constant says so, and SER135 is why the constant now has a
test), and
**texts in the preview** (it draws the strokes; a page 120 mm across does not need its labels to be legible). A drawing
with no layout has no sheet, so the sheet area's preview is empty and the dialog's note says "no sheet in this drawing -
Extents plots the model" rather than showing a blank page.

Two small corrections came from looking at it: the scale line read `(fitted) (fits)` because the engine's label already
says "fitted", and the sheet preview was silently absent instead of explained.

### Freehand selection: lasso and fence (SER132)

![a closed lasso: the dotted gesture path, and the objects it caught](os-lasso.png)

The window had window and crossing boxes and no freehand selection. It has both now, and neither re-implements the hit
test: `cc_engine::lasso::lasso_hits` already does the geometry (a closed path is its "crossing" mode, an open one
delegates to `cc_cad_geom::pick::fence_hits`), so the window turns pointer positions into a path, decides *which*
gesture it saw, and hands it over through `Engine::lasso`.

The gesture is the mode: if the drag ends within 12 px of where it started it is a closed loop (an area), otherwise it
is an open path (a fence). Nothing has to be switched mid-drag, and it matches how people draw. `LASSOMODE` and the
status row's **Lasso** box are the same setting — the engine's own command and the window's toggle write one flag, as
`LWDISPLAY`/`LWT` already do. The window starts on the rectangle rather than the engine's default lasso, because a CAD
window in these parts boxes by default; `LASSOMODE 1` switches it.

Two things came out of writing the tests. The first is a bug in my own code: `lasso_select` required three points for
**both** gestures, which silently threw away every fence (a fence is two points, one segment) — the fence test caught
it. The second is a correction to an assumption: I had written that "a fence should catch fewer objects than the area
it spans", and measured it is the other way round — the diagonal fence across the plan catches **24** and the central
area encloses **18**, because the plan's walls run along the edges the diagonal cuts. The test now asserts what is true
(the two select *different* sets, and the fence cuts at least a dozen walls) instead of what I guessed.

The path is drawn **dotted**, not solid: selected objects are solid accent lines, and a solid path in the same colour
was indistinguishable from the selection it had just made — visible in the first screenshot, where gesture and result
blurred into one polygon. Dots every ~3 px along each segment.

### It has to work on a 640x480 screen (SER131)

![a 640x480 window on SerenityOS's 1024x768 desktop](os-640.png)

SerenityOS's audience runs this on 4:3 panels and less, so the chrome is now measured at the sizes that matter rather
than only at 1024x768. Rendering the window at 800x600 and 640x480 found three collisions that 1024x768 hides:

- the ten menu titles ran into the project title on the right (`Settings Help` printed over `CadCraft — 2D drafting`);
- the `OSNAP all` well ran into the version at the right of the status row;
- the left dock was split evenly with the right one, so `Sheet set` clipped.

The rules now: the menu titles use **4 px** of padding instead of 8 below 900 px wide, and the project title is drawn
only when it fits after the last menu (`title_shown`) — it is the first thing the bar gives up. The docks keep their
*contents'* width (178 px for the three tabs and a layer row, 148 px for the properties table since its widest label
became "Weight") and the drawing gets everything else. The status row drops any control that would run into the
version, and the version itself when the row is already full — at 640 px `OSNAP all` goes, at 800 it stays.

One measured surprise: at 640 px the title is dropped on the host and **shown on the target**, because text width comes
from the bitmap face on the host and from the OS font on the target. The rule is the same either way — draw it only
when it fits — which is why the test asserts that consistency rather than a fixed decision.

The screenshot is the real thing, not a host render: a 640x480 window inside the 1024x768 desktop, with the system's
own title bar. `--size WxH` is what sizes it.

### The window uses SerenityOS's own sizes, and its toolbar has icons (SER130)

![the Draw tab's toolbar: 16x16 icons in 24x24 buttons, and the status row naming the one under the pointer](os-toolbar.png)

The chrome was measured against Richard's mockup, which is a *text* toolbar. You asked for the platform's sizes instead,
so the numbers now come from the system's own sources:

| What | SerenityOS says | This window |
|---|---|---|
| toolbar button | `GUI::Toolbar`: **24×24**, `int m_button_size { 24 }` (`Toolbar.h:57`) | 24×24, 2 px apart, band 28 |
| toolbar icon | `Base/res/icons/16x16/*.png` | 16×16, drawn in code |
| status bar | `Statusbar::Statusbar`: `set_fixed_height(18)` (`Statusbar.cpp:23`) | 18 |
| tab bar | `TabWidget::bar_height()` = **22** (`TabWidget.h:33`) | 22 (unchanged) |
| button | `GUI::Button`: at least **22** high (`Button.cpp:279`) | command row 26 |
| menu bar | font-derived, no constant | 22 |

The icons are **drawn, not shipped** — the repository's rule is that art is generated in code where it can be, and the
browser build does exactly that on a 20×20 grid (`ui-egui/src/ribbon.rs`, `paint_icon`). This is a 16×16 grid
(`crates/serenity-gui/src/icons.rs`) with a small `Pen` (`at`, `line`, `polyline`, `closed`, `rect`, `fill_rect`,
`circle`, `dot`, `arc`) and 22 drawings — the tools of the five ribbon tabs. A test holds every button of every tab
against that list, so a tool cannot be added without an icon, and another checks that no icon paints outside its 16×16
box: an icon spilling over its button is the same class of bug as a line painting over the chrome.

Icon-only buttons would have lost the labels, so the status row carries them: a pointer over a button shows `Line (L)`
in the place the coordinates occupy. On the target the pointer moves by itself, which clears that, so `--hover-tool`
pins it for a screenshot.

The band heights changed with the sizes, so screenshots taken before this commit have the text toolbar and taller
bands; the behaviour in them is unchanged.

### Block attributes are editable in Properties (SER129)

![a block insert's attributes in Properties](os-attrs.png)

A block's attribute values live in the insert (`Insert::attrs`: tag → value). The engine has `ATTDEF` to define one but
no `ATTEDIT` command, so the browser build edits them in its Properties panel — and that is what this window now does too:
select an insert and the panel lists its block and one editable row per attribute, the row named after the tag. Typing a
new value and pressing Enter is one `Doc::change("ATTEDIT", …)`, so one undo step — the test sets `TAG1` and checks that
`UNDO` puts `OLD` back.

The row's key has to be a `&'static str` in this panel, and a tag is data, so the key is the *kind* of edit (`"attr"`)
and the tag is read back off the row's label. That is the one trick in the implementation, and it is written down at
both ends.

The screenshot also paid for two layout fixes. The value column used to start at half the dock, so `LINEWEIGHT` ran
straight into `BYLAYER` — the face draws about 25 % wider than `text_width` measures it, which is why widening the gap
by the measured amount was not enough. The column now starts after the widest label, and the row is called **Weight**
in this window (the label column is half of a 190 px dock; the engine's own catalogue still says "Lineweight").

### The layers table sets flags, not just on and off (SER125)

![a layer row's four cells: plot, lock, freeze, on](os-layerflags.png)

Each row in the Layers dock now ends in four cells — plot, lock, freeze, on — filled when the flag is set. A click is
one `Doc::set_layer` call with that one key, so it is its own undo step, and the engine sees exactly the table the
panel draws: a locked layer stops being pickable, a frozen one stops being drawn (its row dims), and a layer with plot
off is left out of the plot. The flags were always in the model (`Layer { on, frozen, locked, plot }`); what was
missing was a way to reach them without the engine's pick-first `LAYFRZ`/`LAYLCK` commands.

The same four cells are drawn by the bare viewer's floating layer panel (`--no-chrome --panel`), with their letters,
which is where that view can afford the space.

`--layer-flag WALLS:locked` sets a flag from the command line (it toggles, like the click does), which is how the
screenshot shows three different states at once without a pointer.

### Nothing is thrown away: New, Open and the unsaved-work question (SER123)

![File > New asking about unsaved changes](os-new.png)

File > New had been honest about being missing, and the reason was real: a New that cannot tell whether the drawing is
unsaved is a data-loss bug. The document already answers that question — `Doc::dirty()`, cleared by `mark_saved()`,
which the save path calls — so the window can ask only when there is something to lose:

* **clean drawing → no question.** A new drawing, an empty display cache, the selection and the log cleared, and no
  file attached (so the first Ctrl+S asks where to write).
* **dirty drawing → one question**: `out.dxf has unsaved changes. / Save them before going on?` with Save, Discard and
  Cancel. **Cancel is the default**, so both Enter and Esc take the answer that cannot lose work; Discard is the only
  route through.
* **Save** writes the drawing (asking for a path when it has none) and only then goes on: if the save dialog was
  cancelled or the write failed, the drawing stays open with the reason in the strip.

Ctrl+O and File > Open go through the same question, because an Open replaces the drawing just as a New does. The
question itself is a reusable dialog (`chrome::AskDialog`), which is what the close-a-tab question will need when the
window holds several drawings.

### Finding objects: Quick select and Find (SER121)

![the Quick select dialog](os-qselect.png)

`QSELECT` opens the form the egui frontend has (its `qsdlg.rs`): the drawing's types with their counts, the properties
of the chosen type, the operator, and a value. Two switches go beyond the command line — Exclude, and Append to the
selection the dialog opened on — and the count under the rows is the rule's own result, recomputed on every click
(`18 of 43` here: every object on layer `FURN`, out of the drawing's 43 editable objects).

The `18` is checked on both sides: `--dump` writes every object and its layer, and the host's dump and the target's
are identical (see "what still does not hold together", where an earlier reading of `19` is withdrawn).

The dialog does not re-implement the rule: it builds `cc_engine::cmd::qselect::Spec` and calls
`quick_select` over the same editable pool the command uses, so the count, the selection and a typed `QSELECT` line
cannot disagree; a test drives the rows by clicking them (type → Line, property → Layer, value → WALLS) and holds the
result against the engine's own filter.

![Find and replace with its hits](os-find.png)

`FIND` opens the same file's other dialog: what to find, what to replace with, case/whole-word/wildcards, and which of
text, attribute values and dimension text to search. `Select found` selects the objects, `Replace all` rewrites them —
through `Doc::change`, so the whole replacement is one undo step. `--find-text E` seeds the field for the screenshot.

The one-line version of what made this possible: the engine already had the whole model (`Spec`, `FindSpec`,
`quick_select`, `find_matches`, `apply_matches`, `values_of`, `props_for`, `typed_value`) and a `Host` hook each
(`quick_select()`, `find_dialog()`), which the window simply returned `false` from — so a typed `QSELECT` fell back to
four command-line questions. The same hook set has `plot()`, also unclaimed: typing `PLOT` printed "plotting needs the
app" while the Plot dialog sat one menu away.

## Installing it without a compiler

The release is precompiled: a tarball for x86_64-serenity that a person installs into an image without a SerenityOS
source tree, a compiler or a rebuild. SerenityOS has no installer wizard and no package manager that installs (its
`Ports/` are a developer build system, and `/bin/PackageManager` only reports what that database says), so the package is
a tarball plus a host-side writer for the disk image, and the same tarball has an `install.sh` for a running system as
root. Both record the install as a `manual CadCraft <version>` line in `/usr/Ports/installed.db`, which is the line
`PackageManager -l` prints. The external Serenity port generated with the
release installs the same prebuilt tarball for port development; it does not compile.

```sh
packaging/serenity/install-into-image.sh --image ~/serenity/disk.ext2 \
    --tarball cadcraft-serenity-<version>-x86_64-serenity.tar.gz
```

That is the normal path because a running SerenityOS mounts `/bin` read-only; the package's own `install.sh` fills a
staged or otherwise writable root (`./install.sh --root DIR`), and its behaviour under SerenityOS's own Shell is
checked: run it as `./install.sh` or `/bin/sh install.sh`, never `sh install.sh` (the default Shell aliases `sh` to
`Shell`, whose dialect has no `case`).

Installed through the external port, `./package.sh uninstall` removes the files and the database line again; both
installers write that line, and `PackageManager -l` (run as root) lists it.

The full story, including why a wizard is not the OS's shape and how the artifact is built, is in
[packaging/README.md](../../packaging/README.md) and [packaging/serenity/README.md](../../packaging/serenity/README.md).
The installed app, launched from the Start menu after installing the release into an otherwise stock image:

![CadCraft launched from the Start menu after installing the release tarball](os-installed.png)

## The whole test suite runs on the port (SER157)

The suites the host runs are also built for `x86_64-unknown-serenity` and run **inside** SerenityOS, from one command:

```sh
ports/serenity/run-tests.sh              # build the suites, make an image with them, boot, run, read the logs back
ports/serenity/run-tests.sh --no-build   # the binaries from the last build
ports/serenity/run-tests.sh --gui-only | --app-only
```

It builds with `cargo +serenity-std-cadcraft test --no-run` (this port's toolchain alias; the same harness, `-Zbuild-std=std,panic_abort,test`), copies the
two binaries into a 2 GB image, boots it with `e2e.py`, types the runner into the session's terminal, and reads the
suite logs back from the image's disk with `debugfs`. The result, in the guest:

![both suites: 73 + 115 tests, 0 failed, inside SerenityOS](os-tests.png)

`cc-serenity-gui` 73/73 and `cadcraft-serenity` 115/115 - the same 188 tests the host runs, on the real OS, in 0.5 s and
3.0 s. Five things had to be true first, and each is a fact about running code here rather than about the tests:

* **Fixtures are embedded.** The app's tests read `sample/plan.dxf`, the loader fixtures and the launcher icons from the
  checkout through `env!("CARGO_MANIFEST_DIR")`, which names a host path that does not exist on SerenityOS. They are
  `include_bytes!`d now and materialised in the temp directory when a test needs a *path*
  (`apps/cadcraft-serenity/src/fixtures.rs`); the loaders still run on real files, byte for byte the repository's.
* **Two pixel tests ask for the bitmap face.** On the target, text is *recorded* for the window's painter by default
  (`text::records_runs()`), so a test that asserts the raster drew glyphs gets an empty frame. They turn recording off
  for the frame and put it back (`raster::tests::rotated_text_climbs_…`, `tests::an_empty_scene_paints_…`).
* **`--nocapture`, and one suite per process.** With `panic = abort`, libtest cannot catch a failing assertion, and its
  output capture is never printed - the log would end at the test's name. `--nocapture` writes the panic to the log;
  the harness still stops at the first failure, which is why the runner says where it stopped.
* **`CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=false`.** libtest names each test thread after the test; SerenityOS's libc caps
  a thread name at 64 bytes, exactly 13 of the test names are longer, and std's `set_name` only truncates on Linux - so
  its `debug_assert_eq!` aborted the harness before those tests ran.
* **No LibGUI dialogs without a window.** Five paths opened a real file picker on the target - Open, Save as, the
  drawing picker (`SER145`), the picture picker (`SER146`) and `PUBLISH`'s blob sink. In a test binary there is no
  `GUI::Application`, so the picker reached `Gfx::FontDatabase::default_font()`, which VERIFYs when no default face is
  set: `VERIFICATION FAILED: !s_default_font_query.is_empty()`, SIGILL, no message. They check `gui_ready()` first now,
  answer the engine as the host build does, and say so in the log.

## The next things

The order is a comparison against the egui frontend, feature by feature, not a wish list:

Nothing on the list. The survey's gaps are closed: the palette, Quick select and Find, several drawings with a
guard on closing, split screen, the layers table with rename and delete, blocks insert/attributes, the plot dialog's
areas, paper, orientation and scale, freehand selection, the launcher entry, the app icon and pictures (SER146). What is
left is not a ported feature but what the engine itself does not have - `MLEADEREDIT`/`QLEADER` were never commands
(SER142), and the tests pin that rather than pretending otherwise - plus the two limits the picture work states plainly:
a drawing's referenced image files are not searched for on disk (`IMAGE` asks, one file at a time), and `--attach-picture`
is a screenshot hook rather than a UI a person would use (in the window, `IMAGEATTACH` and the Annotate tab are).

Two places where this port is already ahead of the browser build, so they are not on the list: grips really drag here
(egui paints them and edits through `STRETCH`/`MOVE`), and TRIM/EXTEND previews already re-run the geometry per cursor
move through the engine's preview channel.
