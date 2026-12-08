# SerenityOS port — status note

A one-page handoff for whoever picks the port up next (Richard). Everything below was run on this tree, not estimated.

Last reviewed 2026-12-06, at SER247 · branch `serenity-port` (the re-sliced branch: 12 area commits, with the review
passes recorded in `ROADMAP.md`).

## Where the port is

CadCraft's **drafting surface** runs on SerenityOS as one native `LibGUI` window: the engine, the CPU raster and the
chrome are all this repository's Rust, and `std` is built for `x86_64-unknown-serenity` from this tree.

- **Feature state: at the 0.12.1 forward-port's target.** All ten slices of [`docs/forward-port-0.12.1.md`](../../docs/forward-port-0.12.1.md)
  (S1–S10) are in with ported tests, and the plan's status line says so. What is left is the *documented* tail in
  [`docs/gaps.md`](../../docs/gaps.md) — named records and reference surfaces, not slices.
- **The window**: the classic workspace by default (text menu bar, docked tool rows), the ribbon one setting away,
  both docks, the Start drawing panel on a bare launch, the plot dialog, Help, Quick select, Find, Settings, several
  drawings in tabs, split-screen viewports, the block editor, layer states/filters, parametric blocks, the "I'm new…"
  tour. The catalogue with a screenshot each is in [`README.md`](README.md) (`## Rung 2: the window`).
- **Two frontends.** The CadCraft-only window above, and `cadcraft-egui` (the egui interface with all eight apps,
  2D and 3D) in a `LibGUI` window on software OpenGL — Mesa `llvmpipe`/`softpipe` through `libOSMesa`. That second
  one arrived with the merge (`fa461f9a` and after); its record is [`RELEASE.md`](RELEASE.md),
  [`softgl/README.md`](softgl/README.md) and `softgl/build.sh`, and the package carries it when built
  (`EGUI=require` for a release).
- **Version 0.12.1** on the status row and in About, from one source (`Cargo.toml`).

## Evidence

| What | Result | When / where |
|---|---|---|
| Both suites, inside the guest | `cc-serenity-gui` **75/75**, `cadcraft-serenity` **117/117**, both exit 0 | **the `std` series as shipped** (SER247); `ports/serenity/run-tests.sh`, [os-tests.png](os-tests.png) |
| The app booted with no arguments | e2e **PASS** (6765 canvas pixels, frame not bare), chrome + Start drawing panel, row reads `CadCraft 0.12.1` | SER247, same session; `ports/serenity/e2e.py`, [os-start.png](os-start.png) |
| Host, changed crates | `cc-ui-egui --lib` 379 passed / 1 ignored; `cargo clippy --all-targets -- -D warnings` clean | before SER243 |
| The Jakt userland (`ENABLE_JAKT=ON`) | `Weather` 1 059 784 B and `hello-world` 121 520 B build, install to `Root/bin`, and are in a rebuilt image | SER249, `provision/make-jakt.sh` + `build-os.sh` |
| The `std` series on the host | `cargo test --workspace --locked` **1597 passed, 0 failed**; `fmt` clean; thirteen target crates build | 2026-12-06 (SER243–SER246) |

The guest rows are the run *after* the whole `std` series: the suites and the window binary were built from this tree
for `x86_64-unknown-serenity`, the image was rebuilt, and both screenshots above are from those boots. The window was
installed the way a user gets it (`packaging/serenity/package.sh` then `install-into-image.sh`) rather than run from
the build directory. Both boots used `Build/x86_64clang/Kernel/Kernel` (the build tree's own linked kernel;
`SERENITY_KERNEL=` overrides).

On a machine that has never built the port, `ports/serenity/provision/check.sh` is the first command: it lists every
piece the scripts assume (toolchain, OS checkout, host clang, sysroot, the five C++ artefacts, the kernel) and the
script that creates each.

## Building and running it (two traps first)

```sh
ports/serenity/run-tests.sh            # build both suites for the target, boot, run them, read the logs back
ports/serenity/build-gui.sh            # the window binary (add `check` for the load-time symbol closure)
packaging/serenity/package.sh          # a tarball + sha256 a person installs without a compiler
packaging/serenity/install-into-image.sh --image disk.ext2 --tarball dist/…
ports/serenity/e2e.py --disk disk.ext2 --kernel …/Kernel/Kernel --shot out.png
```

1. **The toolchain is pinched, not borrowed.** The port needs rustc **1.101.0-nightly** with its `rust-src`, and the
   machine's shared `serenity-std` rustup alias belongs to whoever upgraded last — it was moved to 1.102.0-nightly by
   another Serenity port on 2026-12-06, after which `core` stops compiling and `std` asks for `pthread_getattr_np`,
   which Serenity's LibC does not have. `run-tests.sh` and `build-gui.sh` therefore resolve the port's own alias first
   (`serenity-std-cadcraft` → `serenity-std-101` → the shared one), and `TOOLCHAIN=` overrides. On a fresh machine,
   run `ports/serenity/provision/toolchain/make-toolchain.sh` to make the alias (and
   `ports/serenity/provision/check.sh` to see what else is missing); [`RUST-STD.md`](RUST-STD.md) explains it.
2. **A rustc crash can poison `target/`.** A SIGSEGV mid-codegen can leave a corrupt `.rlib` that cargo keeps as fresh;
   every later link then fails with `rust-lld: sh_addralign is not a power of 2`. Delete that crate's archive (or
   `cargo clean -p <crate>`) before reading the next error. `AGENTS.md` §11 has the detection recipe and why it is not
   a code error.

The SerenityOS side (kernel, `Root/`, the C++ runtime the shim links against) is described in
[`ENVIRONMENT.md`](ENVIRONMENT.md) and [`CXX-RUNTIME.md`](CXX-RUNTIME.md); the host box here has
`~/cadcraft-port/serenity` built already.

## What is left, in the order I would take it

1. **S5b's carriage** — `FX.240` handles for the known entity types, and the `CCDIMX` record (`assoc`/`tp`/`brk`/
   `jogf`/`insp`) through DXF and DWG. Everything else in S5 travels.
2. **Records that do not travel yet** — `PLOTSETTINGS` objects / layout groups, the plot-style **writer** and the
   manager's Import (the readers are done, with real `.ctb`/`.stb` fixtures), `dxf-cbor.js` as a Save-as choice.
3. **Reference surfaces deliberately not ported** — `app/tour.js` (a different, six-step first-drawing toast from the
   "I'm new…" tour that S8c ported), `refChoices` menus, `PBEXPORT`, `blockmatch`'s plan/suggest helpers, GIS datum
   math (a small fixed CRS table; differing source/target refused). The 0.12 electrical add-on suite is its own
   project by the plan, not a slice.
4. **Serenity-specific tail** — the classic bar has no counterpart for ribbon-only surfaces (`layers.*` panel commands,
   the 3D tab); tear-off floats are not persisted.
5. **The desktop's visual pass** — `cc-ui-egui` has no GUI harness (`egui_kittest` snapshots are not set up), so the
   egui window is feature-complete by code and unverified by eye. The Serenity screenshot loop is the honest way to
   look at shared UI work today.

## How it is put together (the short version)

The port does not wait for an upstream SerenityOS target: `ports/serenity/targets/` holds the JSON spec, `-Zbuild-std`
compiles `std` for it from the tree, and `crates/serenity-gui` is the frontend — a CPU raster (`raster.rs`,
`chrome.rs`, `text.rs`, `icons.rs`) plus a C ABI (`ffi.rs`) to the LibGUI shim in `ports/serenity/gui-shim/`, which
blits the frame and draws the recorded text runs in the system font. `apps/cadcraft-serenity` is the binary: the
engine's `Session`, a display list, and the same `--shot` path on a host for screenshots and tests.

ABI facts that differ from Linux, pinned by tests and worth knowing before touching the shim: `O_RDONLY` is **1**, not
0; `mode_t` is `u16`; errno is SerenityOS's own sequence (`EDEADLK` = 68); `struct stat` puts `st_rdev` before
`st_size`; `dirent.d_name` starts at offset 19. Linking with the host linker produces a Linux binary that runs and gets
the ABI wrong, so the target spec names the cross linker to make that fail loudly.

History, rung by rung: [`README.md`](README.md) and the `ROADMAP.md` progress log.
