# Forward-porting to CadCraft 0.12.1

Status: **the forward-port is complete.** All ten slices landed with ported tests and a `docs/gaps.md` entry: S1 layer
states (SER159-167), S2 layer filters (SER168-172), S3 selection (SER173-176, SER185), S4 dimensions (SER187-195,
SER208-209), S5 DXF 2004-2018 (SER179, SER181), S6 plotting (SER202-205, SER213-218), S7 parametric blocks (SER206-207,
SER210-211), S8 the interface patch (SER218-226 behaviours, SER227 classic workspace, SER229-233 the tour), S9
XDLIST/XDATA (SER180, SER184) and S10 files round 2 (SER198-201); the attribution is in CHANGELOG.md and the About
dialog. Step 1 (the rebase) is below. The one thing that had hidden the target build for several rounds was a real
target-only error (SER235: `Box` in `dimassoc.rs` had no `alloc` import); with it fixed the in-guest gate is green -
**gui 75/75, app 117/117** - on 2026-12-06 (the 117th is SER238's `a_new_drawing_paints_the_chrome_and_the_start_panel`). What remains is the documented-open list in `docs/gaps.md` (S5b's FX.240
handles and the `CCDIMX` carriage, `app/tour.js`, the tour's pixels), not any slice.

## Step 1, done: the port sits on upstream's current main

`serenity-port` was rebased onto `getcadcraft/cadcraft-rust` `main` (`45f3fc6` → `11b1727`, 166 commits replayed,
zero conflicts). Measured: the net tree change of those nine upstream commits is **empty** (`git diff 45f3fc6
11b1727` is empty — they add a docs file and a ci.yml, delete both again, and merge a PR), so the rebased tree is
byte-identical to the pre-rebase one (`git diff serenity-port-pre-0121 serenity-port` is empty). Host suites and the
in-guest suites are unchanged by it; the branch is now a fast-forward candidate for upstream.

## What 0.12.1 is, and where it lives

- Release `cadcraft-v0.12.1` in **getcadcraft/cadcraft** (published 2026-11-30; browser edition = the zip on
  getcadcraft.com/download; the desktop build ships inside CadCraft Studio, release `studio-v0.12.1`).
- This repo tracks the **0.5** JavaScript build (`README.md`, `docs/gaps.md`), so 0.12.1 is five releases of features
  ahead: 0.6, 0.7, 0.8, 0.9, 0.11, 0.12, 0.12.1.
- Reference checkout for this work: `~/cadcraft-port/cadcraft-js-0.12.1` (a `git worktree` of our clone at the tag);
  the 0.8.1 clone stays at `~/cadcraft-port/cadcraft-js`. The corpus (`cargo xtask corpus`) still serves 0.5 files and
  has to gain 0.12.1 fixtures per slice.

## The measured delta (0.8.1 → 0.12.1, `app/`)

| | 0.8.1 | 0.12.1 |
|---|---:|---:|
| modules in `app/` | 254 | 511 (260 new) |
| `def('NAME')` command names | 240 | 394 |
| Rust engine commands (`def("NAME")` in `crates/engine`) | 189 | — |

2.1 M inserted lines in `app/` across 11 343 files, most of it bundled resources and vendored libraries; the modules
that matter for the port are the new `blockparams*` (parametric blocks), `layerfilters*`, `dims-*` (associative
dimensions, `dimtext-grip`, `dims-ors`), `dxf-binary`, `dxf-cbor`, `dxf-keep`, `dxfver`, `dxf-worker`,
`cadui-toolbar` / `cadui-layout-bars`, `floors*`, `bomzones*`, `scan*`, `pdf*`, and the add-on hosts.

The release notes name the features; each slice below takes its exact behaviour from the 0.12.1 module and its tests,
not from the notes.

## Slice plan

Each slice is one milestone with its own commit(s): command(s) + model + tests first, then the UI row, then parity
notes in `docs/gaps.md`, then the Serenity screenshot if the UI changes. Order is by "how much of the app it unlocks
per unit of work", not by the release order.

| # | Slice | 0.12.1 modules | Crates | Size |
|---|---|---|---|---|
| S1 | **Layer states** (done, SER159-166) — save/restore/delete a named set of on/frozen/locked layer flags, from the command line and the Layers panel | `layerstates.js`, `cadui-layers.js` | `cc-cad` (state), `cc-engine` (`LAYERSTATE`, `-LAYERSTATE`), `cc-ui-egui` (dialog + panel row) | M |
| S2 | **Layer filters by rule** — named property filters, applied to the layer list | `layerfilters.js`, `layerfilters-ui.js` | `cc-cad`, `cc-engine`, `cc-ui-egui` | M |
| S3 | **Selection upgrades** — window/crossing polygons, cycling through objects on top of each other, `PICKSTYLE` | `commands.js` selection paths | `cc-engine` (`pick`, `window`), `cc-tools` | M |
| S4 | **Dimension edits** — `DIMTEDIT` (text grip), associative dimensions, `DIMSPACE`/`DIMJOGGED`/`DIMBREAK`, angular text placement, decimal comma | `dims-assoc.js`, `dimtext-grip.js`, `dims-ors.js`, `dimkinds.js` | `cc-cad-geom` (dims), `cc-engine`, `cc-cad` (associativity) | L |
| S5 | **DXF versions** — save 2004/2007/2010/2013/2018, text or binary, keeping objects we do not know | `dxfver.js`, `dxf-binary.js`, `dxf-keep.js`, `dxf-cbor.js` | `cc-io-cad`, `cc-io-dwg` | L |
| S6 | **Plotting round 2** — named page setups in the drawing, plot preview, custom paper, STB plot styles, PDF with real text/layers/multi-sheet | `plot*.js`, `plotstyles.js` | `cc-io-cad` (plot), `cc-engine` (`PAGESETUP`, `PLOTSTYLES`), `cc-ui-egui` | XL |
| S7 | **Parametric blocks** (done, SER206-SER210; the panel and Library tab follow in the UI slice) — blocks that stretch/flip/repeat, block parameters and tables, Library tab | `blockparams*.js`, `blockmatch.js`, `blocks-panel.js` | `cc-cad` (block definitions), `cc-cad-geom` (grips), `cc-engine`, `cc-ui-egui` | XL |
| S8 | **0.12.1 patch polish** — command line takes keys anywhere in docked layouts, two-stage tooltips, menus kept on screen + the "they do not fit" question, full-screen crosshair switch, tear-off toolbars, units asked once on import, layout scope (This app / Every app) + Toolbar rows, Settings order + hardware report, one list of "Don't show this again", Problems panel, "I'm new…" tour | `input-cadcraft.js`, `keylayout.js`, `cadui-toolbar.js`, `settings*.js`, `tour*.js` | `cc-ui-egui` (mostly), `cc-engine` (command line) | L |
| S9 | **XDLIST / XDATA** shown and edited, from the command line and the Properties panel | `xdata*.js` | `cc-cad`, `cc-engine`, `cc-ui-egui` | S |
| S10 | **Files round 2** — pack a drawing and everything it uses into one zip, import shapefiles/GeoJSON into the drawing, reopen on the view you left, .dwl/.dwl2 locks | `pack*.js`, `shp*.js`, `view*.js` | `cc-io-cad`, `cc-engine`, `apps/*` | L |

Add-ons (Circuit Simulator, the electrical suite) are their own project: per AGENTS.md § 15 the add-on platform is
`cc` scripts through the command API, and the 0.12 electrical suite is large; treat it as its own roadmap item after
S7, not as part of this plan.

## The toolchain alias is not ours (2026-12-06)

The machine's shared `serenity-std` rustup alias belongs to whoever upgraded last: on 2026-12-06 09:27 another Serenity
port moved it to rustc **1.102.0-nightly** (`~/cadcraft-port/toolchains/serenity-std-102`), and with it the cross build
stops compiling `core` and the app's `std` asks for `pthread_getattr_np`, which Serenity's LibC does not have. This port
is built and tested with rustc **1.101.0-nightly** (`~/cadcraft-port/toolchains/serenity-std`), so `run-tests.sh` now
resolves its own aliases (`serenity-std-cadcraft`, else `serenity-std-101`, else the shared one) and `TOOLCHAIN=` still
overrides. With that, the gate is green again: **gui 75/75, app 117/117**.

## Slice order update (2026-12-05, owner)

**S8c (the "I'm new…" tour) goes last**, after the forward-port's UI has stabilised — it is the one piece that depends on
every other screen being final. The order is therefore: the remaining engine/format slices (S5b), S10, S6, S7, then the
interface work S8a (behaviours) and S8b (the classic workspace), and S8c at the very end.

## S8 decisions (2026-12-04)

- **The Serenity app defaults to the classic workspace** — docked toolbar rows, text menus, the bottom command line and
  the status bar, built from the same command data the ribbon uses (`crates/ribbon`) — with the ribbon available as a
  setting. The desktop app keeps the ribbon-first presentation. Reason: the port's chrome is already R12/R14-dense,
  Serenity users expect fixed toolbars, and it is the cheaper half of the slice.
- **Tear-off becomes an in-window draggable bar.** `GUI::Toolbar` has no tear-off or dock API, and a second LibGUI
  window would break the port's single-window model and Serenity's focus rules.
- **The crosshair stops at the window edge.** The OS cursor is a per-window bitmap, so a screen-wide crosshair is not
  available; the canvas crosshair is the equivalent, and it is where R12's crosshair lived too.
- **Two-stage tooltips are a classic-mode non-goal** (R12/R14 had none): the first line stays a tooltip, the full text
  goes to the status bar; the desktop app keeps the two stages.
- Menus kept on screen is free on Serenity: WindowServer clamps them in `Menu::popup` (right/bottom overflow is
  translated back onto the screen).

## Build environment on this box (2026-12-04, measured)

- The rustc stack override is no longer the recipe: on this machine `RUST_MIN_STACK=268435456` now *causes* crashes that
  the default stack does not. With `RUST_MIN_STACK` **unset**, `CARGO_BUILD_JOBS=1`, `CARGO_PROFILE_DEV_DEBUG=0` and
  `CARGO_INCREMENTAL=0`, `cargo test -p cc-cad -p cc-engine -p cc-io-cad` passed on the first or second attempt for all
  three crates. The 256 MB value was right earlier in the day (it got `cc-ui-egui` to link) and is wrong now - drop it.
- With that corrected recipe the in-guest gate ran green on 2026-12-04 23:2x: **gui 73/73, app 115/115**, on a tree
  carrying S5 and S9's model. So the earlier target-build failures were mostly the stack override; what remains is
  intermittent (`core` under build-std, `cc-part`, `cc-engine`, `bitflags`, `pxfm`, `zerofrom`, `ld` with SIGILL) and
  needs a retry. The box runs the memory encryption
  (TSME) deliberately, at JEDEC speed without ECC, to turn memory faults into crashes rather than silent corruption; a
  crash is therefore not proof of a toolchain bug. `memtest86+` on the box and `fsck.f2fs` on `/media/BNG` (which logged
  "access invalid blkaddr") are the two open diagnostics.
- Build dirs: keep `target` off F2FS (it currently points at `/tmp/cadcraft-target`, tmpfs, which does not survive a
  reboot), and give parallel agents their own `CARGO_TARGET_DIR`.
- The cross build's `core` failure is **not the custom toolchain**: the stock `nightly-2026-11-07` is the same rustc
  (`1.101.0-nightly c980177d8`, 2026-11-06) with `rust-src` installed, and `TOOLCHAIN=nightly-2026-11-07` (which
  `run-tests.sh` now accepts) fails in exactly the same place — SIGSEGV compiling `core` under `-Zbuild-std`. So the
  remaining suspect is the machine's memory path under that particular workload, not the toolchain directory.

## Rules for every slice

- The reference is the 0.12.1 module, read as source (it is ours); the slice's behaviour is pinned by ported tests and
  golden files before the Rust code lands, as with the 0.5 work.
- A command exists in the engine with `params` documentation, an `enabled` reason and a test; the UI row comes from the
  command table, so the menu/ribbon/palette entries are data, not code.
- `docs/gaps.md` gains the "against 0.12.1" section as S1 lands, and the 0.5 comparisons stay where they are.
- The Serenity port keeps building and its suites keep passing at the end of each slice (`ports/serenity/run-tests.sh`).
- One commit per task id (`M18.x`), no trailers.

## First slice (S1) — done in the engine (SER159)

Landed: `cc_cad::layerstates` (the reference's `layerstates.js` function for function: cleaning and the 200/50 000
caps, save with the existing-spelling and note rules, `plan_restore`, restore, rename/delete/describe, the summary) and
`LAYERSTATE`/`-LAYERSTATE` in `cc-engine` with the reference's prompts; 8 model tests and 2 end-to-end command tests.
Open in the slice: the DXF/DWG classes-block persistence and the dialog (`layerstates-ui.js`), both in `docs/gaps.md`.

As planned, the commands are: `?` (list), `Save` (name), `Restore` (name), `Delete` (name); the states live
in the drawing (so they save with it) under `cc_cad::Doc::layer_states`; restoring is one undo step; the Layers panel
gets a row that opens the same dialog. Tests: a state round-trips through save/load (DWG/DXF keep it where 0.12.1
keeps it), restore changes exactly the flags it recorded, delete refuses the last state, and the command line's prompts
match the reference word for word.
