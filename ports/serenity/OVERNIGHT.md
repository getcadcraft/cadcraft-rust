# Overnight status — SER100…SER107

The user asked for four things in this order (plot dialog, settings dialog, hatch editing + drafting
aids, performance re-measure), one target screenshot per group, working tree plus screenshots and a
status note at the end, and "build it then dedupe" for `crates/ui-ui-egui` afterwards. All five are
done or honestly blocked; nothing is half-applied.

## Shipped

| Commit | What | Evidence |
|---|---|---|
| SER100 | **Object snap marker.** While a command asks for a point, the snap the click would take is drawn (marker + kind, `END`/`MID`/…), and the click *takes* it. The chooser moved into `cc_cad_geom::pick::snap_best` + `snap_priority`, one ranking table for every frontend. | `os-snap.png`; 3 chooser unit tests + 2 app tests (a click 4 px off a corner lands exactly on it) |
| SER101 | **Single CPU audit + Download PDF.** PUBLISH and the plot's page deflation were gated on `wasm32` only, so on this uniprocessor kernel they spawned a pool for one core (now gated like the rest, and the README lists every parallel site). `Download PDF` did nothing at all: the window never implemented the engine's blob sink. It asks the platform's save dialog now. A third bug fell out of the test: **an empty Enter could not accept a keyword default**, so PUBLISH's sheet question was unanswerable. | `os-pdf.png`, `os-pdf-saved.png` ("Saved Drawing1.pdf: 2 pages (A3 sheet, Detail).") |
| SER103 | **Plot dialog** (ink mono/color, pen 0.13–0.70 mm) feeding `plot_prefs`, **Settings dialog** (grid step, snap radius, polar increment, units), and **real polar tracking** (the point is pulled onto the ray; `POLARANG` reads the same increment). | `os-plot.png`; tests that a colour plot differs from a mono one on disk, that each setting bites, and that a click lands on a 45° ray |
| SER104 | **The menu popup had chrome labels painted through it** — text is a second pass, so the tool strip's labels landed on the File menu's rows. The paint pass now drops the runs the dropdown covers. `--dialog settings|plot` opens a modal for screenshots (`--shot` cannot click a menu). | `os-menu.png`, `os-settings.png` |
| SER105 | **Hatch pattern/scale/angle editable in Properties** (the engine keeps them in the entity's `extra`), through the same `apply_property` path: one undo step, panel rebuilt from the document. | test edits all three rows through the keyboard path and reads the entity back |
| SER106 | **`--shot` on the target died with SIGILL** in `Gfx::FontDatabase::default_font()` (`ak_verification_failed`): a process with no GUI has no default font query, and our shim used `default_font()` as its fallback while `--shot` measures every label. The shim now answers "no font" and the Rust side falls back to bitmap metrics. | the headless path works again; **the target numbers are re-measured**: plan 44.9 ms load / 36.3 ms paint / 18.4 ms write; kitchen 489.2 / 40.6 / 18.3 at 1200×800 |
| SER107 | **`crates/ui-egui` type-checks at last** (four hashbrown-vs-std boundaries; the kernels are `no_std` and expose hashbrown collections), and its private snap copy is replaced by `cc_cad_geom::pick::snap_best`. Codegen still SIGSEGVs on this host (reproducible with `RUST_MIN_STACK` raised), so the claim is a type check, not a binary. | `cargo check -p cc-ui-egui`: green, no warnings from the crate |

Gate at the end: **60 app + 45 viewer + 15 geom + 35 engine + 22 io-cad tests**, clippy `-D warnings`
0, `cargo fmt --check` clean, target build green, tree clean.

## Bugs the target found that the host could not

1. The menu popup's layering (SER104) — a screenshot-only defect; the recording test now asserts no
   tool-strip or dock label is recorded inside the popup.
2. `--shot`'s SIGILL (SER106) — a *headless* path, so the host never sees it. The serial log's
   backtrace named the frame; the Crash Reporter's own output was the tool that worked.
3. The empty-Enter/keyword-default gap (SER101) — found by a test I wrote for something else.

## Added after the note was first written

| Commit | What | Evidence |
|---|---|---|
| SER110 | **Object-snap presets** (all / end,mid / end / off) as a fifth Settings row, so the marker and the click respect them. And **a regression SER106 caused**: making the shim answer "no font" with a null took *all* window text away on the target, because `FontDatabase::get("Katica", …)` always misses there and the old `default_font()` fallback was drawing every label. Fixed with `ccgui_gui_ready()`: the fallback is back for the window, the bitmap metric answers while there is no GUI, and `--shot` never asks a font database with no default face. | `os-settings.png` (five rows, labels back); `--shot` still prints its timings |

## Deliberately not done

- **3D.** SerenityOS does have a software GL stack (`LibGL` + `LibSoftGPU`, and `3DFileViewer`), so a
  native 3D view is possible without WebGL2 — but it is a project (mesh path, camera, picking), not a
  step, and the user's scope is the native 2D drafting app.
- **The web apps' WebGL2 fallback.** Out of scope by the user's own decision: they are porting the
  native app, not making the browser builds work in Serenity's Browser.
- **`--shot`'s encode** (SER112 measured the halves apart: encode ~15 ms, write ~4 ms, so the guess this
  note first made - "the write" - was wrong). The byte loop is now a chunk view and measures 14 ms; the
  remaining cost is that the image is a debug build. A release image would be the real test.
- **Track / Dyn** in the status row are still inert state (polar is real now; tracking and dynamic
  input are each a feature).

## Next, in the order I would take them

1. **Text and dimension editing** — the biggest drafting capability still missing (`TEXT` creates,
   but no in-place edit of an existing text; dimensions are readable but not editable).
2. **The `--shot` write path** (18 ms for 2.9 MB) if the e2e harness will lean on it.
3. **Snap toggles in the status row** (which osnap kinds are on) — the chooser already takes a kinds
   list; the window hard-codes `SNAP_KINDS`.
