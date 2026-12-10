# CadCraft in Rust: one page

Stage: M5 done (speed debt, the m3d 3D kernel); the M7/M8 engines done ahead of plan (cc-ifc, cc-manifold booleans,
cc-skp, all at parity); M6 ModelCraft in progress (3D viewport live at https://rust.getcadcraft.com/?demo3d, unlisted).
Plan: [docs/roadmap.md](docs/roadmap.md).

## Headline numbers

**DWG reading (cc-dwg, `crates/io-dwg`) vs the CadCraft 0.5 JavaScript `readDwg`** — 2026-10-16, `tools/fork-parity`
`bench.mjs` (warm, best of 5, engine call on in-memory bytes, same machine; shared 8-core VM under load ~4.5, so
medians are noisy). Parity = whole-model JSON against the JS reference (kit tolerance abs 1e-9 / rel 1e-12).

| File | Version | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | Parity |
|---|---|---:|---:|---:|---:|---|
| example-2007.dwg | AC1015 (R2000) | 0.64 | 18.7 | 7.21 | 2.60× | same |
| blocks-and-tables-imperial.dwg | AC1015 (R2000) | 0.63 | 68.2 | 16.3 | 4.18× | same |
| example-2010.dwg | AC1015 (R2000) | 0.63 | 32.0 | 7.69 | 4.16× | same |
| example-2000.dwg | AC1015 (R2000) | 0.55 | 41.9 | 12.4 | 3.39× | same |
| kitchen-equipment-r2000.dwg | AC1015 (R2000) | 0.55 | 52.4 | 17.6 | 2.97× | same |
| kitchen-equipment.dwg | AC1015 (R2000) | 0.55 | 62.2 | 24.0 | 2.59× | same |
| example-2010.dwg | AC1021 (R2007) | 0.43 | 29.3 | 8.45 | 3.46× | same |
| example-2007.dwg | AC1021 (R2007) | 0.43 | 27.1 | 9.19 | 2.95× | same |

Larger client drawings (outside the kit's corpus, not in any repo; `cadcraft-cli bench` vs `js-cli.mjs bench`, best of 5):
a 3.39 MB R2013 drawing (58,989 objects) 446 ms JS → 148 ms Rust (3.0×); a 1.66 MB floor plan 180 → 52.6 ms (3.4×).
Single-threaded Rust (`RAYON_NUM_THREADS=1`, what a web build without wasm threads gets): 249 ms and 30.6 ms (1.8–2×).

Parity: **78 / 78** corpus files match (all six versions AC1015–AC1032 + `_fixtures/objects`), plus every other DWG in
`testfiles` (13 `orig/`, 18 others incl. the client sets): 0 differing paths.

**2D viewer (M3)** — 2026-10-16. Compile step (BimCraft's `dwg-compile.js`) and DXF reader (`dxf-model.js`) at parity:
0 differences on 78 corpus DWGs, 19 client DWGs and 106 DXFs (compile output and DXF model). Compile vs JS: 3.4 MB
drawing 168 → 84 ms, 1.7 MB 32 → 22 ms.

| Measurement | Value |
|---|---|
| Web (Chromium, wasm, single thread, fat LTO + SIMD): read the sample (174 KB R2018), 6 runs | Rust 38–53 ms warm (first 119–254) vs 0.5 JS 46–90 ms warm (first 117–130) in the same browser |
| Web, M15.3 (2026-10-27, Chromium 130 headless, median of 5 fresh pages; machine under load ~50 on 32 threads): Carey 3.4 MB, first read in the page | before 1,835 ms, after **417 ms**, 0.5 JS `readDwg` 975 ms (0.53× → **2.3×**); 1.66 MB plan 376 → 189 vs 225 (0.6× → 1.2×); sample 174 KB 259 → 106 vs 158 (0.6× → 1.5×) |
| Web, M15.3: open → first frame (drop on the page → the frame showing it; JS = 0.5's open: worker read, importDwg, load, view) | Carey before 2,686 ms, after **717 ms**, JS 1,730 (0.64× → **2.4×**); 1.66 MB 845 → 495 vs 1,373 (1.6× → 2.8×); sample 273 → 336 vs 640 (1.9×); showcase house / asbuilt 245 / 193 → 285 / 219 vs 396 / 355 (1.4× / 1.6×; small files unchanged within the noise) |
| CPU side of a frame (egui + view + text layout), 3.4 MB drawing, 1600×1000 | 0.72 ms best, 0.95 ms median |
| Whole frame incl. software GPU (lavapipe) + readback, 3.4 MB drawing | 132 ms best (no hardware GPU on this server) |
| Kitchen sample, whole frame on lavapipe | 42 ms best |

**Drafting (M4)** — 2026-10-16. Parity against the frozen 0.5 JavaScript, no tolerance unless noted:

| Part | Harness (outside the repo) | Result |
|---|---|---|
| Doc + geometry (doc.js, geom.js, dims, walk, linetypes, hatch …) | `gdiff.mjs --exact` | 0 differences, ~18,000 cases per seed, seeds 1–10; doc ops 121/121 steps per seed |
| Command line + commands (LINE … TRIM, UNDO, ZOOM) | `kdiff.mjs` | 0 differences, 26 seeds, ~70,000 records |
| DWG writer (writeDwg) | `wdiff.mjs` | byte-identical 468/468 (78 files × 6 versions), 72/72 synthetic models |
| DWG import, DXF R12 read/write | `idiff.mjs` | 0 differences: 78 kit DWGs, 32 other DWGs, 110 DXFs |
| DWG save (saveDwg) 2000–2018, DXF 2000 | `idiff.mjs --save` | byte-identical, reports equal: 78/78 per version (+ other DWGs, DXFs, fixture, 15 dynamic-block variants) |

Timings (best of 5, single-threaded, same machine; JS = the 0.5 engine call in Node 24):

| File | Step | 0.5 JS (ms) | Rust (ms) | Speed-up |
|---|---|---:|---:|---:|
| kitchen-equipment.dwg (0.55 MB) | write DWG (AC1015) | 151 | 76 | 2.0× |
| 3.4 MB R2013 drawing | import (importDwg, after the read) | 350 | 179 | 2.0× |
| 3.4 MB R2013 drawing | save DWG 2018 | 856 | 592 | 1.45× (M5.1; was 1.4×) |
| 3.4 MB R2013 drawing | save DWG 2000 | 752 | 501 | 1.5× (M5.1; was 1.1×) |
| 3.4 MB R2013 drawing | save DXF 2000 | 453 | 357 | 1.26× (M5.1; was 0.7×) |

(M5.1 rows measured the same minute for both sides on a loaded machine; saves stay byte-identical on every file.)

Editing a big drawing (Rust only; the JS app has no comparable headless path): Edit on the 3.4 MB drawing = read +
import 406 ms, Doc load 325 ms; since M5.1 an edit walks only the objects it changed (display rebuild 127 → ~38 ms);
one LINE until the redrawn frame ~270 ms, most of it this server's software rasteriser.

**The 3D model kernel (M5, cc-m3d = ModelCraft's model.js)** — `mdiff.mjs --exact` (frozen JS `Model` vs `cadcraft-cli
m3d`, zero tolerance): 640/640 op records + 1,247/1,247 function cases per seed, seeds 1–10. Speed (best of 5):

| Case | 0.5 JS (ms) | Rust (ms) | Speed-up |
|---|---:|---:|---:|
| 2,000 push/pulls (100 boxes) | 2919 | 619 | 4.7× |
| 200×200 grid of lines | 8522 | 1020 | 8.4× |
| load of a 49,928-face model | 579 | 121 | 4.8× |
| 150 rectangles, 150 undos, 150 redos | 629 | 147 | 4.3× |

**Booleans (cc-manifold = Manifold 3.5.4 ported to Rust)** — identical output to the manifold-3d 3.5.4 wasm the JS uses
on 11,093 cases (9,990 random, 1,102 recorded from the IFC corpus, a 20k-triangle wall with 200 openings: same counts,
order, run ids, bit-equal floats); 1.80× the wasm natively in total, 1.59× compiled to wasm32.

**IFC (cc-ifc, `crates/io-ifc`)** — kit parity: ifc-step **118/118** (exact), ifc-geom **115/115** (booleans included).

| ifc-step | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | Parity |
|---|---:|---:|---:|---:|---|
| Molio_with_URIs.ifc | 70.52 | 1638 | 217 | 7.54× | same |
| IFC_Schependomlaan_geo.ifc | 47.00 | 1120 | 143 | 7.85× | same |
| Clinic_Structural.ifc | 18.18 | 419 | 67.1 | 6.24× | same |

| ifc-geom (with booleans on both sides) | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | Parity |
|---|---:|---:|---:|---:|---|
| Clinic_Structural.ifc | 18.18 | 1130 | 248 | 4.55× | same |
| Duplex_MEP_20110907.ifc | 17.04 | 800 | 101 | 7.93× | same |
| Clinic_Architectural.ifc | 12.40 | 615 | 95.1 | 6.47× | same |
| 1807_EP_AR_v18.ifc | 11.55 | 825 | 143 | 5.78× | same |
| AC20-Institute-Var-2.ifc | 10.43 | 284 | 80.1 | 3.54× | same |
| AC-20-Smiley-West-10-Bldg.ifc | 5.83 | 368 | 61.3 | 6.00× | same |

**SketchUp (cc-skp, `crates/io-skp`)** — kit parity **27/27** (canonical JSON byte-identical); 1,296 damaged copies give
the JS's output or error. Beats both cc-skp JS and OpenSKP (OpenSKP numbers from the 2026-10-15 measurement in
`docs/forks/README.md`; no build on this machine):

| File | Size (MB) | 0.5 JS (ms) | Rust (ms) | Speed-up | OpenSKP C++ (ms) |
|---|---:|---:|---:|---:|---:|
| coedge_orientation_regression | 5.25 | 284 | 37.4 | 7.6× | 630 |
| pimeta-v2-pcb (v6) | 2.06 | 52.7 | 8.05 | 6.6× | 47 |
| slot_boundary | 0.78 | 42.7 | 4.20 | 10.2× | 34 |
| gondola_v20 | 0.74 | 46.9 | 3.31 | 14.2× | 20 |
| CAD_furniture_set_large (31 MB, outside the corpus) | 31.2 | 942–1149 | 155–200 | ≈6× | — |

**ModelCraft interaction and formats (M6)** — `tdiff.mjs --exact`: 19 sections 1,281/1,281 records, seeds 1–10
4,708/4,708; `iodiff.mjs`: 801/801 byte-identical. Infer at 1,000 cursor positions on a 50k-face model 163 → 56 ms
(2.9×), pick 36 → 19 ms; export GLB 403 → 37 ms (10.9×), STL 506 → 33 ms (15×), import SKP 5.2 MB 2,508 → 428 ms
(5.9×), import OBJ 3.6 MB 1,194 → 220 ms.

**ModelCraft panels (M6.17)** — `mcuidiff.mjs` (10 inputs × 5 seeds × 80 panel actions): 4,000 / 4,000 status messages
and 4,076 / 4,076 saved files byte-identical with 0.5. `mcuidiff.mjs --bench` (best of 3, JS / Rust ms; this server
under load, so ±30 %): m3d-50k-faces open 1,603 / 1,299, panel edits 1,893 / 206 (9×), save 287 / 18 (16×), 3D-print
check 1,894 / 523 (3.6×); coedge_orientation_regression.skp (5.5 MB) open 13,217 / 6,091 (2.2×), edits 7,777 / 494
(16×), save 1,077 / 190 (5.7×), print check 40,000 / 9,589 (4.2×); pimeta.modelcraft open 97 / 322 (0.3×: the app also
builds the view's meshes and Tools, the JS timing is parse + load only), save 7.7 / 4.4, print check 7,091 / 1,497.
S.11 (2026-11-05, workstation): pimeta open 11.1 / 11.6 with the view's meshes (1.0×; parse + load 1.3×), capilla
4.6 / 1.8 (2.6×), the 50k-face model 104 / 58 (1.8×).

**3D viewport (M6 groundwork)** — `cadcraft-shot demo3d`: 1,002,264 triangles / 83,522 instances at x = 500 000,
y = 4 000 000 draw in 284–308 ms per orbit frame on this server's software rasteriser (no GPU here); the CPU side of an
orbit frame is one uniform write (instances uploaded once per scene).

## Progress log

- 2026-12-08 SER250: the pages after the merge. Richard merged the port (`c3e90d07`, PR #2 at `84315eb`) and put
eight commits on top of it: the software-OpenGL spike (`softgl/`, Mesa 25.0.7 llvmpipe/softpipe, `cadcraft-egui` in a
LibGUI window), `RELEASE.md` and `release.sh`, the PRO-cad1 ribbon work, and `f0a33d07`, which replaced the product's
libc fork with the published 0.2.191 plus a SerenityOS module **in the tree** (`ports/serenity/vendor/libc`,
`SERENITY.md`). Several of this port's pages still described the fork, so they now say what the tree does:
`provision/inputs.env` names `ports/serenity/vendor/libc` (nothing is fetched for the product's libc any more),
`provision/README.md`'s "two libc pins" became "the two libcs" with only the toolchain's pin remote, and `RUST-STD.md`'s
"what our fork is not" became the history of why that fork existed and what replaced it. `STATUS.md` gained the second
frontend (the egui window on libOSMesa), so the handoff note is not silently one frontend short. The two crates the
spike vendored never declared the port's target in their check-cfg, so a host build printed seven `unexpected cfg
condition value` warnings (the class fixed for getrandom in SER244): `ports/serenity/vendor/{libc,libloading}/Cargo.toml`
now allow `target_os = "serenity"`. Also recorded for whoever hits it: a host `cargo check` can panic with `invalid enum
variant tag while decoding `Edition`, expected 0..5, actual 111` after a rustc crash - that is a corrupt `.rmeta` under
`target/`, cured by deleting it (`cargo clean -p`, or `target/debug` wholesale), not a source error. Verified:
`cargo check --workspace` clean after that clean, and `ports/serenity/build.sh check` builds all thirteen target crates
for `x86_64-unknown-serenity` against the vendored libc; the seven check-cfg warnings are gone, and the only warnings
left in those builds are third-party (`getrandom`'s deprecated `libc::INT_MAX`, `wgpu-core`'s unfulfilled `expect`) or
upstream's unused dependencies in `cc-cad`/`cc-drawing`/`cc-io-dwg`.
- 2026-12-07 SER249: Jakt is part of the distribution, so it is provisioned rather than disabled. This checkout
writes five userland files in Jakt (`Weather`'s four and `hello-world`), and `Meta/CMake/jakt.cmake` does not fail
without the compiler - it forces `ENABLE_JAKT` off, and the image is built without them. This machine's image had been
built that way (`ENABLE_JAKT:BOOL=OFF`), which is how the review's point landed. The causes were all in the
system-LLVM substitution: (1) the jakt C++ interop probe compiles `<new>` through `${TOOLCHAIN_PATH}/clang++`, which
on this host was a symlink to LLVM's driver, and outside `CMAKE_CXX_FLAGS` it saw neither the patched libc++ headers
nor `-D__serenity__` ("No thread API") - and the probe's error text, newlines included, ended up inside the generated
ninja command and broke build.ninja; (2) the driver wrappers carried no `--sysroot`, so a target compile fell through
to the host's `/usr/include` (glibc's `bits/floatn.h`); (3) jakt's generated objects and support libraries were
compiled without PIC; (4) jakt-created executables do not go through `serenity_bin`, so clang handed their link to g++
(`__libc_start_main`). Fixes: `serenity-host.sh` writes both compiler names as wrappers carrying `--target`,
`-D__serenity__=1`, `-fPIC`, `--sysroot` and the patched headers; `provision/make-jakt.sh` runs the tree's own
`Toolchain/BuildJakt.sh` (pinned Jakt commit) with the toolchain's bin on PATH and a same-inode `install` shim
(`provision/bin/install`) for the sysroot's symlinked headers, and checks the target `libjakt_{main,runtime}_*.a`; 
`build-os.sh` passes `-DENABLE_JAKT=ON` and exits 3 if the cache still says OFF; `patch-serenity.sh` gained a seventh
edit giving jakt-created executables the same start files and runtimes as `serenity_bin`. Verified: reconfigure reports
`ENABLE_JAKT=ON`, jakt builds its target runtime, `Weather` (1 059 784 bytes) and `hello-world` (121 520) build, install
to `Root/bin`, and appear in a freshly built image (`/bin/Weather`, `/bin/hello-world`); `provision/check.sh` is green.
- 2026-12-07 SER248: the environment the scripts assume, shipped as scripts. A review of the PR listed every input
that existed only on this machine: the patched Rust toolchain (`RUST-STD.md` said to make the alias and gave no
steps), the SerenityOS commit (unpinned), the hand-made host clang tree, the LibGfx painter patch (applied by hand,
no script), the libc++ headers with a hand edit to `__config`, `libc++abi.a` (a cmake recipe in prose),
compiler-rt builtins (no recipe), `unwind.o`, the gcc wrapper, and the kernel. `ports/serenity/provision/` answers
each: `inputs.env` pins every version (`nightly-2026-11-07`, whose rustc is `1.101.0-nightly c980177d8` dated
2026-11-06; std's libc `ADKaster/rust-libc` @ `29368b4`; the product's `erkinalp/rust-libc` @ `6f50cb95`;
SerenityOS `e70c5343`; LLVM 21.1.8), `check.sh` names each piece and the script that creates it, and the scripts
do the work: `toolchain/make-toolchain.sh` (stock nightly + `toolchain/library.patch`, the exact 27-file delta -
extracted by diffing the install against a pristine nightly and verified by re-applying it and matching),
`serenity-host.sh` (the LLVM-21 toolchain directory: 140 tool links + the two driver wrappers),
`patch-serenity.sh` (now all six OS edits, the painter patch included, idempotent), `cxx/make-cxx-runtime.sh`
(libc++ headers + `cxx/__config.patch`, compiler-rt builtins, libc++abi, `unwind.o`, the linker wrapper), and the
existing `build-os.sh`/`make-image.sh` for kernel and image. Two machine paths died with it: the toolchain patch
pinned std's libc to `path = "…/libc-main"` and now pins the public rev, and `link/x86_64-serenity-gcc` no longer
hardcodes `$HOME`. Verified by running the scripts, not by reading them: `make-cxx-runtime.sh` built all five
artefacts in a scratch tree, `make-toolchain.sh` built an independent second toolchain from the patch (same rustc
version, patched library), `serenity-host.sh` reproduced the 140-link + 2-wrapper directory, and `check.sh` reports
the machine provisioned. Also corrected: STATUS claimed the build tree has no linked `Kernel`; it does
(`Build/x86_64clang/Kernel/Kernel`, byte-identical to the copy the gate booted), and `run-tests.sh` finds it by
default.
- 2026-12-06 SER247: the in-guest gate is green on the `std` tree - the run that could not be made all day. Both suites
were built from this tree for `x86_64-unknown-serenity`, the image was rebuilt, booted, and the logs read back:
`cc-serenity-gui` **75/75**, `cadcraft-serenity` **117/117**, both exit 0 ([os-tests.png](ports/serenity/os-tests.png)).
Matching the pre-SER243 numbers is the point: the series changed the build (std, `thread_local!`, std collections) and
not the behaviour. The window was then built, packaged and installed the way a user gets it (`package.sh`,
`install-into-image.sh` into a copy of a system image), booted with no arguments, and screenshotted: e2e **PASS**, 6765
canvas pixels, the frame not a bare desktop, chrome + both docks + the *Start drawing* panel, and `CadCraft 0.12.1` in
the status row ([os-start.png](ports/serenity/os-start.png)). Two environment fixes were needed first, neither in the
code: `/tmp` is a 31 GB tmpfs that holds `target/` through a symlink and had filled to 100 % (cleared by deleting build
artifacts; the "No space left on device" and a share of the random rustc crashes). Both boots used the build tree's own
`Build/x86_64clang/Kernel/Kernel`, which turned out to be there — an earlier listing had been cut off, and the copy
staged for the boot was byte-identical to it. Cost on this box: the suites' build took two attempts
(a SIGSEGV in `cc-io-cad` for the target), the window's ten (an ICE or SIGSEGV in a different *host* crate each time,
because freeing the tmpfs had deleted the host artifacts the pinned toolchain had to rebuild). Host-side evidence from
the same tree stands: `cargo test --workspace --locked` 1597 passed, 0 failed; `fmt` clean; thirteen target crates build.
- 2026-12-06 SER246: `hashbrown` is gone, and the collections are upstream's again. The port had swapped
`std::collections` for `hashbrown` when the target had no `std` (hashbrown works in `core`+`alloc`); with `std` built
for the target that reason was void, and the dependency was the port's, not upstream's - `crates/cad/src/omap.rs` and
`cc-io-dwg`'s GUID seeder use `std::collections::HashMap` and `std::collections::hash_map::RandomState` upstream, and
now do here again (`omap.rs` is byte-identical to upstream's, allow and all). 92 `.rs` files, 14 manifests and 14 lock
edges; the workspace's own hashers (`cc_m3d::omap::{Fx, IdHasher}`, Fibonacci/Fx mixing for ids that are never
attacker-chosen) are untouched. Restoring std restores the default hasher too: SipHash, randomly keyed, for the maps
keyed by names read from files - `hashbrown`'s foldhash is faster but not collision-resistant, so a crafted drawing
could flood a table. This was a type change, not an optimisation: Rust's nominal typing meant all 92 files had to move
together (no per-call conversions, because the types are upstream's again rather than adapted to it), and SipHash does
more work per lookup than foldhash - no benchmark was possible on this machine (the CLI's `bench` paths do not build
here), so the change is justified by the smaller diff and the DoS resistance, not by a measured win. Verified:
`cargo check --workspace` clean; `cargo test --workspace --locked` 1597 passed, 0 failed; `cargo fmt --check` clean;
the thirteen crates of `verify.sh`'s target set build for `x86_64-unknown-serenity`.
- 2026-12-06 SER245: the `std`-era shims are gone, and what is left is only the parallelism. Four
`cfg(target_os = "serenity")` statics stood in for `thread_local!` (`cc-lang`'s `PINNED_ATOMIC`, `cc-m3d`'s
`PLAIN_TRIS` and `UID_N`, `cc-io-dwg`'s `LOST`), `cc-io-dwg`'s phase lines went out through `cc_platform::eprint`
instead of `eprintln!`, and `cc-part`'s two `Rc`-holding caches were switched off - all workarounds for a target
without `std`. `cc-part`'s `i18n` `HOST` had already become a plain `thread_local!` on every target in SER243, which
is the proof that the mechanism works there, so each site now has one implementation like the host and the caches are
on (a memo: same results, less work). Kept, because they are about parallelism rather than a missing feature: the
Rayon gates (`cc-cad-geom`'s walks, `cc-io-dwg`'s decode, `cc-io-skp`'s joins, `cc-io-cad`'s page deflate,
`cc-engine`'s publish) and `cc-io-dwg`'s inline record free, since the target is still single-threaded and its thread
layer is not exercised. The same sweep found more of that residue: five crates still named `cc-geom`, which the port
added only for `FloatExt` (`cc-m3d`, `cc-manifold`, `cc-part`, `cc-takeoff`, `cc-io-m3d`) - gone; and `cc-cad-geom`'s
`WALK_PAR_MIN` and `par_map_mut`'s `parallel` are dead on the target because the Rayon branch is gated off there -
one `cfg`, one `cfg_attr`. Seven unused internal dependencies predate the port and are left alone (`cc-drawing`'s
`cc-geom`, `cc-engine`'s `cc-tools`, `cc-io-dwg`'s `cc-geom`, `cc-io-m3d`'s `cc-lang`, `cc-m3d-tools`' `cc-lang`,
`cc-render`'s and `cc-tools`' `cc-geom`), as are four that upstream's own manifests carry and the pinned cargo flags
on a target build (`cc-cad`'s `serde`, `cc-drawing`'s `cc-geom`/`serde_json`, `cc-io-dwg`'s `thiserror`): that is the
maintainer's call, not the port's. Verified: host `cargo check` clean; suites green (44 tests over `cc-lang`, `cc-m3d`,
`cc-part`; 43 over `cc-io-dwg`; 163 over `cc-m3d`, `cc-io-m3d`, `cc-manifold`, `cc-takeoff`, `cc-part` after the
dependency pruning); `cargo fmt --check` clean; and all thirteen crates of `verify.sh`'s target set build for
`x86_64-unknown-serenity`, leaving no warning from port code (the toolchain here SIGSEGVs at random, so each check
that passed did so on a retry).
- 2026-12-06 SER244: the review pass over the migration. Sweeping the tree for claims SER243 made false found ten code
comments and four manifest comments still asserting that SerenityOS has no `std` (or that a shim existed only for
that reason: `cc-lang`'s `PINNED_ATOMIC`, `cc-m3d`'s `PLAIN_TRIS`/`UID_N`, `cc-io-dwg`'s `LOST` and phase lines,
`cc-part`'s `i18n` `HOST` and the two disabled caches, `cc-platform`'s and `serenity-sys`'s module docs, the `no_std`
smoke probe's header), plus the README's `once_cell`/`spin` and SMP rows and four manifest rationales ("moved here by
the no-stdify pass", "on SerenityOS"). Each now states what the code does and why it is still acceptable, and names
the cleanup the migration unblocked instead of claiming a constraint that no longer holds. Also: `crates/part` emitted
two `unnecessary parentheses around closure body` warnings from the `once_cell` -> `OnceLock` swap
(`shapes_parts.rs`, `stdparts.rs`), now gone; and this entry corrects SER243's gate line, which credited the in-guest
numbers to a run that could not be repeated (they are the pre-migration run's). Verified after the edits: `cargo check`
clean on each touched crate (`cc-part` after a retry), `cargo test -p cc-part` green, `cargo fmt --check` clean. The
full-workspace check passed on an earlier attempt and then crashed four times running, a SIGSEGV in a different crate
each time, so the per-crate checks are what stands behind this entry.
- 2026-12-06 SER243: the `no_std` scaffolding is gone. `std` is what the port uses - the toolchain carries it and
`-Zbuild-std=std` builds it - so the pre-std apparatus had no consumer: 14 `#![cfg_attr(... no_std)]` attributes, 15
`__prelude` modules re-creating the `std` prelude, the 273 module imports that pulled them in, `cc_geom::FloatExt` over
`libm` for the `f64` methods `std` provides, and `no-stdify.py`. It was also half-rotted: five of the fourteen crates
called `std`'s inherent `f64` methods anyway, so the `core`+`alloc` path failed on them. Removed from the tree and
from the branch's history, so the port reads as one `std` codebase: 276 files, -834/+205 lines. `ports/serenity/build.sh`
now builds any crate for the target in the shipped configuration instead of `core`+`alloc`, `engine-smoke` is a `std`
staticlib, and the README's pre-std chapter is a short history. Verified after the change: `cargo check --workspace`
clean, `cargo fmt --check` clean, and the touched crates' host suites 189 passed. The in-guest gate could not be re-run
on this machine - `run-tests.sh` never got through its build in 12 attempts, a SIGSEGV in a different crate each time -
so its last green run (75/75, 117/117) predates SER243; PR #2 says the same.
Also fixed on the way: `cadcraft-cli` did not compile at all (its `PlotOpts` literal was missing the `style` field).
- 2026-12-06 SER242: the no_std story told as it is. Fourteen crates declare `no_std` for the target; what that
removes is the `std` prelude, not `std` itself. Measured: eight of them also build with `-Zbuild-std=core,alloc` alone
(cc-geom, cc-lang, cc-drawing, cc-m3d, cc-manifold, cc-takeoff, cc-io-m3d, cc-platform) and five (cc-cad, cc-cad-geom,
cc-part, cc-gcons, cc-io-dwg) still call `f64`'s `std`-provided methods - about 560 sites - which resolve only because
the window's build links `std`, so the core+alloc path failed on them. `ports/serenity/verify.sh` was still the pre-std
check and failed; it now checks the property that holds (those eight), builds the window in the shipped configuration and
runs the host suites, and says where the real gate lives (`run-tests.sh`, `e2e.py`). `build.sh`'s usage line and flags,
`no-stdify.py`'s header and the README's pre-std chapter and Rayon rows are corrected. `verify.sh`: PORT CHECK OK.
- 2026-12-06 SER241: the tree a stranger receives. Three files carried this machine into a published repo: `Cargo.toml`'s
`[patch.crates-io] libc` named one machine's directory (now the fork by rev,
`github.com/erkinalp/rust-libc` at 6f50cb95, so `Cargo.lock` pins it and a clone builds), and the two build scripts fell back to
`HOME` or else a hardcoded home directory (now `HOME` or a message that says to set `SERENITY_ROOT`). Removed from the tree and from
history: `ports/serenity/__pycache__/qmp_type.cpython-314.pyc`, the eleven `ports/serenity/reports/` build logs, and
`docs/progress.md` (the per-session transcript; `ROADMAP.md` keeps the short version). `.gitignore` now covers all three so they
cannot come back. Measured after: the app suite 117/117 on the host, the cross build against the published libc rev builds the
window binary, and a clone of the repo resolves and checks without any path from this machine.
- 2026-12-06 SER240: the port is handed over in a state someone else can pick up. `ports/serenity/build-gui.sh` still built with the shared `serenity-std` alias, so on a machine where another Serenity port has repointed it the first command in the README compiled against a std this port does not support - it now resolves `serenity-std-cadcraft` -> `serenity-std-101` -> the shared alias like `run-tests.sh` does, takes `TOOLCHAIN=`, and sets `CARGO_PROFILE_DEV_DEBUG=0` (without it the target rebuild drags the std build that crashes rustc here). Verified: `build-gui.sh` prints `toolchain serenity-std-cadcraft`, builds and reports the binary. `ports/serenity/STATUS.md` was rewritten from the rung-2 note to the current state: 0.12.1 parity, the two suites green in the guest (75/75, 117/117), what is left ranked (S5b's carriage, the records that do not travel, the unported reference surfaces, the classic bar's ribbon-only gap, the desktop's missing visual pass), the two build traps (the alias, the corrupt rlib) and the ABI facts worth knowing before touching the shim.
- 2026-12-06 SER239: the version a person sees is **0.12.1**, not the 0.8.2 the port started from. The workspace was still `0.0.1`, so the surfaces disagreed: the SerenityOS status row printed `CadCraft 0.8.2`, the desktop About printed the crate version on its name line and a hardcoded 0.12.1 on the edition line, and its report diagnostics said 0.0.1. `Cargo.toml` is now `0.12.1` and every surface reads `env!("CARGO_PKG_VERSION")` - one version, no second literal. Also the clippy gate's last warnings are cleared, which it needed before it could pass with `-D warnings`: two test-only items in the Serenity app (`serenity_lang`, `Session::presentation`) are silenced for exactly the non-test build, the classic tool-row test's unused index is `_`, and `cc-ui-egui`'s test modules no longer trip `field_reassign_with_default`, `bool_assert_comparison` or `items_after_test_module` (the tour's tests moved to the end of the file). Green: `cc-ui-egui --lib` 379/1 ignored, `cc-serenity-gui --lib` 75, `cadcraft-serenity` 117, clippy `-D warnings` clean on the changed crates, in-guest gate gui 75/75 + app 117/117, e2e PASS with `CadCraft 0.12.1` in the status row (ports/serenity/os-start.png).
- 2026-12-06 SER238: the app launched with **no drawing** now starts one, so the window comes up the way a person sees it - the chrome's bands (menu bar, tool rows, both docks, sheet tabs, command line, status row) round the canvas and the *Start drawing* panel. Before this, the no-argument path fell through to the demo viewer, which has no document and draws no bands at all (`lib.rs`: "the bare viewer keeps its own status strip"), so `e2e.py` launching `/bin/cadcraft-serenity` with no arguments screenshotted a *correct* build and it looked as if S8b had stopped painting the bands; the viewer is now `--demo`. One new test paints a fresh session and asserts the menu band (22 px) and the status band (18 px) are face-coloured, so a band that stops painting fails a test rather than a screenshot. Verified on the target: `/bin/cadcraft-serenity` with no arguments, e2e PASS, 6 765 canvas pixels (ports/serenity/os-start.png).
- 2026-12-06 SER235: the forward-port is complete and the in-guest gate is green (gui 75/75, app 116/116). The last real defect was target-only: S4b's automatic-break hook called `Box::new` with no `alloc` import in `crates/cad/src/dimassoc.rs`, which the host build never saw because std is linked there - the gate caught it once the machine let a build finish. All ten slices (S1-S10) are in, with CHANGELOG and About attribution.
- 2026-12-05 SER234: `run-tests.sh` takes the toolchain from `TOOLCHAIN` (default `serenity-std`), and the experiment it made possible rules the toolchain out: the stock `nightly-2026-11-07` is the same rustc (`1.101.0-nightly c980177d8`) with `rust-src`, and it dies in the same place — SIGSEGV compiling `core` under `-Zbuild-std`. The remaining suspect for the gate is the box's memory path under that workload, not the toolchain install.
- 2026-12-05 SER229/230/231: 0.12.1 S8c, the "I'm new…" guided tour. `crates/ui-egui/src/tour.rs` is the reference devshell's five-step `app-newhere.js` (Welcome, The eight apps, Settings, Help and information, You're set): the pure model (task picker and suggested app, 1-based progress, start/open/back/next/finish/skip/close, the Settings/About aside and resume, the 3.5 s one-time offer) writes S8a's one `Hidden::newhere` flag, so the "Messages you hid" list's Show again brings the offer back; the overlay is a bottom-right card that steps round a 4 px ring on the app name, the Settings gear and the Help button, in both the ribbon and classic presentations, with Enter/Right/Left/Esc and the pointer, and `Modals::tour` keeps typing away from it; it opens from Help › I'm new…, the start screen, the first-run offer and Settings › CadCraft › First-drawing tour (with `cad.tour_auto`); all words are 0.12.1's `shell.newhere.*` / `set.tour*` in the overlay. 13 tour tests + 1 cadset test: `cc-ui-egui --lib` 379 passed / 1 ignored, `lang_keys` 3/3, clippy and fmt clean. Not done: `app/tour.js` (the six-step first-drawing toast) is a different tour and stays unported, the Help-step rows whose targets this window lacks, the apps step's Open links, a global `cc-tours` switch, the start card itself, a pulsing ring and a GUI harness; see docs/gaps.md.

- 2026-12-05 SER227: 0.12.1 S8b, the classic workspace. The command data every presentation draws moved to the pure `crates/ribbon` (`cc-ribbon`) and `cc-ui-egui::ribbon` re-exports it, so no caller changed and the two frontends cannot drift apart; a persisted `CadSet::presentation` (classic / ribbon, Settings > Layout, kept with the other prefs) picks the presentation; the classic mode draws one text menu title per toolbar group over docked toolbar rows from the same data, with the Toolbar rows setting (Wrap / 2 rows / 1 row) packing the dock; tear-off makes a group's title its grip and floats the group inside the window (clamped on every drag and resize, x docks it again); and the SerenityOS window opens in the classic workspace with the ribbon one setting away (`--presentation classic|ribbon`). 15 workspace model tests + 1 cadset test: `cc-ui-egui --lib` 365, `lang_keys` 3, `cadcraft-serenity` 116, all green; clippy and fmt clean.
- 2026-12-05 SER218/219/220/221/222: 0.12.1 S8a, the interface behaviours. Typing anywhere (the reference's focus rules; a printable key goes to the command line unless a dialog or another field owns the keyboard, Enter/Space submit, Esc cancels) with a pure 7-test state machine; two-stage tooltips (120 ms name, 900 ms help), `app-popfit.js`'s placement, the "the menus do not fit" measurement and question (Yes puts the toolbar on one row), 0.12.1's `set.full_screen` crosshair and the edge-to-edge switch; units once on import (name/size keys, the 300-file memory, stated/remembered/ask, Cancel closes the drawing just read); layout scope (This app / Every app), Toolbar rows, the General and CadCraft section orders, the hardware report preview (this machine's OS/arch/cores/memory in the reference's payload shape; nothing sent) and the one "Don't show this again" list (start card, other apps, "I'm new", the fit question) with Show again; Problems v2 (the reference's model and caps, the audit/font/reader findings, accept with a reason where needed, fixes as one ERASE undo step, the report) and About › Report a problem with the owner's attribution; the selection-cycling list at the pointer (Tab/arrows/Enter/Esc, hover outlined; `UiHost::pick_all`/`selection_cycling` now answer), the BPARAMS manager and the `dim.atxt` Properties row. 50 new pure-model tests; `cc-ui-egui --lib` 349 passed / 1 ignored and `lang_keys` 3/3; clippy clean, fmt clean. Not done: keylayout's non-Latin remapping, PICKSTYLE/groups, tear-off, the tour, xref findings in Problems, reference-value edits in BPARAMS, screenshots in About and sending a report; see docs/gaps.md.
- 2026-12-05 SER213-SER217: 0.12.1 S6b, the plotting window: the Plot dialog in the reference's field order over `pagesetup`, the page-setup manager with custom paper, the preview as the vector display list through the plot style table, `PLOT` starting from the current setup, and a multi-sheet PDF with per-sheet paper, bookmarks and style table; plus the S6a rename bug fix and the last pre-existing lint (`LayerFiltersUi` derives Default). `cc-ui-egui` 298 lib + `lang_keys` 3, `pagesetup` 8, `plot` 12 green; clippy clean; fmt clean.
- 2026-12-05 SER213-SER216: 0.12.1 S6b, the plotting window. `crates/ui-egui/src/plotdlg.rs` is `plot-ui.js` +
  `pagesetup-ui.js`: the Plot dialog's fields in the reference's order (the sheet note, the page setup row with the
  named picker / Update / Manage… / Save as new, area and Pick, the standard and custom papers, orientation, scale, the
  plot style table, line weight, pictures, centre and offset), the style picker replacing the ink switch, and the
  preview; the page setup manager with its list, Set current / New / Modify / Rename / Delete, the full form, the custom
  paper entry with margins and the reference's messages. Each drawing change is one undo step through `plot.setup.*` /
  `plot.ps.*`; `PLOT` starts from the current page setup; `model_sheet_opts` gives the model sheet the setup's paper,
  margins and offset. The preview draws the display list through the chosen table (paper and shadow, clip, fills and
  strokes with alpha, points, text masks, text at its height with alignment, line spacing and rotation) through the
  pure `preview_fit`/`preview_map`. All sheets in one PDF uses `to_pdf_pages` directly: each sheet's own paper and
  orientation, its own plot style table, a bookmark each. A genuine S6a bug is fixed: `pagesetup::upsert` remaps the
  sheet map on a rename. The catalog also gained the keys earlier slices printed that `lang_keys` found missing.
  `cc-ui-egui --lib` 298 passed, 0 failed, 1 ignored (14 plot-dialog tests); `cc-io-cad` pagesetup 8/8; `lang_keys`
  3/3; clippy clean on the new code (one pre-existing `derivable_impls` warning remains in `layerfilters_ui.rs`).
  Not done: the plot style table editor, `.ctb`/`.stb` writing and the manager's Import, PNG/SVG/Print…, pictures in
  the preview, a text's width factor and oblique, and the other programs' plot settings; see docs/gaps.md.
- 2026-12-05 SER212: S5b's APPID part now covers DWG too - the writer puts a drawing's registered applications in its APPID table and the importer reads them back into `meta.regapps`, tested over every DWG version. `cc-io-cad` 45 + 10 + 6 + 6 + 8 + 12 + 9 + 5 green, clippy clean.
- 2026-12-05 SER206, SER207, SER210: 0.12.1 S7, parametric blocks. `cc_cad::blockparams` is `blockparams.js` + `paramblock.js`'s model — named parameters with kinds and value sets, visibility parameters and their states, actions, grips, size tables, `k` and a reference's own values — with every cap and cleaning rule, and `cc_cad::expr` is the formula language at L1 (the `cc-part` port is L2 and depends on `cc-cad`). `cc_cad_geom::blockparams` applies the actions (stretch, move, rotate, scale, mirror, array, polar array, set, label, show) and gives the grips; `cc_cad_geom::blockmatch` is `blockmatch.js`'s matching rule (`same_entity`, `find_repeats`, `decompose`). `BPARAMS`/`-BPARAMS` and `PBLOCK` carry the reference's prompts, defaults and messages, and the record travels in `CADCRAFT_BPARAMS` (`CCBPR:` pieces) through DXF R12/2000 and every DWG version. 33 new tests; `cc-cad` 65 + 11, `cc-cad-geom` 49 + 11 + 2, `cc-engine` 55 + 88, `cc-io-cad` 45 + 70 green, clippy clean (a fresh `cc-engine` test build needed `RUST_MIN_STACK=536870912`: rustc SIGSEGVed in LLVM bitcode parsing below that). Not done: the Parameters panel, grip handles and Properties › Custom rows, PBEXPORT, BCONVERT/BSEARCH and blockcopy's file form; see docs/gaps.md.
- 2026-12-05 SER202-SER204: 0.12.1 S6a, plotting round 2. `cc_io_cad::pagesetup` is `pagesetup.js` — the named page setup record, its cleaning and caps (200/100), upsert/rename/copy, `paperFor`'s portrait margin rotation and `sheetOptions` — travelling in the drawing's own `CADCRAFT_PAGESETUPS` block (`CCPAGESETUPS:` pieces) through DXF R12/2000 and every DWG version; the carriage fix also makes a space inside any record's payload survive a DXF read (`\u0020`). `cc_io_cad::plotstyle` is `plotstyle.js` + `stb.js` + `ctb.js`: colour and named plot style tables, cleaning and reserved built-ins, `aciOf`, `applyPen` (colour, gray, screen, snapped lineweight, cap/join), `styleOf` with the reference's Normal fallback, and reading real `.ctb`/`.stb` bytes (the reference's own test tables are committed). `display_list_with` prints with the table's pens and tracks each object's layer and named style (`WalkOut::layer`/`style`); layer `pstyle` now survives `Doc::load`. The PDF writer puts each drawing layer in its own optional-content group when a sheet uses two or more (PDF 1.5, catalog `/OCProperties`, per-page `/Properties`, `/OC /OCn BDC … EMC`), writes pen cap/join, keeps text real Helvetica, and its page size/orientation and multi-page bookmarks are tested. `PAGESETUP` (PSETUP) and `PLOTSTYLES` (STYLESMANAGER, PSTABLES) are registered with host hooks and the reference's lines. 25 new tests (8 page setups, 9 plot styles, 6 plot/PDF, 2 engine); `cc-io-cad` 45 unit + 69 integration and `cc-engine` 55 + 82 green, clippy clean. Not done: the dialogs and PLOT's page-setup row, PLOTSETTINGS objects and LAYOUT plot-settings for other programs, `.ctb`/`.stb` writing, and pen linetype/fill application; see docs/gaps.md.
- 2026-12-05 SER198-SER200: 0.12.1 S10, files round 2. `cc_io_cad::etransmit` packs a drawing, its linked drawings, pictures, underlays, fonts and plot style tables into one zip with relative paths and the reference report (`SER198`); `cc_io_cad::{geojson,shapefile,gis_import}` read GeoJSON and shapefiles into points, polylines and area rings with the attributes as `CCGIS` xdata or block attributes, applied as one undo step (`SER199`); the saved view travels in the `*Active` VPORT record (centre 12/22, height 40, sheets as `SHEETVIEW:cx|cy|h|name` xdata) through DXF R12/2000 and every DWG version, and `cc_engine::{savedview,foreign_lock}` apply the open-view policy and judge the `.dwl`/`.dwl2` pair (`SER200`). 39 new tests (13 pack, 10 GIS, 16 view/locks); `cc-io-cad` 45 unit + 46 integration and `cc-engine` 55 + 80 green, clippy clean. Not done: the ETRANSMIT/GISIMPORT dialogs (host hooks only), `.cclock`/WHOHAS, the window's sheet views, real CRS transformation, and the pack's folder picker; see docs/gaps.md.
- 2026-12-05 SER196: S5b's first part - a drawing's registered application names (REGAPP) travel in the DXF APPID table and come back in `doc.meta.regapps`, for R12 and 2000, even when no object uses them; one round-trip test. DWG still writes only CADCRAFT there.
- 2026-12-05 SER208: 0.12.1 S4b's automatic break gaps are not a snapshot, as `dims-assoc.js` has them: `cc_cad::dimassoc`'s change hook takes an `AutoBreakHook`, `cc_cad_geom::dimbreak::refresh_auto_breaks` re-runs `breakCuts` for every `brk.auto` dimension on each change (bounds culling, the reference's 4 000 000 dimension × object cap, the record's `gap` and hand cuts kept, an update only when the gaps changed) and `Engine::new` installs it, so a MOVE takes the gaps with it in its own undo step. 1 geometry and 1 end-to-end test. `cargo test -p cc-cad -p cc-cad-geom -p cc-engine`: cc-cad 65 + 11, cc-cad-geom 49 + 11 + 2, cc-engine 55 + 83 green.
- 2026-12-05 SER194/SER195: 0.12.1 S4b closes the dimension slice: `DIMSPACE`, `DIMJOGGED`, `DIMBREAK` (auto and manual, and removing the gaps), the decimal-comma input rule and angular text placement, over the geometry model in `cc-cad-geom` (spacing, jog, break, comma). 16 geometry tests + 6 end-to-end; cc-cad-geom 37+11+2, cc-engine 47+44+14+7+5+4 green after the box was rebooted.
- 2026-12-05 SER187-SER189, SER191: 0.12.1 S4a, associative dimensions and the dimension text grip (DIMTEDIT). `cc_cad::dimassoc` is `dims-assoc.js` (the object's `CADCRAFT_DSRC` token, the `assoc` record, `hostAt`'s hair, `reassociate`/`disassociate`, and the update rules for move / hand-moved point / erase / copy / radial, run inside `Doc::change` so a follow is part of the move's undo step); `DIMREASSOCIATE` (DRE), `DIMDISASSOCIATE` (DDA) and `DIMTEDIT` (DIMTED) carry the reference's prompts and lines, and `dimtext-grip.js` gives the geometry `tp` (text drawn on it, line whole), `dim_line_points`, the `tp` grip and `grip_move`; a kind-less dimension a file carries is not offered to the commands, as the reference's `isDim` requires. 14 + 4 unit and 5 end-to-end tests; `cargo test -p cc-cad -p cc-cad-geom -p cc-engine` 212 green. Not done: plan2d wall ties, DIMBREAK / DIMSPACE / DIMJOGGED (S4b), the `CCDIMX` file carry and the Properties switch.
- 2026-12-05 SER185/SER186: selection cycling re-landed then reverted again - the Serenity target build cannot compile `cc-engine` with it (rustc SIGSEGV, with and without the stack override), so the code stays host-tested and parked rather than reddening the gate. The gate itself is green on the tree without it (73/73 + 115/115).
- 2026-12-05 SER184/SER191: 0.12.1 S9: `cc_cad::xdata` (the extended-data store, name rules, the reference's measure and caps; 10 tests) and `XDLIST` / `XDATA` / `REGAPP` with the reference's exact lines, keyword sets, defaults and refusals (5 end to end, one a DXF R12 round trip) — checked by running `xdata.js`/`xdata-cmd.js` under node. cc-cad 37 + 11, cc-engine 47 + 32 + 14 + 7 + 5 + 3 green. Open: registered names in files, the LISP `-3` side, and the panel (0.12.1 has none); see docs/gaps.md.
- 2026-12-04 SER179: 0.12.1 S5, DXF versions. `dxfver` (the AC1015–AC1032 table and each release's header variables), `dxf-binary` (binary DXF both ways: wide and 1-byte-code groups, exact doubles, UTF-8 from 2007, cut files), and `dxf-keep` (what an opened file holds that the port does not model: unhandled entities, objects, CLASS records, tables and header variables, kept with their handles and owners through a save; records newer than the version saved or with a gone owner dropped). `write_dxf_version(doc, version, binary)` saves 2004/2007/2010/2013/2018 as text or binary; `read_dxf` stores the keep in `doc.meta.dxfKeep` and `import_bytes` opens a binary DXF. 17 unit + 9 integration tests; `cc-io-cad` 31 + 9 + 6 + 5 + 9 green, clippy clean.
- 2026-12-04 SER181: S5 follow-up from review: a raw NUL in a DXF string is no longer substituted with a space when writing binary DXF (silent data loss); it is written as `\U+0000`, the text form's own escape, so the value reads back unchanged. 1 unit + 1 integration test through text and binary saves; `cc-io-cad` 32 + 10 + 6 + 5 + 9 green, clippy clean.
- 2026-12-04 SER175: 0.12.1 S3's prompt: `WP`/`CP` at every "Select objects" - corners until Enter, `U` undoes one, three points at least, the lasso's own tests, and the polygon kept as a `SelWin::Poly` for STRETCH. The earlier attempt looked like a broken hit test; it was the test polygon's edge running through the line's start, which a window selection correctly refuses. Engine suite 45 + 27 + 14 + 7 + 5 + 4 + 3 green.
- 2026-12-04 SER173: 0.12.1 S3's model: `cc_engine::selectpoly` - `polyKind`/`polyHits` for WP and CP polygons (through the lasso's own hit test, as the reference does), and the selection-cycling rows and step. 4 tests, `cc-engine --lib` 45 green. The prompt loop and the list at the pointer follow.
- 2026-12-04 SER172: 0.12.1 S2's window half: the Layers panel has the filter bar (`layerfilters-ui.js`) - the drop-down that narrows the layer list, the rule form (name, names, colour, linetype, four Any/Yes/No switches) typing the `LAYERFILTER` prompts so each save is one undo step, and the match count. `cc-ui-egui --lib` 284 green, `lang_keys` 3/3. S2 is complete; next is S3, selection upgrades.
- 2026-12-04 SER168-SER170: 0.12.1 S2's engine side. `cc_cad::layerfilters` (rules, the glob pattern list, matching, save/delete/rename in `doc.meta.layerFilters`, the filter in use), `LAYERFILTER`/`-LAYERFILTER` on the command line, and the payload module generalised into a table of 0.12.1's own records so layer filters travel in DXF R12/2000 and every DWG version (`CADCRAFT_LAYERFILTERS`). 6 + 2 + 1 new tests; `cc-cad`, `cc-engine` and `cc-io-cad` suites green, and the in-guest Serenity suites are back to 73/73 + 115/115.
- 2026-12-04 SER165/SER166: 0.12.1 S1 closes. The window's catalogs carry 0.12.1's `layerstate.*` strings (overlay over the frozen 0.5 files; the Serenity app embeds the same pair), and the Layers panel has the layer-states drop-down plus the Layer states dialog — list with summary and note, Restore/Rename/Delete per row, the restore-property checkboxes and the off-others switch, the save form with the Replace? answer — every action typed through the engine's own prompts, so each is one undo step. `cc-ui-egui --lib` 282 green, `lang_keys` 3/3.
- 2026-12-04 SER160/SER161: 0.12.1 S1b, layer states travel with the drawing: `crates/io-cad/src/layerstates_file.rs` (block `CADCRAFT_LAYERSTATES`, the JSON of `doc.meta.layerStates` cut into `CCLAYERSTATES:<n>:<piece>` xdata strings of 200 bytes, joined on read, a payload that is not a non-empty array refused) wired into `dxf_write`, `dxf_read`, `dwg_save` and `dwg_import`; the DWG reader takes the raw block xdata because its entity conversion drops it. One round-trip test over DXF R12, DXF 2000 and every DWG version, plus no block for a drawing without states; `cc-io-cad` 14 + 8 + 6 + 5 green, clippy clean.
- 2026-12-04 SER159: 0.12.1 S1, layer states, engine half: `LAYERSTATE` (LAS) and `-LAYERSTATE` with the reference's prompts (`?`, Save, Restore, REname, Delete, DEscribe) and its property words, over a faithful `cc_cad::layerstates` (the 200/50 000 caps, the existing-spelling and note rules, the current layer kept on and thawed, a lost layer listed not made again, `offOthers`), with a restore as one undo step; 8 model tests and 2 end-to-end command tests, engine suite 40 + integration all green. Still open in the slice: DXF/DWG classes-block persistence and the dialog (docs/gaps.md).
- 2026-12-04 SER158: forward-port to CadCraft 0.12.1, step 1 done: `serenity-port` is rebased onto upstream `main` (`45f3fc6` -> `11b1727`, 166 commits, no conflicts; the net tree delta of those nine upstream commits is empty, so the rebased tree is byte-identical and the suites are unchanged). Step 2 has a measured plan in `docs/forward-port-0.12.1.md`: the reference is 0.12.1 of getcadcraft/cadcraft (394 command names, 511 app modules against 240 and 254 at 0.8.1; the Rust engine has 189), ten slices from layer states and layer filters through selection, dimension edits, DXF 2004-2018, plotting round 2, parametric blocks and the 0.12.1 UI patch, each landing with ported tests before code.
- 2026-11-19 SER157: the port's own test suites run **inside SerenityOS**: `ports/serenity/run-tests.sh` builds them with `cargo +serenity-std test --no-run`, boots an image with them and reads the logs back, and the guest reports `cc-serenity-gui` 73/73 and `cadcraft-serenity` 115/115 - the same 188 tests as the host, in 0.5 s and 3.0 s (`ports/serenity/os-tests.png`). Four fixes were needed: the app's host-path fixtures are embedded (`fixtures.rs`), the two pixel tests force the bitmap text face (the target records runs for the window's painter), libtest needs `--nocapture` because the target is `panic = abort`, and four file-picker paths now check `gui_ready()` instead of opening a LibGUI dialog that VERIFYs in `Gfx::FontDatabase::default_font()` without a window. The suites are built with `CARGO_PROFILE_TEST_DEBUG_ASSERTIONS=false`: Serenity's libc caps thread names at 64 bytes and std only truncates them on Linux.
- 2026-11-17 SER153: the quality gate runs again on a clean machine. `serenity-sys` was the one workspace member with no `[package.metadata.layer]`, so `cargo xtask layers` failed outright; it is layer -1 now (the C ABI that `cc-platform`, L0, stands on). `cargo xtask wasm` had been red since the vendored getrandom landed (wasm32-unknown-unknown needs getrandom's `wasm_js` backend: a `--cfg getrandom_backend` *and* the feature, both now set). The tree was 64 files away from rustfmt-clean under the pinned 1.99.0 (imports and wrapping only). Two compile errors in `--all-targets` builds: `cc-m3d-tools`'s regression tests used `core::time::Instant` (there is no such type) and `serenity-sys`'s FFI `open` clashes with the host runtime's when the crate is built as a test harness. The gate also raises the stack rustc gets (`RUST_MIN_STACK`=512 MB from xtask): the two biggest crates overflow rustc's 8 MB stack in its recursive HIR resolve and LLVM's SROA pass, which shows up as intermittent SIGSEGVs, an ICE, and rustc's own "increase rustc's stack size" hint, a different crate on each run. With that, fmt, clippy (workspace, -D warnings), assets, layers, wasm and `cargo deny check` are green, and the workspace tests pass: 140 test binaries, 1,273 tests, 0 failures (at `-j2` and without incremental compilation; at higher parallelism this machine's rustc still dies, which is a toolchain/machine limit, not a test result).
- 2026-11-05 M4.63, M6.39, M6.40, M14.9, M16.18, M3.11, M17.20: the last 0.5 exceptions: several drawings open with tabs and Tile (doctabsdiff 2913/2913), ModelCraft pictures beyond 34 a scene (up to 256), the film's VP8 inter frames (5 s 2.90 → 0.65 MB), DetailCraft's clipboard between windows (dcclipdiff 73/73), local-time dates in four zones, 0.5's words for saves / imports, panel fields filling their column
- 2026-11-05 S.16–S.17: DetailCraft's state holds members, connections and footings as compact records (text the JS's; 24,000 files and 64,000 edits as the old model): warm open + build frames13 1.75 → 1.13 ms, grid24x12x5 40.6 → 24.4 ms, 1.1–1.4× V8 at its best of 100; edits 1.1–2.9× faster; dcuidiff 1,312 / 1,312, dcdiff 44,589 / 44,589, live 9 / 9, mcpdiff 304 / 304.
- 2026-11-05 M6.36, S.15: Fix on a 200 × 164 terrain grid no longer runs out of memory (78 GB asked → 0.76 GB, 13.6 s; 0.5 takes 151 s); DetailCraft's model read typed (20,000 files read as the JSON reader does) and small builds on one thread: warm open + build frames13 5.2 → 1.75 ms (JS 1.4–4.6 by run count), sample 1.0 → 0.15 ms; dcuidiff 1,312 / 1,312, dcdiff 44,589 / 44,589.
- 2026-11-05 S.9–S.14: the spots under the frozen 0.5 JS fixed: CadCraft's full display build 0.3–0.5× → 1.2–1.75× (threaded walk and merge), the DWG view's Properties 0.8× → 1.3–1.7×, ModelCraft small files 0.5–0.6× → 1.0–2.6× (pictures decoded aside, meshes in parallel), the 3D tab's PRESSPULL 0.6× → 2.0× (definitions read from snapshot parts without JSON), point cloud colours 0.9× → 5.3× and slices 0.7× → 3.3×, BimCraft's residential tools timed (1.1–12.7×); every harness at 0 differences in en and es-MX.
- 2026-11-04 M14.5–M14.8, M16.12: DetailCraft edits on grid24x12x5 at 1.3–2× the JS (drag 0.9× → 1.6×, duplicate everything 72 s → 0.37 s; dcdiff 44,589 calls, 0 differences), bolts picked in 3D select their connection, the shop drawing dialog, `?detail` in the web build with a Chromium load test (and a stale-3D-scene fix), the Live window in 0.5 Studio's words.
- 2026-11-04 M14.4, M16.9–M16.11: DetailCraft's drag, view cube, exact cuts, Drawings dialog with issue log, kept settings (1,124 comparisons, 0 differences); Studio Live's network side (session server, SPAKE2 + sealed frames, LAN WebSocket; 0.5's JS suites pass against it) and DetailCraft co-editing with the 0.5 page; view_screenshot and DetailCraft's live tools.
- 2026-11-04 M7.20–M7.24: BimCraft's Build menu (roof plane, foundation, countertop, stair, railing, framing, terrain, pad, paving, section line, electrical), Sheets, Takeoff, IFC equipment schedule, Library credits; bmrestooldiff 304/304 steps, 74/74 IFC byte-identical, sheet and takeoff PDFs byte-identical, en and es-MX.
- 2026-11-04 M7.18–M7.19: BimCraft Library panel (LibraryCraft and feeds on the web, This file, Files…), Swap item… / update, copy / cut / paste / paste in place / duplicate / delete of placements and any element, several picked; bmclipdiff, bmlibdiff, bmuidiff, bimdiff, bmgripdiff at 0 differences in en and es-MX; 1.9–7.2× the JS.
- 2026-10-21 M7.17: BimCraft library item adapters (libitem.js: CSV, glTF / GLB, OBJ, STL, DWG / DXF blocks, IFC types, Revit families) at parity: bmlibitemdiff 880/880 files, 12,255 items; 1.2–4.4× the JS.
- 2026-10-21 M7.16: BimCraft residential sync (res-follow.js: foundations, countertops, stairs, electrical, framing and, once the ground is loaded, the terrain follow the walls in the same undo step) at parity: bmresdiff 296/296 steps, 61/61 IFC byte-identical; grips in the app 97/97, 12/12; 2.2–3.4× the JS.
- 2026-11-03 M17.14: ModelCraft's 3D view on 0.7's sheet colour in both spaces; full harness sweep 0 differences; web build loads 6 of 6.
- 2026-11-03 M17.13: CadCraft's layer rows (current, on / freeze / lock / plot, New layer, Tools) and the status bar's Object snaps; kdiff 5250/5250 en + es-MX, propsdiff 720/720.
- 2026-11-03 M17.12: dialogs as 0.7's (left title row with ✕, dimmed page behind modal ones, filled primary buttons); full harness sweep 0 differences.
- 2026-11-03 M17.11: every panel's and dialog's buttons as 0.7's outlined action buttons, 0.7's dialog headings; full harness sweep 0 differences.
- 2026-11-03 M17.10: every panel's one-line fields and tab rows in 0.7's shapes (`shell::field`, `shell::tab`); full harness sweep 0 differences.
- 2026-11-03 M17.9: PartCraft's sketch tools and BimCraft's plan tools as 0.7 toolbar groups; pcuidiff identical, bmuidiff 2568/2568.
- 2026-11-03 M17.8: TakeoffCraft's Export, Takeoff and Edit tools as 0.7's toolbar over the sheet; tkopsdiff and mkuidiff 0 different.
- 2026-11-03 M17.3–M17.7: DetailCraft, PartCraft, BimCraft (IFC view) and CivilCraft with 0.7's toolbars and docked grips; the start screen's grid as one tile; every harness at 0 differences.
- 2026-11-03 M17.2: ModelCraft's tools and MarkupCraft's tools as 0.7's toolbar groups, their docks under grips, the viewer's app-bar toggles; mcuidiff 1243/1243, mkuidiff and tkopsdiff 0 different.
- 2026-11-03 M17.1: the 0.7 look — 0.7's tokens (five presets), Archivo, the app shell (app bar, status bar, toolbar groups, dock grips, tabs, command area), CadCraft's whole window, the start screen as the website's /apps page; every harness unchanged at 0 differences (kdiff 5250/5250 en + es-MX, mk / cv / dc / pc / tk / mc / bm all identical).
- 2026-11-03 M4.57–M4.60: CadCraft's last 0.5 gaps — split panes (SPLIT / VPORTS / LINKVIEWS, saved in the VPORT table; panediff 2,010 cases 0 differences in en and es-MX), Settings › CadCraft's corner indicator (axis icon by default, the Model tab's view cube, the 3D tab's axes), My tools with CUIx import (mytoolsdiff 12,023 cases 0 differences; a 1,900-button CUIx 74 ms vs the JS's 720 ms), SHEETSET on the web (directory picker or read-only fallback); kdiff 5250/5250 en and es-MX, idiff 78 kit files 0, plotdiff 32/32. The point cloud overscan was left out: not provably equal to a full redraw.
- 2026-11-03 M11.26–M11.31: CivilCraft complete for 0.5 — the Coordinates window in full (Ground / Local, .prj, grid shift files, converting coordinates), askCrs, Use for the surface and layers moved with the system, terrain (grids, LiDAR, GeoTIFF out), DWG / DXF linework and block points, GeoTIFF pictures, map layers draped in 3D, assistant tools, long press; cvtooldiff-civil3 156/156 projects, 4,812/4,812 status lines, 46/46 files in UTC and America/Denver (es-MX 40/40), cvuidiff identical.
- 2026-10-28 M3.9–M3.10: the viewer gets BimCraft 0.5's DWG view extras (equipment schedule + CSV, model space in 3D with picking for Properties and the section plane, dynamic blocks, similar-name pictures, the desktop project folder) and the help's reader context; dwgviewdiff 0 differences in en and es-MX (29 drawings, 2,300 random DXF, 97 window status lines, 33 CSV files, 60,000 folder lookups); 3D compile 1.8–2.8× the JS.
- 2026-10-28 M4.52–M4.56: CadCraft drafting — linetypes dash on screen as on 0.5's canvas (20,000 pieces per run; ar1all's 2.35 M segments, one edit 21 ms + 25 ms GPU data vs the JS walk's 54 ms), the 3D view cube's face-on steps, Settings › CadCraft and the Properties head (PICKADD, Auto-hide, field choice), input styles with Customize / Export / Import / keys / mouse (inputdiff 24,018/24,018), LWDISPLAY on screen; kdiff 5250/5250 en and es-MX, idiff 78 kit files 0 differences, plotdiff 28/28. A DWG's links next to it on open: 0.5 does not either.
- 2026-10-28 M11.23–M11.25: CivilCraft speed — 500,000 point rows 861 → 331 ms (JS 650), a 33 MB GeoJSON read 671 → 197 ms (JS 259), its import 353 → 144 ms (JS 256), GIS export as GeoJSON 1,152 → 474 ms (JS 742); cvdiff, cvtooldiff-civil2 and cvuidiff-civil2 0 differences in UTC and America/Denver.
- 2026-10-28 M3.6–M3.8: every app in en or es-MX (cc-lang, 0.5 catalogs unchanged; the § 7 key test), the viewer's print view / frozen-per-viewport layers / Drawing panel / Find / touch, Settings, recent files, the 0.5 Markdown help; es-MX parity kdiff 4426/4426, mkuidiff 17/17, dcuidiff 58/58, tkopsdiff 61/61, cvtooldiff 76/76, mcuidiff 1200/1200 (en unchanged at 0 differences); help search 13× the JS.
- 2026-10-28 M11.18–M11.22: CivilCraft's remaining 0.5 pieces — superelevation table and diagram, drainage and the Catchment tool, legal descriptions, Settings kept between runs, the Import points dialog, touch's draft bar, Drive / Sun, GIS layers in and out, the Coordinates window, map layers in the plan, PDF and DWG; cvtooldiff-civil2 108/108 projects, 3,008/3,008 status lines, 28/28 files and cvuidiff-civil2 identical in UTC and America/Denver.
- 2026-10-28 M4.50–M4.51: POINTCLOUDATTACH / POINTCLOUD (pointcloud.js over io-civil raw LAS / LAZ records; the cloud under the drawing, its snap, sheet viewports, the 3D tab on the GPU) and SWBOUT: kdiff 224/224 + 176/176, full seed 1 5250/5250, 13 clouds identical (10.6 M points), saves 7 × 78/78, SWBOUT 208/208 files; open 2.2–3.2×, redraw 2.7–8×, snap grid 2.3–10× the JS.
- 2026-10-27 M15.3: web speed: a browser CPU profile showed 74 % of a cold Carey read in dlmalloc's memory growth and V8's GC; wasmalloc on the web: Carey first read 1,835 → 417 ms (JS 975), open → first frame 2,686 → 717 ms (JS 1,730); display list trig as V8 (web = desktop = 0.5 JS exactly on 149 DWGs + 156 DXFs); wasm-opt pinned (Ubuntu's binaryen 108 broke the build: the live test site does not start).
- 2026-10-21 M11.17: GeoTIFF tiles under one pixel refused (civil_raster fuzz timeout: a 7.7e-304 TileLength walked ~1e305 tile rows); regression test + seed.
- 2026-10-21 M4.40: CadCraft's LISP (new crate cc-lisp; APPLOAD, (command …), DCL dialogs, vla-, ALIASEDIT / REINIT / DELBLOCKS; MCP script_run lisp): lispdiff 6 × 2366/2366, kdiff-cadlisp 571/571, mcpdiff 304/304; 1.8–4.8× the JS.
- 2026-10-21 M4.24: CadCraft 3D commands (EXTRUDE with Taper / Path, SWEEP, REVOLVE, BOX, WEDGE, CYLINDER, EXPORT3D / STLOUT / OBJOUT / GLBOUT) on ModelCraft's kernel, one undo step each, and the 3D model in DWG / DXF: kdiff 182/182, saves byte-identical 4 × 78/78, read-back 52/52; 1.8–37× the JS.
- 2026-10-21 M4.25–M4.26: CadCraft's 3D tab (ws3d-core.js on ModelCraft's tools; PRESSPULL 3DORBIT VIEW VSCURRENT, booleans, MOVE / COPY / ROTATE / ERASE on solids, units that scale the solids) and its view in the window: kdiff 3D scenarios 453/453, full 4426/4426, random 3D input 5600/5600; 1.1–66× the JS per step.
- 2026-10-21 M4.23: constraints and parameters (new crate cc-gcons: gsolve.js, gcons.js, params-doc.js, ckeep.js; pcommands.js commands; the Parameters panel and constraint bars; DWG / DXF CCREF + CADCRAFT_PARAMETRIC) at kdiff parity (244/244) and byte-identical saves (idiff --constraints 4 × 78/78); 2.1–12× the JS.
- 2026-10-21 M4.22: LIBRARY (the Library panel: item files, credits) and INSERT File / Library (blockcopy.js, libplace.js) at kdiff parity (162/162, 31/31); INSERT File 1.5–4.2× the JS.
- 2026-10-21 M4.21: PUBLISH (several sheets in one PDF) and pictures in plotted PDFs (pictures.js pdfImage, the Plot dialog's dpi cap) at kdiff parity (80/80); plot number text, zlib-rs and parallel sheets: PUBLISH 3.0–5.7× the JS (was 0.6–0.8×); plotdiff 1128/1128.
- 2026-10-21 M6.26: ModelCraft scenes' Play (every 3.2 s, Stop / Esc); mcuidiff --edit --lights --play 7,040/7,040 status lines, 6,691/6,691 files identical to 0.5.
- 2026-10-21 M6.25: ModelCraft Render a picture… — Fast (GPU accumulation: jittered camera, sun disc and sky light shadow-mapped, lamps, ACES) and High quality (compute path tracer over a box tree); cleanSettings 3,000/3,000 as 0.5.
- 2026-10-21 M6.24: ModelCraft Lights panel and lamp editor (the Light tool, lamp marks picked in the view); mcuidiff --edit --lights 7,040/7,040 status lines, 6,704/6,704 files identical to 0.5; an undo dropping the open group no longer selects it.
- 2026-10-21 M6.23: ModelCraft material textures drawn by code (textures.js ported, texdiff 180/180 byte-identical, 1.1× the JS) in the 3D view and the Materials swatches.
- 2026-10-21 S.4–S.8: block lists shared copy-on-write, undo / redo that move objects, clipboards without copies: Carey XATTACH 0.6× → 1.8× the JS, SELECT ALL + MOVE 1.1× → 1.6×, EXPLODE ALL 0.9× → 1.5×, ERASE ALL + UNDO 0.8× → 1.7×; ModelCraft undo 0.3–0.5× → 3.5–4.8×; TakeoffCraft copy + paste in place 0.4× → 0.7×; DXF 2000 save 1.0× (unchanged); kdiff / idiff / tkopsdiff / mdiff / tdiff / mcuidiff as before.
- 2026-10-21 M6.22: ModelCraft sun shadows in the 3D view (shadow map + shadow-catching ground, as view3d.js); +6 ms a frame on the 50k-face model.
- 2026-10-21 M6.21: ModelCraft components that stretch (Stretch this copy… dialog, part rules per axis with a repeated part's spacing); mcuidiff --edit full sweep 7,040/7,040 status lines and 6,651/6,651 saved files identical to 0.5; stretching 6–8× faster than 0.5.
- 2026-10-21 M16.8: dates 0.5 writes in local time are local in the port too (zip dates, KISS, LandXML, MarkupCraft lists) through cc-clock (jiff); mkuidiff / mkdiff / todiff / cvuidiff / cvdiff / dcuidiff / tkopsdiff 0 differences under UTC, Denver, Kolkata, Auckland and at DST changes.
- 2026-10-21 M11.16: GeoTIFF reads capped at 1 GB of cells (was 3.2 GB): civil_raster fuzz OOM fixed, regression test + seed.
- 2026-10-21 S.1–S.3: number text without the 1100-digit expansion (cc-takeoff num_str, cc-cad to_fixed) and a typed GLB writer: TakeoffCraft marked PDF 0.3× → 4.5× the JS, CivilCraft section sheets PDF 0.4× → 1.4×, TakeoffCraft 3D + GLB 0.9× → 2.0×; tkopsdiff 61/61, 262/262; cvtooldiff 76/76 projects, 2084/2084 status lines, 20/20 files (section sheets PDF included).
- 2026-10-20 M6.20: ModelCraft solids (union, subtract by two clicks, intersect), intersect faces, IFC storeys dialog, drawing axes (place, align to face, reset); saved files identical to 0.5 (mcuidiff --edit).
- 2026-10-20 M6.19: ModelCraft copy / cut / paste (the copy follows the pointer) / paste in place, duplicate and move, flip and flipped copy, 3D text (text3d.js on a ported Clipper2 polytree: CrossSection Simplify / Decompose, csdiff 2,000/2,000 bit-identical); saved files identical to 0.5 (mcuidiff --edit).
- 2026-10-20 M6.18: the m3d_tools fuzz timeout in add_edge fixed: past 1,024 edges with a NaN end (left by splitting a zero-length edge, doubled by every edge drawn, as in the frozen JS) addEdge stops splitting them; below the cap the results stay the JS's (mdiff seeds 1–10, tdiff, mfdiff identical).
- 2026-10-20 M9.19: MarkupCraft BCF export / import, compare picture overlay, nudge / align line-up and whole-set compare; mkuidiff full sweep 17/17 scenarios and 194/194 status lines identical to 0.5.
- 2026-10-20 M9.18: MarkupCraft cut-outs, spaces, legends, sheet links (PDF links on save) and the punch list; title blocks read at open as 0.5 does; mkuidiff 15/15 scenarios identical; editing actions 1.2–17× faster than 0.5.
- 2026-10-20 M9.17: MarkupCraft picture and signature stamps, the signature pad, reply photos and the tool chest (presets, import / export); pictures read under `image::Limits` (fuzzed); mkuidiff chest + pictures identical to 0.5, 28/28 status lines.
- 2026-10-20 M9.16: MarkupCraft copy / paste, the Markups list (filters, order, jump, CSV / XLSX / PDF summary), replies, sheet rename and the Pages menu; mkuidiff 10/10 scenarios with 104/104 status lines identical to 0.5.
- 2026-10-20 M4.20: BVSTATE BVHIDE BVSHOW (visibility states of a dynamic block in BEDIT; references follow) at kdiff parity (78/78); final sweep kdiff 5073/5073, idiff --xrefs 624/624 byte-identical.
- 2026-10-20 M4.19: IMAGEATTACH IMAGE IMAGECLIP at kdiff parity (58/58); pictures (PNG / JPEG, image crate with limits, fuzz target cad_raster) drawn in the window and the viewer; placed pictures save byte-identically.
- 2026-10-20 M4.18: XATTACH XREF (? Attach Reload Bind Detach, Bind clipped part) XCLIP at kdiff parity (135/135 scenario records); the linked and clipped drawings save byte-identically (idiff --xrefs); walk clips XCLIP'd references (screen, plots, extents); files come through Host::pick_drawing / the window's picker.
- 2026-10-20 M4.17: UCS PLAN TURNLEFT TURNRIGHT TURNWORLD, LWDISPLAY POLARANG, COUNT at kdiff parity (2002/2002 scenario records; random seeds 3/4/7 2800/2800 each); the window turns its view to the UCS and has polar tracking (F10); every new command faster than 0.5.
- 2026-10-19 M4.16: LAYOUT MVIEW VPORTS MSPACE PSPACE VPLAYER VIEWLABEL NAMEDVIEW at kdiff parity; sheets made by them save byte-identically in DWG 2000–2018, DXF 2000 and DXF R12 (idiff --sheets 624/624); LAYOUT 2.1–3.6× faster than 0.5.
- 2026-10-19 M4.15: clipboard (COPYCLIP CUTCLIP COPYBASE PASTECLIP PASTEORIG), QSELECT SELECTSIMILAR FIND with the Quick select and Find dialogs, UNITS; kdiff scenarios 1928/1928; every new command 1.6–9.7× faster than 0.5 on Carey and the floor plan.
- 2026-10-19 M4.14: objects' extra data (xdata, unknown codes) shared copy-on-write in cc-cad; SELECT ALL + MOVE on the 9k floor plan 219 → 15 ms (JS 42), ARRAY 211 → 26, MATCHPROP 110 → 22, ERASE + UNDO 29 → 8; every drafttime row now faster than 0.5; kdiff / propsdiff / plotdiff / mcpdiff / idiff --save unchanged.
- 2026-10-18 M4.12: Plot to PDF (plot.js) in the window, the CLI and MCP `drawing_plot`; 1128/1128 kit plots + 32/32 byte-identical to 0.5 (plain streams).
- 2026-10-18 M4.11: Properties panel (propdefs.js / propexpr.js), each edit one undo step; 720/720 records identical to 0.5.
- 2026-10-18 M4.10: HATCH (pick inside), DIM family, FILLET / CHAMFER, STRETCH, ARRAY, BLOCK / INSERT / BEDIT, MATCHPROP and 40 more commands; 8,600 + 1,386 command-line records identical to 0.5.
- 2026-10-18 M13.4: PartCraft rebuilds over 60 ms on a thread (newest part wins); configurations follow parameter edits, Configurations panel; 257 steps / 27 files byte-identical
- 2026-10-18 M13.3: PartCraft sketcher (every 0.5 sketch tool, relations, dimensions, live drag) and feature tools (extrude … shell, edge / face picking, edit, delete, move, rename); pcuidiff scenarios: 239 steps and 22 files byte-identical to 0.5
- 2026-10-18 M14.3: DetailCraft modelling tools in the app (placing with snapping, connections, clipboard, transforms, windows / lasso, grids, levels, phases, holes, copes, Settings, plan / elevation); 558/558 status lines and files identical to the frozen 0.5 doing the same; 1.5–2.9× the JS on a 2820-member model.
- 2026-10-18 M6.17: ModelCraft's panels (Entity info, Outliner, Components, Colors, Materials, Tags, Style + sun, Scenes, 3D-print check) and inference keys in the app; 4,076 / 4,076 saved files and 4,000 / 4,000 status lines byte-identical to 0.5 after the same actions.

- 2026-10-20 M7.15: BimCraft library items placed from the plan (ifc-place.js in cc-bim; turn, wall snap, typed X, Y, the item-number dialog, one undo step each); bmlibdiff 188/188 engine steps and 16/16 IFC on IFC2X3 / IFC4 / IFC4X3, app 73/73 status lines and 8/8 IFC + plan PDFs identical to 0.5; letting go 3.1× the JS.
- 2026-10-20 M7.14: BimCraft plan grips (wall ends and middles with the wall tool's snapping, doors and windows slid along or onto walls, one undo step per drag); bmgripdiff 248/248 status lines, 28/28 saved IFC and plan PDFs identical to 0.5; drag preview 2.9–3.7×, letting go 2.2–3.3× the JS.
- 2026-10-19 M11.14: CivilCraft lasso (Shift+drag that bends; window / crossing / fence, Space cycles) and the point settings (row order, renumbering, start); cvtooldiff 76/76 projects, 2084/2084 status lines, 20/20 files identical to 0.5; lasso 5.2× the JS on a 500k survey.
- 2026-10-19 M11.13: CivilCraft Properties edits: names, corridor and superelevation, pad elevation and slopes, structures, pipes and inverts, feature-line elevations / grades / raise / offset, parcel courses, points, project and network rules (civil.prop); identical to 0.5 in cvtooldiff.
- 2026-10-19 M11.12: CivilCraft feature lines in the profile (WL.20) and the curve / vertical-curve "why" fixes with the design minimum radius (WL.23); identical to 0.5 in cvtooldiff.
- 2026-10-19 M11.11: CivilCraft cross-section sheets (PDF) and mass haul from the alignment's Sample lines (dialogs, diagram, CSV); cvtooldiff 76/76 projects, 2084/2084 status lines, 20/20 files (PDFs inflated) identical to 0.5.
- 2026-10-18 M11.10: CivilCraft survey points: Shift+click / box / Ctrl+A selection, copy, cut, paste, duplicate, Delete; 52/52 projects byte-identical to 0.5.
- 2026-10-18 M11.9: CivilCraft section panel and sample lines; 48/48 projects and 4/4 section CSVs byte-identical to 0.5.
- 2026-10-18 M11.8: CivilCraft profile panel (ground, design, curves, PVI drag / add / delete, PI and PVI tables typed); 44/44 projects byte-identical to 0.5.
- 2026-10-18 M11.7: CivilCraft drawing tools (alignment, pad, pipes, breakline, boundary, feature line, parcel), traverse and deed-calls dialogs, grips and Delete in the app; 40/40 projects byte-identical to 0.5 after the same clicks; 1.8–2.8× the JS on a 500k-point survey.
- 2026-10-18 M9.15 Several PDFs per plan set (MarkupCraft + TakeoffCraft) and Compare sheets by changed lines with Cloud the changes; saved files identical to the 0.5 JS.
- 2026-10-18 M9.14 MarkupCraft: every 0.5 drawing tool, select / move / grips, text editor and Properties panel in the app; saved PDFs identical to the 0.5 JS (16/16); open 40-270×, save 10-24× the JS.
- 2026-10-18 M9.13 TakeoffCraft panels in the app (item settings, assemblies, bid areas + alternates, deducts, slopes, cut-outs): 12/12 exports identical to the 0.5 JS after 166 edits.
- 2026-10-18 M13/M14/M15: PartCraft view (rebuild kernel, history, parameters, exports at byte parity), DetailCraft view (properties, reports, clash, every export at parity), PartCraft's mesh kernel on cc-manifold (M12) at exact parity; wasm threads built and measured slower (allocator lock), not shipped.
- 2026-10-17 M8–M11: TakeoffCraft, MarkupCraft, BimCraft, CivilCraft, DetailCraft and PartCraft engines at exact parity; PDF sheet view with markup and takeoff tools, exports and Auto count; CivilCraft view and exports at parity.
- 2026-10-16 M6/M7 apps started: ModelCraft's tools (exact parity, 6,000 records) and formats (801/801) in Rust and in the app (edit, open SKP/OBJ/GLB/DAE, export 8 formats); BimCraft's IFC 3D view with picking, properties, storeys, section cut.
- 2026-10-16 M5 + engines: DXF 2000 save 1.26× JS, per-object edit display cache, golden references in CI, nightly fuzz OOM fixed; cc-m3d (ModelCraft's kernel) at exact parity; cc-skp 27/27, cc-ifc 118/118 + 115/115, cc-manifold identical to the wasm on 11,093 cases; 3D viewport (cc-render mesh3d, ui view3d) on desktop and web.

- 2026-10-16 M4: drafting (Doc, geometry, command line, commands, undo), DWG writer, CadCraft's DWG/DXF import and DWG/DXF save at byte parity; Edit + Save as in the app; deployed.
- 2026-10-16 M3: viewer (model + sheets with viewports, pan/zoom, layers, texts, xrefs) on desktop and web (WebGPU only), deployed.
- 2026-10-16 M2: cc-dwg reader in Rust at full-model parity (78/78), 2.6–4.2× faster than 0.5 JS; fuzz target; CLI `info`, `convert --json`, `parity`, `bench`.
- 2026-10-15 M1: workspace, lints, xtask gate.
