# Gaps against CadCraft 0.5 and 0.12.1

> The 0.5 comparison below is unchanged. The 0.12.1 forward-port has its own plan in
> [forward-port-0.12.1.md](forward-port-0.12.1.md); what has landed is listed here.

## Against 0.12.1
- **S8c the "I'm new…" guided tour: the five-step card, its ring, the first-run offer and the shared "Don't show this
  again" memory are in `crates/ui-egui`.** `tour.rs` is the devshell's `app-newhere.js` (0.12.1's shell tour; see the
  spec gap below): Welcome, The eight apps, Settings, Help and information, You're set, with the task picker's suggested
  app, the 1-based progress and the reference's 3.5 s one-time offer. `start` / `open_at` / `advance` / `back` /
  `finish` / `skip` / `close`, `resume` after a dialog and the `offer_due` / `offer_visible` pair are pure; finishing,
  skipping and the X set the same `Hidden::newhere` flag S8a's "Messages you hid" list reads, so "Show again" brings the
  offer back and there is no second store. The overlay is a foreground card at the window's bottom-right (`card_rect`,
  16 px in, stepping round the ring to a free corner) with 0.12.1's words (`shell.newhere.*` in the overlay catalog), the
  dots, Next/Finish and the X; a 4 px-padded 3 px ring marks the app name for Welcome/The eight apps, the gear for
  Settings and the question-circle for Help, recorded from the app bar (so both presentations draw the same anchors).
  Enter/Right go on, Left goes back, Escape and the X close (the reference's Escape rule: a tour already remembered as
  done/skipped stays so); the card is `Modals::tour`, so the typing-anywhere rule never steals its keys. Opening Settings
  or About steps the card aside and closing returns to the same step. It opens from the Help panel's "I'm new…", the
  start screen's "I'm new…" button, the first run's 3.5 s offer (No thanks remembers it), and Settings › CadCraft ›
  First-drawing tour (Take the tour again; Start it by itself, `cad.tour_auto`, kept as `tourAuto`), plus the
  `app.newhere` / `tour.*` commands. Tests: 13 in `tour.rs` (steps and anchors, progress, start-next-back-finish-skip-
  close, the aside/resume path, the task→app order, the offer's gates, ring/card/offer geometry, and the commands
  writing the one memory) and 1 in `cadset` (the auto switch round-trips and Reset turns it on); `cc-ui-egui --lib`
  365 → **379 passed, 0 failed, 1 ignored** (+14), `lang_keys` 3/3; clippy clean; fmt clean. **Not done:** `app/tour.js`
  is a different tour (the six-step first-drawing toast: line, circle, move, trim, erase, dimension) and is not ported;
  the reference's Help step rows for Find, Lessons, Tutorials, FAQ, Support and News are omitted because this window has
  no such targets (the reference adds a row only when its control exists), and the About row is always offered though the
  port has no app-bar About button; the apps step lists the eight apps with "You are here" / "Suggested for you" but no
  Open links (the port opens apps from the start screen, not in a new tab); there is no `cc-tours` global switch, only
  the one `cad.tour_auto`; the start card S8a's list remembers is still not built, so the hub's button stands in for it;
  the ring is static (the reference pulses it when the system allows motion); and the crate has no GUI test harness, so
  the state machine and layout maths are tested, not pixels. Spec gap: the "I'm new…" tour lives in 0.12.1's devshell
  (`devshell/site/assets/js/app-newhere.js` + `core/components/app-newhere.inc`), not `app/tour.js`; the hidden list's
  `newhere` row and the Help › I'm new… link name that shell tour, so that is the one ported here.
- **S8b the classic workspace: a persisted ribbon / classic presentation, the classic bar over the ribbon's own command
  data, and an in-window tear-off are in `crates/ui-egui`; the SerenityOS window opens in the classic workspace with
  the ribbon one setting away.** The command data every presentation draws moved to the pure `crates/ribbon`
  (`cc-ribbon`: `COMMANDS`, `TOOLBAR`, `STYLES`, the File and Edit lists, the aids; labels stay keys), and
  `cc-ui-egui::ribbon` re-exports it, so no caller changed and the desktop window and
  `apps/cadcraft-serenity` cannot drift apart. The mode is `CadSet::presentation`
  (`settings.set {name: "cad.presentation=classic|ribbon"}`, kept in `settings.json` with the other prefs; Reset the
  app's settings leaves it, as it leaves the interface style), and Settings › Layout has the two radios in 0.12.1's own
  style words (`input.style.cadcraft` / `input.style.ribbon`): no new string. In the classic mode `ribbon::bar` draws
  one text menu title per toolbar group (File and Edit use the ribbon's File and Edit lists, View also carries the
  aids) over the docked toolbar rows, the command line at the bottom and the status bar stay as they were.
  `toolbar::toolbar_layout` packs the dock through `workspace::dock`, which is the Toolbar rows hook S8a added: Wrap to
  fit wraps, 2 rows and 1 row keep that many and the rest scrolls sideways. Tear-off: a group's title is its grip;
  dragging it past 4 px tears the group into a bar that follows the pointer, `workspace::clamp` keeps the whole bar
  inside the window on every drag and after a resize, and its x docks it again (a second OS window is not used — there
  is none by decision). Serenity: `chrome::Presentation::Classic` is the window's default (the ribbon band is height 0,
  the tools band wraps rows from the same `TOOLBAR` table, labels from the 0.5 catalog and aliases from `COMMANDS`),
  Settings › Workspace steps between the two, and `--presentation classic|ribbon` does it for a script or a
  screenshot. Tests: 15 pure models in `workspace.rs` (dock maths at 0/1/2/N rows, a group wider than the window,
  non-finite widths, clamp at every edge and on resize, press/drag/close, menu/registry parity) and 1 in `cadset`
  (round-trip, unknown reads back ribbon, reset keeps it); `cc-ui-egui --lib` 365 passed / 0 failed / 1 ignored
  (+16), `lang_keys` 3/3, `cadcraft-serenity` 116 passed (+1) and `cc-serenity-gui` +2 (the classic bands and the
  wrapped rows). **Not done:** torn positions are not persisted, a floating bar shows the group's buttons but not its
  More menu (that stays in the classic menu bar), the Serenity classic rows keep the window's own text menus (File and
  Edit rows that save/quit are window actions, not engine commands), there is no double-click-to-dock and no toolbar
  dock position (0.12.1's `set.toolbar_dock`, still top), and the desktop app still opens in the ribbon presentation.
- **S8a the 0.12.1 interface behaviours: typing anywhere, pop-ups kept on screen, two-stage tooltips, the full crosshair,
  the "they do not fit" question, units once on import, layout scope / Toolbar rows / Settings order / the hardware
  report, the one "Don't show this again" list, Problems v2, About › Report a problem, the selection-cycling list, the
  BPARAMS manager and the angular-text property row are in `crates/ui-egui`; S8c (the tour) is the next bullet.** `typing.rs` is the reference's focus rule (`cadcraft.js`'s document keydown and `app-input-ui.js`'s
  capture): a printable key with no dialog and no other text field goes into the command line wherever the pointer is
  (drawing, button, status bar); a dialog's own field keeps its text; a dialog with no field focused blocks the line
  behind it; Enter and Space with the page focused submit and Escape cancels (the `one_enter_per_frame` test still
  splits a frame at the first Enter). The window moves the events (`raw_input_hook`) and the rule is a pure state machine
  (7 tests), including the docked-layout and canvas-pointer cases. `tips.rs` is `app-tooltips.js`'s two stages (name,
  key and typed word at 120 ms; the full help at 900 ms; a one-line tip never grows), wired into the toolbar and the
  ribbon's buttons and groups; `popfit.rs` is `app-popfit.js`'s `fit`/`place` (right/bottom overflow moves left/up, the
  margin, a pop-up larger than the window), used by Quick Properties. Menus themselves are egui popups, which already
  flip and clamp at the window's edges; `fit.rs` is `app-fit.js`'s measurement (drawing under 40 % of the height or 260
  px, top bars past 45 %, drawing under 20 % of the area, the 1.8 s settle) and its Yes/No/Don't ask again/Learn more
  dialog, with Yes putting the toolbar on one row. The crosshair gains 0.12.1's fourth size, `set.full_screen`
  (CURSORSIZE 100: the arm is clipped by the canvas), and the shell's edge-to-edge switch is a settings row.
  `importunits.rs` is `import-units.js` (name/size/last-modified keys, the name-only fallback, the 300 most recent, the
  stated/remembered/ask rule, units stated in a text file's first lines, the reference's `MM_PER`); a DWG/DXF that states
  no units opens the one `unitsdlg` question before it is used, Cancel closes the drawing it just read, and the answer is
  remembered in the window's settings. `layout.rs` has the two layout keys (`Every app` / `This app`, with Every app
  dropping the app's own entry), Toolbar rows (`rows_for`: wrap, two rows or one, and when it scrolls), the General and
  CadCraft section orders (`sort_by_order`, `GENERAL_ORDER`, `CADCRAFT_ORDER`) and the hidden list's four rows (start
  card, other apps' cards, "I'm new", the fit question) with Show again / Show all. `hardware.rs` builds the exact report
  Settings previews (the reference's `hardwarePayload` shape with this machine's OS, architecture, cores and memory;
  `facts.arch` is this port's addition, the GPU and WebGL fields stay null, and nothing is sent). `problems.rs` is the
  v2 model (three severities, source kinds, stable ids, the 240/80/1000/50/6 caps, accept with a reason only where the
  reference needs one, the fingerprint and the report), the CadCraft findings `problems-cadcraft.js` makes (zero-length
  lines, zero-radius circles/arcs, exact duplicates, substituted fonts, the reader's notes) and a panel whose fixes select
  the objects and run the window's ERASE as one undo step. `about.rs` is About › Report a problem: name, email, what
  happened, up to three screenshots, the reference's validation (`shell.about.need`), the composed report with
  `shell.about.diag`, and the owner's attribution exactly (application name and `env!("CARGO_PKG_VERSION")`, the
  CadCraft 0.12.1 source line, Apache-2.0, "Includes strings and asset descriptions from CadCraft 0.12.1"). This build
  has no HTTP client, so Send composes and keeps the report and shows the reference's "Reports are sent from the
  website" line; it never claims delivery. The selection-cycling list (`cycle.rs`, the reference's `cycleStep` and its
  Tab/arrow/Enter/Esc keys) opens where overlapping objects are clicked when Settings › Selection cycling is List, and
  the hovered row is outlined on the drawing; `UiHost` finally answers `pick_all`/`selection_cycling` (the engine's
  cycling path had no host before). `blockparams_ui.rs` is the BPARAMS manager (parameters with their kind, formula and
  value; visibility parameters, their formulas, states and Show/Hide removal; the driven lists' counts; the selected
  reference when there is one) and `cc_engine::props` gains the missing `dim.atxt` definition (0.12.1's Angular text:
  On the arc / Outside / Inside) so the Properties panel draws the row S7/S4b named. Tests: 349 passed, 0 failed, 1
  ignored in `cc-ui-egui --lib` (+51 over the 298 at the start of the slice) and `lang_keys` 3/3; the new pure models
  carry 50 tests. **Not done:** the non-Latin keyboard-layout tables and the keypad decimal key (`keylayout.js`; this
  slice implemented the focus rules, not the layout remapping), PICKSTYLE and group selection (the reference's row needs
  groups, which this port does not have), tear-off toolbars beyond the in-window bars (S8b), the start card itself (the hidden list
  carries its memory; the card is S8b), the reference's xref link findings in Problems (this port does not expose a
  missing linked drawing to the panel yet), accepting with a one-click "Override / none given" reason (the model needs
  a reason and the panel asks for none in its Accept… path, so an error would be refused rather than overridden), the
  BPARAMS reference-value editors (the panel names the reference but does not edit its own values yet), the About
  screenshots (the count is kept; no file picker or thumbnails), and sending a report (no HTTP client by decision). The
  `bpm.apply` label is this port's own (the reference edits on change); every other new string is 0.12.1's own key in
  `assets/lang/cadcraft/0.12.1/en.json`. Spec gap: the reference's report preview reads the browser's GPU limits and
  device memory; a desktop window has neither API here, so those fields are null (memory comes from `/proc/meminfo`).
- **S7 parametric blocks: the model, the driven geometry, the matching rule, the commands and the file carriage are
  done; the BPARAMS manager landed in S8a, the PBLOCK grip handles and PBEXPORT are next.** `cc_cad::blockparams` is
  `blockparams.js`
  + `paramblock.js`'s model: a parameter (name, formula, kind, note and the value set `min`/`max`/`step`/`list`),
  visibility parameters with their states and object keys (`bpk`), the parametric lists (actions, grips, size tables
  and `k`, drawing units per parameter unit), and a placed reference's own values and states — with every cleaning
  rule and cap of the reference (200 parameters, 20 visibility parameters, 64 states, 100 000 objects, a 1000-unit
  formula, 400 actions, 40 grips, 12 tables of 24 columns and 400 rows, 2000 copies, 200 000 parts). A file's record
  is hostile input: each piece is checked on its own and dropped when unsound, never made to throw. `cc_cad::expr` is
  the formula language at L1 — the repository already ports `expr.js` in `cc-part`, but that crate is L2 and depends on
  `cc-cad`, so it cannot run while a drawing is read — with the same grammar, precedence, units, functions, tolerances
  and English messages. Values are evaluated in dependency order (a cycle names every parameter on it), each checked
  against its kind and its value set; `state_of` takes a state by its `when`, else by its 1-based place, else the
  default / the reference's own choice. The same module has `resolve_bp`, the value-set reader and writer
  (`300..2400 step 50`, `6, 8, 10`), `table_row`/`table_values` (matching an instance's values to a row),
  `ref_set_value`/`ref_set_state`/`ref_set_table`, and the editing operations the commands use.
  `cc_cad_geom::blockparams` is `BP_OPS` + `applyActs`: move, rotate, scale, mirror, stretch (the frame, the sagitta
  rule, an arc with one end in the frame keeping its height), array and polar array with the copy caps, set (a
  polyline's `x0`/`y0`/`b0`/…), label (`'W {W} x {D:1}'`) and show; arcs, circles, text and references take their new
  angle by adding, as the reference's `bpTx` does, so a parametric block never measures an angle back through
  `atan2`. It also has `grip_list`/`grip_drag` (linear, angle, flip, list; the value fitted to its value set),
  `ref_grips` (world coordinates on a turned and scaled reference) and `ref_grip_move`/`ref_flip`. `cc_cad_geom::blockmatch`
  is `blockmatch.js`'s matching rule: `same_entity` with the reference's tolerances (a line either way round, a
  polyline walked backwards with its bulges negated, angles modulo a turn, properties unless ignored), `find_repeats`
  (the rarest sized object as the anchor, the pattern point farthest from it, one similarity per landing, verification
  object by object, no object in two matches, the work cap and `partial`), and `decompose`.
  **Commands:** `BPARAMS` (BPM, BLOCKPARAMS) and `-BPARAMS` with the reference's prompts — Parameter (name, Remove,
  formula, kind), Visibility (new, Formula, Rename, Remove), State (New copying the default, Rename, Remove, When),
  Assign (Show/Hide/Free, in the block editor only), Reference (its own value or state) and Done — taking the block
  from the open block editor, a selected reference, or a typed name. `PBLOCK` (PARAMBLOCK, PBK) adds an action
  (Stretch, Move, Rotate, sCale, mIrror with `when`, Array, Polar), a grip (Linear with a direction and a change per
  unit, Angle, Flip, liSt over a parameter's values / a size table / a visibility parameter), a size table (columns and
  rows typed `name = v, v`) or a parameter's value set, and removes one. In BEDIT the edits belong to the editor and
  BCLOSE Save keeps them; outside, each edit is one undo step on the definition (a reference edit one on that
  reference). **Files:** the definitions, their objects' `bpk` keys and each reference's own values travel in
  0.12.1's own `CADCRAFT_BPARAMS` block as `CCBPR:<n>:` pieces (rebuilt from the drawing at every save, so no stale
  `meta` copy), through DXF R12/2000 and every DWG version; a reference is found by its space, its place among that
  block's references and its insertion point, so a reference another program moved drops its values instead of taking
  another's. `Doc::load` puts the payload back on the definitions and references and never keeps it in `meta`.
  Tests: 33 new: 11 model (cleaning field by field, the caps, instance cleaning, dependency order and cycles, states by value
  and place, value sets, table rows, reference edits, the list caps, editing refusals, payload round trip), 5 formula,
  6 driven-geometry, 5 matching-rule, 5 end-to-end command and 1 file-carriage test (DXF R12/2000 and every DWG
  version); behaviour was pinned by running `blockparams.js`, `paramblock.js` and `blockmatch.js` under node on small
  fixtures (the cleaning edge cases and caps, kind and value-set refusals, the state fallbacks, every action's output,
  the grip arithmetic, the table row match, the exact payload bytes, and the matching rule's matches/work counts).
  **Not done:** the PBLOCK grip handles on the canvas and the Properties › Custom rows (`crates/ui-egui`, the UI slice);
  the BPARAMS manager and its `block_params` host hook landed in S8a (`blockparams_ui.rs`), though it does not edit a
  reference's own values yet; `PBEXPORT`
  and the Library item format; `blockmatch`'s `planConvert`, `suggestPlacements` and `shapeSignature`, and with them
  the BCONVERT / BSEARCH / BREPLACE commands; `blockcopy.js`'s file form (`XBlock`) has no `bp` field yet, so copying a
  parametric block between drawings loses its parameters (the clipboard inside one drawing does carry them);
  `refChoices` (the menus a list grip opens) is UI work; and the formula module is a second L1 copy of `expr.js` that a
  future shared crate should replace in both `cc-part` and `cc-cad`. A spec gap: the reference's turns use its inline
  fdlibm kernels; here `cc_cad`'s parser and `cc_cad_geom`'s turns use the crate's fdlibm `jsin`/`jcos`, the same
  approximation but not promised bit-for-bit against V8 at non-multiples of 90°.
- **S6b the plotting window: the Plot dialog, the page setup manager, the preview and a multi-sheet plot are done; the
  plot style table editor and the other programs' plot settings are next.** `crates/ui-egui/src/plotdlg.rs` is
  `plot-ui.js` + `pagesetup-ui.js`: the Plot dialog has the reference's fields in its order — the sheet note, the page
  setup row (the named picker, Update, Manage… and the Save as new name), area and Pick, paper (the standard papers and
  the drawing's own sizes with their margins), orientation, scale, plot style table, line weight, pictures, and the
  centre/offset row — then the preview column and the foot (status, All sheets in one PDF, Open to print, Download
  PDF). The style picker replaces the 0.5 ink switch, as 0.12.1 has it, and the colour table is what makes a plot
  colour. `PAGESETUP` (PSETUP) opens the page setup manager: the list with each setup's paper, plot area and scale,
  table and the current marker, the where line for the open sheet or the model, Set current, New, Modify, Rename,
  Delete, the reference's full form (name, paper, orientation, area, window corners, scale, centre/offset, table, pen),
  the paper sizes a person adds with their margins, and its messages. Every action that changes the drawing is one
  `doc.change`/`set_meta` undo step through the `plot.setup.*` and `plot.ps.*` commands; a page setup of a person's own
  paper with no key can be read and plotted, though the form cannot make one (it offers the drawing's papers). `PLOT`
  now starts from the sheet's or the model's current page setup (`pagesetup.js`: "PLOT starts from the current one"):
  paper, area and window, 1:n or fit, centre and offset; a sheet keeps its own paper and takes the setup's table and
  pen. `cc_io_cad::plot::model_sheet_opts` is `modelSheet` with a page setup's paper, margins and offset, so the custom
  paper's margins and the offset show in the preview and the PDF (`model_sheet` keeps its old signature and
  behaviour). The preview draws the same display list the PDF does, through the chosen table: the sheet in white with
  the reference's 25 % shadow and 1 px frame, the view clip, fills and strokes with their alpha, points, the text
  background masks, and the text at its own height (the cap height over 0.718), line spacing, horizontal and vertical
  alignment and rotation; `preview_fit`/`preview_map` are pure and tested. All sheets in one PDF writes
  `to_pdf_pages` directly: one page per sheet at the sheet's own paper and orientation, a bookmark each, the sheet's
  own plot style table (the model's or the sheet's, else the dialog's) and the dialog's pen. A genuine S6a bug is
  fixed: `pagesetup::upsert` remaps the sheet map on a rename as the reference's manager does, not only the model. The
  catalog gained the `pagesetup.*` and `plotstyle.builtin.*` strings (0.12.1's own words) and the `dimx.*`,
  `dxf.save.*`, `etransmit.*` and `gisimp.*` keys earlier slices already printed, which the `lang_keys` gate found
  missing at HEAD. Tests: 14 plot-dialog tests (the defaults, the setup round trip, the form's validation, the custom
  papers, the manager's commands, the undo steps, PLOT from the current setup, the preview fit and corners, the style
  assignment and the two-page PDF read back), 1 new assertion in the page setup suite, and the `lang_keys` suite;
  `cc-ui-egui --lib` 298 passed, 0 failed, 1 ignored; behaviour was pinned by running `pagesetup.js` under node (the
  custom paper and its margins, the portrait turn, `setupFromState`, upsert/rename/clash) and reading
  `plot-ui.js` + `pagesetup-ui.js` for the fields, order, defaults and messages. **Not done:** the plot style table
  editor (the dialog's Edit tables… runs `PLOTSTYLES`, which still has no window and prints its note), writing
  `.ctb`/`.stb` files and the manager's Import (copy from a drawing), the 0.12.1 dialog's Download PNG / Download SVG /
  Print… and its printer box (only Open to print and Download PDF are here), pictures in the preview (the PDF takes
  them), a text's width factor and oblique/italic (height, alignment, line spacing and rotation are drawn), the
  other programs' plot settings (PLOTSETTINGS objects and LAYOUT plot-settings groups) on the file side, and the
  reference's per-sheet `layout.pageSetup` shape (this port keeps the sheet map inside one record, as S6a says).
- **S6a plotting round 2: named page setups, plot style tables and a PDF that carries layers — model, files and the PDF
  writer done; the Plot and Plot-styles dialogs and the page-setup UI are next.** `crates/io-cad/src/pagesetup.rs` is
  `pagesetup.js`: the setup record field for field (paper key or its own size, the long side first; orientation; area and
  window; 1:n or fit; centre and offset; style; pen; `fromFile`), its cleaning and caps (200 setups, 100 papers, the
  64-character name rule, a custom paper 10–20 000 mm a side with margins below half the short side, a window with no
  rectangle or an unknown area falling back to extents, a scale of 0 or ≥10⁹ as fit, a pen outside 0.01–5 mm as 0.25),
  `upsert` keeping a rename's place and refusing a name without case, `remove`, `copy_from` (the reference's " (2)" and
  the custom paper coming along), `paper_for` turning a portrait paper a quarter **and its margins with it**,
  `sheet_options`, and the current setup of the model or a sheet. The record travels in the drawing's own block
  `CADCRAFT_PAGESETUPS` (`CCPAGESETUPS:<n>:` pieces; the fourth row of `layerstates_file::META_BLOCKS`) through DXF R12,
  DXF 2000 and every DWG version, cleaned and capped on the way in. That work also fixed a latent carriage bug: a DXF
  reader trims every 1000 string, so a cut beside a space ate it — the payload's spaces are now written `\u0020` (JSON
  reads them back), which also repairs layer-state and layer-filter names with spaces. Difference from 0.12.1: the
  reference keeps each sheet's choice on the layout (`layout.pageSetup`) and the whole record inside the plot style
  block's `CCPLOT` payload; here the sheet map is part of the record so it rides one block, with the same semantics.
  `crates/io-cad/src/plotstyle.rs` is `plotstyle.js` + `stb.js` + `ctb.js`: colour tables (255 ACI pens) and named
  tables (styles, `Normal` first), their cleaning and caps (50 tables, 255 styles, 40 lineweights, reserved built-ins),
  `aci_of` (the smallest ACI wins, as the reference's 255→1 map overwrites: 1 and 10 are both `#ff0000`), `apply_pen`
  (an explicit colour, gray, screen blend, a pen's lineweight snapped to the table's own list, cap and join),
  `pen_of` / `set_pens` / `pen_style_of`, `style_of` (an unknown named style is `Normal`; an object's unknown style
  falls back to its layer's style, which is what `namedDoc` + `namedEntities` do), object styles from
  `CADCRAFT_PSTYLE` xdata and layer styles from `pstyle`, and reading real `.ctb`/`.stb` bytes (the header search for a
  zlib body, `parseBlocks`, `penFromValues`, the 8 MB/16 MB caps). Only the reader is ported; the table *writer* is not.
  `display_list_with` feeds the table's pens into strokes, fills, texts, points and masks (and carries the pen's cap and
  join); the walk reports each object's layer and named style (a `WalkOut` seam, `WalkOpts.object_style`), and a layer's
  `pstyle` now survives `Doc::load` (unknown layer keys are kept in `Layer.extra`). The PDF writer (`plot.rs`) writes
  layers as optional-content groups exactly where the reference does: only when a sheet uses two or more drawing layers,
  PDF 1.5, `/OCProperties` in the catalog, each page's `/Properties`, `/OC /OCn BDC … EMC` round each object's marks, and
  the `/OCG` objects last (one per layer name, first-use order). Pen end and join styles are written as `J`/`j`; text
  stays real Helvetica `Tj` (never outlines); the MediaBox is the paper in points with the orientation applied; and the
  multi-page path (one page per sheet, its own size, a bookmark each) was already there and is now tested with an A3
  landscape and an A4 portrait sheet. **Commands:** `PAGESETUP` (PSETUP) and `PLOTSTYLES` (STYLESMANAGER, PSTABLES) are
  registered with the reference's lines and host hooks (`page_setup`, `plot_styles`); 0.12.1's commands only open the
  dialogs, so that is all they do here too. Tests: 8 page-setup, 9 plot-style (including the reference's own
  `tests/data/site.ctb` and `site.stb`, written by `writeTable` in the `cadcraft-v0.12.1` worktree, which pinned that a
  gray pen is written as its gray colour and a lineweight as an index — 0.35 in a `[0.13, 0.25, 0.5]` list reads back
  0.25), 6 new plot tests and 2 engine end-to-end; `cc-io-cad` 45 unit + 69 integration and `cc-engine` 55 + 82 green,
  clippy clean. Behaviour was pinned by running `pagesetup.js`, `plotstyle.js`, `stb.js` and `ctb.js` under node
  (cleaning edges, the portrait margin rotation, the screen/gray/snap arithmetic, the ACI order, the named-style
  fallback, and the files). **Not done:** the plot-style table editor (S6b added the PAGESETUP manager, the Plot
  dialog's page-setup row and PLOT's start from the current page setup); the other programs' side of the carriage
  (`setupToFile`/`setupFromFile`/`setupsFromFile`:
  named PLOTSETTINGS objects and LAYOUT plot-settings groups in DXF/DWG) — only our own block travels; writing
  `.ctb`/`.stb` files and the Import button; a pen's linetype and hatch fill style are read and kept but the plot applies
  only colours, lineweights and cap/join; `usedColors`; PDF underlays and pictures in layers (a picture is grouped, an
  underlay has no reader here); shared-block forms (`plotblocks.js`); embedded fonts for non-WinAnsi text; and the point
  cloud.
- **S10 files round 2: pack, GIS import, the saved view and the `.dwl`/`.dwl2` pair — model and files done; the
  dialogs and the window are next.** `crates/io-cad/src/etransmit.rs` is `etransmit.js`: the drawing and, in turn, the
  drawings it links, its pictures (IMAGEDEF), PDF/DWF/DGN underlays, the fonts its text styles name and the plot style
  tables its layouts name, with paths made relative inside the copies and a report text; a drawing whose paths already fit
  is copied byte for byte, and the drawing on disk is never touched. The path rules are the reference's
  (`normPath`, `relativeRef` = `".\sub\a.dwg"` / `"..\a.dwg"`, the `XRefs`/`Images`/`Underlays`/`Fonts`/`Plot
  Styles` folders, a picked file under its kind) and the report's sections are its keys. A missing file is listed as hard
  (an xref, picture or underlay) or soft (a bare font name) and never silently dropped. `crates/io-cad/src/zip.rs` is the
  reader/writer: the writer is `sheetset-archive.js`'s (UTF-8 names, CRC-32, stored or raw-deflated whichever is smaller)
  and the reader is the port's own hardening — 10 000 entries, 200 MB an entry, 512 MB together, a 1000× expansion
  cap, and a name refused before use when it is empty, absolute, a drive letter, has a backslash or a `.`/`..` component,
  or holds a control character. Deflate is zlib-rs at level 6, so the bytes differ from the browser's
  `CompressionStream('deflate-raw')` while the contents, CRC and sizes are the same. Tests: 5 zip unit, 2 etransmit unit
  and 6 integration (a picture + xref pack → unzip → reopen with the same references and the original untouched; a
  missing file reported; a picked file; a no-op second pack; zip-slip and size/ratio bombs refused). **GIS import:**
  `crates/io-cad/src/geojson.rs` is `geojson.js`'s reader (FeatureCollection / Feature / bare geometry /
  GeometryCollection, one layer per kind, the old `crs` member, field types from the values, the notes and caps),
  `shapefile.rs` is `shapefile.js`'s reader plus `dbf.js` (Point/MultiPoint/PolyLine/Polygon and Z/M variants, M dropped,
  MultiPatch refused, the shapefile ring rule, a `.dbf` through encoding_rs), and `gis_import.rs` is `gis-import.js`
  (the plan: points → POINT or an insert of `GIS_<layer>`, lines → one polyline per part, areas → one closed polyline per
  ring; `CCGIS` xdata `layer=…`/`name=value`; attribute blocks; the 500-layer, 250-character and `CCGIS` rules; one
  `Doc::change`). Tests: 2 geojson + 2 shapefile unit and 6 integration (a small GeoJSON of points/lines/polygons to the
  right entities, a hand-written point shapefile with two records and a `.dbf`, malformed short/header/cut/MultiPatch
  input refused, a geographic file without a target not imported). **Saved view:** `crates/io-cad/src/viewstate.rs` is
  the record (`clean`, `toValue`, `SHEETVIEW:cx|cy|h|name` strings, `viewStateFromRecords` of the first `*Active`
  record); `dxf_read`/`dwg_import` put it in `doc.meta.viewState` and `dxf_write`/`dwg_save` write it as the *Active
  record's centre 12/22 and height 40 plus CADCRAFT xdata, through R12, 2000 and every DWG version; `cc_engine::savedview`
  is the Open policy (`openView` = restore/extents, `saneView`'s extent touch and size bounds, `zoom = view.h / vs.h`, a
  sheet open on load keeps the model view for the way back). Tests: 2 viewstate unit + 3 file round trips, 4 savedview
  unit. **Locks:** `cc_engine::foreign_lock` is `foreign-lock.js` for the pair other DWG programs write: `Plan.dwg` →
  `Plan.dwl` (three text lines) and `Plan.dwl2` (the `<LockFile>` XML), a tolerant reader under the usual element names,
  `ours` told apart by `<Application>CadCraft</Application>`, `judgeForeign` (none/other/ours/unreadable), and the keeper
  (`look`/`take` with force keeping a foreign pair untouched, `release` only when still ours, `releaseAllNow`, `sweep`);
  a local zone offset is passed in, never read. Tests: 4 unit. The engine commands `ETRANSMIT` (ARCHIVE, ETR) and
  `GISIMPORT` (GIS, SHPIN) are registered and print the reference's "not available here" line when the host has no dialog
  hook; 3 end-to-end. `cc-io-cad` 45 + 46 and `cc-engine` 55 + 80 green, clippy clean. **Not done:** the ETRANSMIT /
  GISIMPORT dialogs and the folder/file pickers (host hooks `open_etransmit` / `open_gis_import`, default absent; the
  window slice owns them), and the saved sheet views are read but the window has no per-sheet view map to apply them. The
  port's coordinate-system catalog is a small fixed table (WGS 84, UTM zones, the common projected systems); there is no
  projection or datum mathematics, so a source and a drawing system that differ are refused with a note instead of a
  wrong number (a caller can pass `PlanOptions::transform`). The `.dwl` time parser takes ISO and day/month/year forms,
  not month names. Our own `.cclock` lock and `WHOHAS` (0.12.1's `drawing-lock.js`) are **not** ported in this slice: the
  task names the foreign pair, and the reference has both. One port change outside `io-cad`: a single `*Active` record
  with a view height or centre (`cc-io-dwg`'s writer) is no longer discarded as "not a split screen", because the saved
  view is one record. Commands were pinned under `node` where they could run (`etransmit.js` path/scan/report behaviour,
  `geojson.js`/`shapefile.js` readers, `viewstate.js` clean/sane/sheet strings, `foreign-lock.js` encode/parse/judge);
  `gis-import.js` itself needs `proj4`, which the worktree does not carry, so its plan was pinned from the source and the
  reader tests.
- **S4a associative dimensions and the text grip: model, commands and tests done; the file side and the panels are
  next.** `crates/cad/src/dimassoc.rs` is `dims-assoc.js`: the token an object carries in `e.xd.CADCRAFT_DSRC`
  (`[[1000, tok]]`), a dimension's `assoc` record (`{ p1|p2|c: { t, g }, o: { t } }`), the named features an object
  offers (a line's `p1`/`p2`/`m`, a polyline's `v<i>`, an arc's `c`/`a0`/`a1`/`m`, a circle's `c`, a
  point/insert/text's `p`), `host_at` with the reference's hair (`1e-6 * max(1, |x|, |y|)`, ten times at a snap) and
  its exclusions (dimensions, multileaders, viewports, hidden objects), `reassociate` (points go to the feature at
  once; a radial dimension rides the whole circle/arc through `on_curve`/`curve_fits`) and `disassociate`. The update
  rules are the reference's, in its order: the object moves → the tied points follow, and the dimension line comes
  along when every tie moved the same way (a linear/aligned dimension needs both, an ordinate one, a radius its three);
  a tied point dragged by hand in the same step ends that tie only; the object erased ends the tie; a copied object
  gets a token of its own and a copied dimension ties to the copy at its point. `install()` puts it on the drawing's
  change path (`dimAssocHook`), so a follow is part of the MOVE's own undo step; the engine installs it in
  `Engine::new`. A file's `assoc` is hostile input and is cut to the four link keys, a 1–40 character `[A-Za-z0-9_-]`
  token and the file side's feature-name shape (at most four links). **The commands** are `DIMREASSOCIATE`
  (DRE/DIMREASSOC), `DIMDISASSOCIATE` (DDA/DIMDISASSOC) and `DIMTEDIT` (DIMTED) with 0.12.1's prompts and lines
  ("Specify first extension line origin on an object (Enter keeps it)", "Select arc or circle (Enter skips this
  dimension)", "Dimension text [Left/Right/Center/Home/Angle]", "Tied {n} dimension points to objects. They follow
  when the objects move.", "Freed {n} dimensions from their objects ({skipped} were not tied).", "{n} dimensions are
  not linear or aligned: their text stays where the style puts it."). **The text grip** (`dimtext-grip.js`) is in
  `cc-cad-geom`: `dim_line_points` (with the reference's oblique branch), a finite `tp` puts the drawn text centred on
  it and leaves the dimension line whole, `grips` shows `loc` away from the text (the end of a linear/aligned
  dimension line, a fifth of the way along an angular arc) and appends the `tp` grip, and `grip_move` stores a dragged
  `tp`. Tests: 14 in `cc-cad`, 4 in `cc-cad-geom` and 5 end to end in `crates/engine/tests/commands.rs` (a tie plus
  MOVE plus UNDO; DIMTEDIT's five options over a `tp`/`just` a file brought; DIMDISASSOCIATE then MOVE; a radius
  dimension's curve path and its "not linear or aligned" message); `cc-cad` 49, `cc-cad-geom` 21 and `cc-engine`
  142 (47 unit and 95 integration), 212 in all, green. **Spec gap:** 0.12.1 has no `DIMASSOC` command — `$DIMASSOC` is only a
  saved DXF header variable (`dxfver.js`) — so none was invented. **Not done:** plan2d's wall centre-line features and
  `tieToWalls` (plan2d is not part of this port, so an insert offers only its point and a `wt…` feature resolves to
  nothing); DIMBREAK's automatic gaps (`brk.auto` of the same hook) and DIMSPACE / DIMJOGGED / angular text placement
  / the decimal comma, which are S4b; carrying `assoc` and `tp` through files (0.12.1's `CCDIMX:` xdata in
  `dims-file.js`, `io-cad` is out of this slice), so they live in the drawing for the session until the writers carry
  them; and the Properties panel's Associative switch (`propdefs.js`, `crates/ui-egui`).
- **S5 DXF versions: done.** `crates/io-cad/src/dxfver.rs` is `dxfver.js` (the 2000–2018 table with AC1015–AC1032, the
  Save-as ids, UTF-8 text from 2007, gradient hatches from 2004, BLOCK_RECORD 280/281 from 2007, and the header
  variables each release adds — with `$XCLIPFRAME` changing from a 290 true/false group to a 280 0–2 group in 2010 and
  `headerMinVersion`). `dxf-binary.rs` is `dxf-binary.js`: the 22-byte signature, the wide and 1-byte-code group
  streams, every group-code type, exact doubles, the header's code page and UTF-8 rule, cut files strict or tolerant.
  `dxf-keep.rs` is `dxf-keep.js`: `scan_keep` (entities of types the reader has no handler for, in the block or sheet
  they were in; the OBJECTS it has no use for, reached through the root dictionary; CLASS records; linetypes with shapes
  or text; named VPORTs; tables it has no use for; header variables it does not write), `plan_keep` (a record of a type
  newer than the version saved, or whose owner is gone, is dropped; a pointer to one of our own records is renamed) and
  `emit_raw`. A raw NUL in a string is written as `\U+0000`, the text form's own escape, not substituted: the
  reference's ASCII path writes a space, but its writers never put a raw NUL in a string and a substitution would lose
  the value; the escape reads back as the same NUL (tested through text and binary saves). `write_dxf2000` grew `opts.version`/`opts.no_keep` and `write_dxf_version(doc, version, binary)` saves
  2004/2007/2010/2013/2018 in text or binary; `read_dxf` stores what it does not model in `doc.meta.dxfKeep`, and
  `import_bytes` opens a binary DXF. Tests: 18 new unit tests (`dxfver` 3, `dxf_binary` 7, `dxf_keep` 8) and 10 in
  `tests/dxf_versions.rs` (a text round trip per version, the header per version, UTF-8 vs `\U+` escapes, three binary
  round trips plus `import_bytes`, an unknown MESH/class/XRECORD kept across two saves, a 2004 save leaving the
  2010-only MESH out and saying so, `no_keep`, every `save_bytes` id, and a NUL in a text value through both a text and a binary save); `cc-io-cad` 32 +
  10 + 6 + 5 + 9 green, clippy clean. **Not done:** an opened file's entity handles are not remembered on the modelled objects (0.12.1's FX.240), so
  an extension dictionary owned by a *known* entity is left out (an unknown entity keeps its handle and its dictionary);
  the page setups, PDF underlays, scale lists, groups and geo objects the 0.12.1 writer regenerates are still not
  ported; and the Save-as version picker is window work, not files.
- **S2 layer filters: model, command and files done; the panel bar is next.** `cc_cad::layerfilters` is
  `layerfilters.js` (a rule: name pattern with `*`/`?`, colour as ACI or `#rrggbb`, linetype pattern, on/frozen/locked/plot
  true/false/any; cleaning and the 200 cap; matching where a missing linetype is Continuous and a missing colour 7;
  save/replace/rename/delete in `doc.meta.layerFilters` as one undo step each; `visible_by_filter` for the filter in use,
  which is window state as in 0.12.1). `LAYERFILTER` (LF) / `-LAYERFILTER` puts it on the command line — 0.12.1 has it
  only in the Layers panel's filter bar, and the command says so — and the rules travel with the drawing through block
  `CADCRAFT_LAYERFILTERS` (the payload module is now a table of 0.12.1's own records, so DXF and DWG carry each one).
  Tests: 6 in `cc-cad`, 1 unit + 1 end to end in `cc-engine`, 1 round-trip over DXF R12/2000 and every DWG version in
  `cc-io-cad`. The Layers-panel bar is there too (`crates/ui-egui/src/layerfilters_ui.rs`): the drop-down (All layers or
  a saved filter, which narrows the layer list through `visibleByFilter`), the funnel that opens the rule form (name,
  names, colour, linetype, and the four Any/Yes/No switches; Save/Delete/Close typing the `LAYERFILTER` prompts, so each
  is one undo step) and 0.12.1's "n of total layers match" count; 2 tests. The filter in use is window state, as in the
  reference - opening a drawing starts on All layers.
- **S3 selection upgrades: model ported, the prompt flow and the cycling list are next.** `cc_engine::selectpoly` is
  `selectpoly.js`: `poly_kind` (WP window / CP crossing, anything else nothing), `poly_hits` (a closed polygon of 3+ points
  tested through the lasso's own hit test, which is 0.12.1's `lassoHits` call), `cycle_items` (a row per id the drawing
  still has: type, layer, label) and `cycle_step` (wrapping, both ways, an empty list at 0). 4 tests, `cc-engine --lib`
  45 green. **At the prompt:** `WP` and `CP` are hidden options of every "Select objects" (so `?` lists them); they take
  corners until Enter, `U` undoes one, refuse fewer than three ("A polygon needs three points. Nothing selected."), and
  the polygon is kept as a `SelWin::Poly` so STRETCH treats a CP as its crossing polygon. A window polygon holds an
  object **wholly** — an edge through it excludes it (found the hard way while porting: the first test polygon had its
  edge on the line's start and correctly selected nothing). End-to-end test over ERASE with both keys. **Open:** the
  clicking-through-overlaps behaviour and the list at the pointer, and `PICKSTYLE`.
- **S9 XDLIST / XDATA / REGAPP: model and commands done; the file's application table and the LISP side are not.**
  `cc_cad::xdata` is `xdata.js`: registered applications in `doc.meta.regapps`, an object's extended data in
  `Entity::extra["xd"]` (by application, in file order, with the reference's kinds — text, layer, handle, point, real,
  integer, long, control brace — its 255-character text/layer bound, the -32768..32767 and 32-bit integer ranges, the
  1-to-31-character application name and the `checkName` class, and the 16 KB measure `SIZES`), plus add/list/edit that
  assume a `doc.change`. The measure is the reference's: run under node, 0.12.1 prints "16349 bytes of extended data
  still free" for ALPHA `[1070, 3] [1040, 1.5]` + ZED `[1000, "z"]`, and the port's `room` gives the same. The commands
  are `XDLIST` (XDL), `XDATA` and `REGAPP`, registered beside the layer commands: `XDLIST` prints exactly what 0.12.1
  prints ("Line 1: 16349 bytes of extended data still free", "Application ALPHA: 2 items, 21 bytes",
  "No extended data on the 1 selected objects."), `XDATA` takes A/R/E/X/L (default A) and S/R/I/L/P/A/H/B/E/D items
  (default D, S when empty), `REGAPP` lists, adds and answers `had`, and the refusals (readonly, name, braces, bad
  layer/handle/integer, locked) are the reference's. Tests: 10 in `cc-cad` (the model) and 5 end to end in
  `cc-engine/tests/commands.rs`, one of them a DXF R12 save/open round trip of text, real and integer items.
  **Not done:** the drawing's registered names do not travel — `cc-io-cad` reads no APPID table into
  `doc.meta.regapps` and writes none, so after a save and open `XDLIST` still lists the data but `REGAPP`'s list is
  empty (the next `XDATA` edit registers the name again); the model's file-side helpers (`itemsIn` / `itemsOutDxf`, a
  point as its three groups) and LISP's `-3` group (`entget` / `entmod` / `entmake`, `regapp`, `xdroom`, `xdsize`,
  `mergeApps`, `appsFor`) are not ported, because saving and opening go through S5's `props_xdata` /
  `props_from_xdata` (`cc_io_cad::props`) instead; and `XDLIST` does not synthesise the CADCRAFT* records the object's
  fields will write (`ownOf`), only the own records the object already carries. **Kept from the reference:** 0.12.1 has
  no `-XDATA` and no Properties-panel xdata editor (its `toolbar.xdata` string has no module behind it); `XDATA`
  registers the application *before* validating the items (a failed braces edit still adds it); remove-item past the
  end reports the removal and changes nothing. One engine difference: the port folds the registration and the edit of
  one command into its single undo step, where 0.12.1's two `doc.change` calls are two steps.
- **S4b dimension edits: done; the file side and the settings switch are next.** `cc_cad_geom::{dimspace, dimjog,
  dimbreak, decimalcomma}` are `dims-ors.js`'s operations. `dimspace::plan_dim_space` is `planDimSpace`: a linear or
  aligned base spaces the parallel rows on each side at 1, 2 … × the spacing (0 lines them up; Auto is twice the base's
  text height, `2 × txt × scale`), an angular or arc-length base spaces by radius about the same vertex, and a base of
  another kind or a spacing that is not a finite distance gives the reference's refusal. `dimjog::curve_under` /
  `jogged_dim_of` make DIMJOGGED's `{ kind: 'jogged', c, p1, p2, loc }` (the true centre, the point on the curve, the
  shown centre, the jog), measured and written like a radius (`R…`); the drawing (arrow, two runs, the jog at
  `JOG_ANGLE` of 45°, the text at the end of the first run) is in `dims::dim_geometry`. `dimbreak` is DIMBREAK and
  dimkinds.js `applyExtras`' break half: the `brk` record (`{ auto?, gap?, au: [[part, f0, f1], …], man: … }`, the
  part index counting the lines/arcs `dims::dim_raw_parts` builds in the reference's order), `break_gap` (the record's
  own positive gap, else 1.5 × the text height), `break_cuts` (where the cuttable lines cross the other visible
  objects), `manual_cut` (the nearest line to the first point), `with_breaks` (auto replaces `au` and keeps `man`; a
  hand cut is added and an auto dimension stays automatic) and `without_breaks`; the gaps are taken out of the raw
  parts before the style, as the reference does. **The automatic gaps stay true:** `cc_cad::dimassoc`'s change hook
  takes an `AutoBreakHook` (`install_auto_breaks`), and `cc_cad_geom::dimbreak::refresh_auto_breaks` — installed by
  `Engine::new` beside `dimassoc::install` — works every `brk.auto` dimension's gaps out again on each change (bounds
  culling, the reference's 4 000 000 dimension × object cap, the record's `gap` and `man` kept, an update only when the
  gaps changed), in the same undo step as the move. **Angular text placement** is the style's `atxt`: 0 (the default)
  centres the text on the arc and breaks the arc round it, 1 puts it outside, 2 inside; the extension-line rule is now
  0.12.1's (only where the dimension arc passes the end of a leg, not back along it). **The decimal comma** (ORS2.7) is
  `decimalcomma::{number_text, point_text, typed_text}`: a number/distance/angle prompt reads `2,5` as 2.5, a point
  prompt reads `x;y` with a decimal comma in each part (`2,5;3,5`), polar stays `2,5<90`, with the cursor boxes off a
  lone `a,b` is still x,y, and a text prompt keeps its text as typed. The engine owns the switch (`State.decimal_comma`,
  `Engine::set_decimal_comma`) and applies the rule in `Shared::text_act`; the Settings-dialog radio is not wired (the
  window is outside this slice). **The commands** are `DIMSPACE`, `DIMJOGGED` (DJO/JOG) and `DIMBREAK` (DBREAK) with
  0.12.1's prompts, defaults and lines ("Select base dimension", "Enter spacing value or Auto", "That is not a spacing.
  Type a distance (0 lines them up) or Auto.", "None of those dimensions is parallel to the base dimension.", "Select
  arc or circle", "Specify center location override", "Specify jog location", "Dimension text = {v}", "Break where other
  objects cross [Auto/Manual/Remove]", "Added {n} breaks to {d} dimensions.", "Removed the breaks from {n} dimensions.",
  "Manual breaks work on one dimension at a time. Select one dimension.", "The two points are at the same place on the
  dimension."). Tests: 17 unit in `cc-cad-geom` (spacing 4, jog 3, break 7, comma 3) and 7 end to end in
  `crates/engine/tests/commands.rs` (spacing, its refusals, the jogged radius, auto break/remove, manual break, the
  automatic gaps following a MOVE, the comma rule). **Not done:** `brk` (and `jogf`/`insp`) do not travel through
  `io-cad` yet — 0.12.1 keeps them in `CCDIMX:` xdata (`dims-file.js`), which is S5b — so they live in the drawing for
  the session; the reference's break refresh runs on `Doc::change` only once the engine (or a caller) installs the
  hook, where `dims-ors-cmd.js` installs it when the commands load; and the break/jog/inspection Properties and
  settings controls are window work.

- **S1 layer states: done.** `LAYERSTATE` (LAS) and `-LAYERSTATE` with the reference's prompts (`?` list, Save,
  Restore, REname, Delete, DEscribe; the property words incl. `off`/`freeze`/`lw`/`plotstyle`, prefix matching and
  `all`), over `cc_cad::layerstates` — the record in `doc.meta.layerStates` in 0.12.1's shape, a restore as one undo
  step, the current layer kept on and thawed, a lost layer listed not made again, `offOthers`. `LAYERSTATE` hands over to
  the window's dialog when the host has one (`Host::layer_states`). The states travel in the file: block
  `CADCRAFT_LAYERSTATES` (chunked `CCLAYERSTATES:<n>:` xdata), round-tripped by DXF R12, DXF 2000 and every DWG version
  (0.12.1 uses its classes block; ours is an unreferenced block, as `CADCRAFT_PARAMETRIC` and `CADCRAFT_3D` already are).
  The window has the Layers-panel drop-down and the dialog (`crates/ui-egui/src/layerstates_ui.rs`, built from the
  engine's own prompts so each action is one undo step), and 0.12.1's words come from
  `assets/lang/cadcraft/0.12.1/en.json` laid over the frozen 0.5 catalog (the Serenity app embeds the same pair).
  Tests: 8 in `cc-cad`, 3 end to end in `cc-engine` (prompts, dialog hand-off, list/delete/missing name), 1 file
  round-trip in `cc-io-cad`, 4 in `cc-ui-egui` (the lines each dialog action types), and `cc-ui-egui --lib` 282 green.


Last updated 2026-12-05 · Change: S8c the "I'm new…" guided tour (SER229–SER231: the five-step model and shared memory, the overlay and ring, the Help / start-screen / first-run openings; 14 new tests, 379 passed / 1 ignored, `lang_keys` 3/3); S5 DXF versions 2004–2018 (text and binary, unknown objects kept, 28 new tests); the last 0.5 exceptions closed (closeb: M4.63 several drawings open with tabs and Tile; M6.39 ModelCraft pictures beyond 34 a scene; M6.40 the film's VP8 inter frames; M14.9 DetailCraft's clipboard between windows; M16.18 local-time dates in the sheet-set archive, LISP CDATE, the sun menu, APPLOAD's history; M3.11 0.5's words for saves, imports and the sheet view's status; M17.20 panel fields fill their column, dialog feet at the right from the first frame); S.16–S.17 (DetailCraft's state held as compact records: open + build 1.1–1.4× V8 fully warm at 100 runs, 1.6–5× at 5–20; ModelCraft's numpad with Num Lock on on the desktop and the loupe's marks cut at its edge (M6.38); PartCraft's move / turn gizmo (M13.14), ModelCraft's numpad views from the keyboard and the touch loupe (M6.37), the point cloud's overscan, provably the redraw (M4.62); M6.36 (a terrain grid's Fix out of memory: fixed) and S.15 (DetailCraft's model read typed: open + build 1.2–3.6× the JS at 5–20 runs, 0.73–0.93× against V8 fully warm at 100); speed S.9–S.14 (CadCraft's full display build, the DWG view's Properties, ModelCraft small files, the 3D tab's PRESSPULL, point cloud colours and slices, BimCraft's residential tools timed: all at or above the 0.5 JS); Studio Live's last 0.5 pieces (M16.17: host handoff, one-time codes, CadCraft's cursors / selections / holds / padlocks, the same-file join; the browser edition's LAN joiner blocked by WebGPU's secure context); BimCraft finished (M7.20–M7.24: the Build menu's residential tools, terrain / pad / paving, Sheets, Takeoff, equipment schedule, credits; sign-in and Check for updates stay web-limited); ModelCraft finished on main (M6.27–M6.35: film, render lamps and glass, entourage, pictures as textures, terrain, starter library, modeler keys, view marks, Settings › ModelCraft, view cube, touch, m3d_tools fuzz finds); BimCraft Library panel, swap / update, copy / paste of placements and elements (M7.18–M7.19); BimCraft library item adapters (M7.17); residential sync (M7.16); owner decisions (add-ons out of scope; map servers and grid downloads web only); the 0.7 look (M17: theme, Archivo, app bar, CadCraft's window, the start screen; CadCraft's split panes, corner indicator, My tools with CUIx, SHEETSET on the web (M4.57–M4.60); BimCraft's DWG view extras in the viewer: equipment schedule, 3D with picking and section, dynamic blocks, similar-name pictures, the desktop project folder, help reader context (M3.9–M3.10); CadCraft drafting (M4.52–M4.56: dense linetypes on screen, view cube steps, Settings › CadCraft and the Properties head, input styles, LWDISPLAY); CivilCraft speed (M11.23–M11.25: point files, GeoJSON read / write, GIS import / export faster than 0.5); the viewer's details, Settings, help panel, es-MX in every app (M3.6–M3.8); CivilCraft's remaining 0.5 pieces (M11.18–M11.22: superelevation, drainage, legal descriptions, settings, import dialog, draft bar, drive / sun, GIS layers and export, coordinates, map layers); point clouds under the drawing (M4.50) and SWBOUT (M4.51): the command table is complete; CadCraft's 3D tab at parity under random 3D input, model read with the file, view cube compass, touch (M4.27–M4.29); web speed (M15.3: web allocator, V8 trig in the display list); recovery copies and Recover your work? (M4.46); CadCraft's ribbon, toolbar and menus (M4.45); CadCraft's LISP (M4.40); Plot Open to print, Properties sections, window settings, lasso, VIEWBASE, SHEETSET (M4.30–M4.34); CadCraft's 3D tab (M4.25–M4.26); GeoTIFF tiles under one pixel refused (civil_raster fuzz timeout, M11.17); 3D commands and the 3D model in files (M4.24); constraints and parameters (M4.23); LIBRARY, INSERT File / Library (M4.22); PUBLISH and pictures in plots (M4.21); ModelCraft scenes' Play (M6.26); ModelCraft Render a picture (M6.25); ModelCraft Lights panel (M6.24); ModelCraft material textures (M6.23); speed S.4–S.8 (XATTACH, whole-drawing edits and undo on Carey, TakeoffCraft copy + paste, ModelCraft undo); ModelCraft sun shadows (M6.22); ModelCraft components that stretch (M6.21); local-time dates in every ported writer (M16.8); GeoTIFF reads capped at 1 GB (civil_raster fuzz OOM, M11.16); speed S.1–S.3 (marked PDF, section sheets PDF, 3D GLB faster than 0.5); ModelCraft solids, storeys, drawing axes (M6.20); ModelCraft copy / paste, duplicate, flip, 3D text (M6.19); TakeoffCraft 3D view (M9.23); TakeoffCraft revisions (M9.22); TakeoffCraft typical groups and markups (M9.21); TakeoffCraft arcs / circles, corner drags, multi-select, clipboard (M9.20); MarkupCraft BCF, compare overlay / line-up / sets (M9.19); MarkupCraft cut-outs, spaces, legends, links, punch list (M9.18); MarkupCraft picture / signature stamps and tool chest (M9.17); MarkupCraft clipboard, Markups list, replies, sheet rename, Pages menu (M9.16); visibility states in BEDIT (M4.20); pictures (M4.19); linked drawings and XCLIP (M4.18); BimCraft library items placed from the plan (M7.15), plan grips (M7.14); UCS and view turns, POLARANG, COUNT (M4.17); sheets and viewports, named views (M4.16); clipboard, QSELECT / SELECTSIMILAR / FIND, UNITS (M4.15); CivilCraft sheets, mass haul, WL.20 / WL.23, Properties edits, lasso (M11.11–M11.14); drafting edits share each object's extra data (M4.14); drafting commands, Properties panel and plotting (M4.10–M4.12); ModelCraft panels (M6.17); per-app gaps below. Ranked; shrink as features land.

1. **Drafting vs 0.5** (after M4.10–M4.12). 0.5's command table (`commands.js`, `layertools.js`, `propcmds.js`,
   `pcommands.js`, `commands3d.js`, `pictures-cmd.js`, `xclip.js`, `cloud-cad.js`, `flatview.js`: 190 commands), ranked by
   everyday use. **In, at kdiff parity** (same prompts, printed lines, previews, drawing, undo labels): LINE … ZOOM (M4);
   HATCH (pick-inside boundaries with islands, Select objects, pattern / scale / angle), DIMLINEAR DIMALIGNED DIMANGULAR
   DIMRADIUS DIMDIAMETER DIMCONTINUE DIMBASELINE, DIMSCALE DIMTXT DIMASZ DIMDEC DIMGAP DIMEXE DIMEXO DIMLUNIT, FILLET
   CHAMFER (polyline, trim, multiple, Shift), EXPLODE, STRETCH, ARRAY ARRAYRECT ARRAYPOLAR, BREAK BREAKATPOINT, LENGTHEN,
   JOIN, MATCHPROP, XLINE RAY, MTEXT, REVCLOUD, MLEADER, TEXTEDIT, BLOCK ATTDEF INSERT BEDIT BCLOSE PURGE, DUPLICATE
   SELECTALL DESELECT SELECT, DIST AREA MEASUREGEOM ID LIST, LAYISO LAYUNISO LAYOFF LAYFRZ LAYMCUR LAYON LAYTHW LAYMRG
   LAYDEL RENAME LINETYPE LTSCALE LWEIGHT, PROPERTIES PROPERTIESCLOSE QPMODE, PLOT (M4.10–M4.12); COPYCLIP CUTCLIP
   COPYBASE PASTECLIP PASTEORIG (one clipboard for every drawing the window opens; Ctrl+C / X / V, Ctrl+Shift+V), QSELECT
   SELECTSIMILAR FIND (with the window's Quick select and Find and replace dialogs), UNITS (M4.15); LAYOUT MVIEW VPORTS
   MSPACE PSPACE VPLAYER VIEWLABEL NAMEDVIEW, the sheets they make saving byte-identically in DWG 2000–2018, DXF 2000 and
   DXF R12 (M4.16; in the window MSPACE shows the model through the viewport's window, and VPORTS in the model says split
   panes are the browser's). UCS PLAN TURNLEFT TURNRIGHT TURNWORLD, LWDISPLAY POLARANG, COUNT (M4.17; the window turns
   its view to the UCS and has polar tracking on F10; LWDISPLAY says lineweights on screen are the browser's: the window
   draws one width). XATTACH XREF XCLIP (M4.18; clipped references clip on screen, in plots and in extents; a linked
   drawing comes through the window's file picker). IMAGEATTACH IMAGE IMAGECLIP (M4.19; pictures draw in the window and
   the viewer, PNG and JPEG). BVSTATE BVHIDE BVSHOW (M4.20; BEDIT opens a dynamic block on one of its visibility states,
   BCLOSE keeps it dynamic and its references follow renamed and deleted states). PUBLISH (M4.21; pictures plot,
   with the Plot dialog's dpi cap). LIBRARY, INSERT File and Library (M4.22; the Library panel has Files… and the
   credits; LibraryCraft, other feeds and the Standard parts are getcadcraft.com's). The parametric set: GEOMCONSTRAINT
   DIMCONSTRAINT and their GC* / DC* commands, DELCONSTRAINT AUTOCONSTRAIN PARAMETERS -PARAMETERS CONSTRAINTBAR
   DCDISPLAY, constraints through MIRROR / TRIM / the clipboard and in DWG / DXF files, the Parameters panel (M4.23).
   The 3D commands EXTRUDE (Taper, Path, Delete originals) SWEEP REVOLVE BOX WEDGE CYLINDER EXPORT3D STLOUT OBJOUT
   GLBOUT, the 3D model read from and saved to DWG / DXF (block CADCRAFT_3D, 3DFACEs on CC-3D) (M4.24). The 3D tab
   with PRESSPULL 3DORBIT VIEW VSCURRENT UNION INTERSECT SUBTRACT and MOVE COPY ROTATE ERASE ZOOM on solids, clicks in
   3D for the 2D commands, the drawing-units choice in Properties that scales the solids, the view cube's compass and
   touch (M4.25–M4.29; the tab's point cloud: M4.50). The Plot dialog's Open to print (M4.30); the
   Properties panel's Custom (dynamic blocks), Attributes, Library, attribute definitions, viewport scale, sheet,
   current settings, View, Misc, point picks and Quick Properties (M4.31; P.12's choice of fields, PICKADD and
   Auto-hide: M4.54); SPLIT LINKVIEWS OPENIN3D LASSOMODE SHORTCUTS COMPARESETTINGS and lasso selection (M4.32;
   the split panes themselves: M4.57; OPENIN3D opens the window's 3D tab); VIEWBASE (M4.33); SHEETSET with its panel,
   publish, Update drawings, sheet list and archive (M4.34; on the web through the browser's folder picker or its
   read-only fallback: M4.60; drag-and-drop of rows is Alt+↑ / ↓). LISP: APPLOAD, (command …), DCL dialogs, ALIASEDIT REINIT DELBLOCKS
   (M4.40); the ribbon, toolbar and menus (M4.45); recovery copies and Recover your work? (M4.46); POINTCLOUDATTACH
   POINTCLOUD with the cloud in the 2D view, its snap and the 3D tab (M4.50; the picture is made again on every pan /
   zoom), SWBOUT (M4.51) — the whole command table is in. LAYER NEW OPEN SAVE SAVEAS DXFOUT HELP are the window's own
   buttons. Linetypes dash on screen as on 0.5's canvas (20,000 pieces per run, M4.52); the 3D tab's view cube
   steps (M4.53); Settings › CadCraft, the Properties head's PICKADD / Auto-hide / field choice (M4.54); input styles
   with Customize, Export / Import, keys and mouse (M4.55); LWDISPLAY on screen (M4.56); split panes with VPORTS in
   the model, SPLIT, LINKVIEWS, saved in the VPORT table (M4.57); Settings › CadCraft's corner indicator (M4.58); My
   tools with CUIx import (M4.59). A DWG's linked drawings are
   not looked for next to it when it opens for editing — 0.5 does not either (XREF Reload takes the file there too).
   Several drawings open at once (M4.63, doctabs.js): tabs over the drawing (● unsaved, × closes, unsaved asks), New and
   Open in a tab of their own unless the open drawing is untouched, Tile side by side / stacked with each pane showing
   its own drawing, a press into another drawing's pane opening it, recovery copies per tab (doctabsdiff 2913/2913 en
   and es-MX). Also missing: My tools' SVG icons
   drawn (kept, shown as the star), "Use this style in every app" (the point cloud's overscan is in, M4.62: a pan
   shows the picture moved only when that is provably the full redraw, else draws it again); the
   ribbon's Add-ons tab shows My tools only: 0.5's JavaScript add-ons (Electrical, HVAC, Piping, Apparel) and their
   buttons are **out of scope** for the fork's 0.5 (owner, 2026-11-03); the
   full display build of a big drawing now runs 1.2–1.75× the 0.5 view's walk (S.9, threaded; each edit 2.9–4.9×);
   the 3D tab's PRESSPULL / MOVE / COPY 2.0–3.2× (S.11); DXF 2000 save runs
   1.0–1.1× the JS on Carey (the 0.7× was before M5.1; S.5: what is left is spread over the save model's dynamic
   values — building them 48 %, writing 37 %, freeing 11 % — next: write DXF 2000 straight from the typed objects).
   Whole-drawing edits on Carey (S.4, S.8: block objects shared copy-on-write, undo / redo move objects instead of
   copying them, the MOVE family reads objects by id) run 1.5–2.6× the JS: SELECT ALL + MOVE 1.6×, EXPLODE ALL 1.5×,
   ERASE ALL + UNDO 1.7×, XATTACH 1.8×, MATCHPROP 2.1×, ARRAY 2.6×; on ar1all MOVE is 1.3× and XATTACH 1.1× (the cost
   left is one copy of each moved object's geometry and its layer name).
2. **Web speed**: after M15.3 (wasmalloc in place of dlmalloc, whose memory growth cost Chromium a GC per step) the
   browser reads Carey 2.3× faster than 0.5's JS on a first read and opens it to the first frame 2.4× faster; warm reads
   run at about native single-thread speed. Left: the desktop's threads (wasm threads need a per-thread allocator,
   roadmap § Wasm threads); small drawings are dominated by first-call code compile (+9 % code with wasmalloc).
3. **Viewer details** vs CadCraft 0.5 (M3.7: print view, layers frozen per viewport, the Drawing panel, Find, recent
   files, Settings, the help panel, pinch / pan; M3.9–M3.10: BimCraft's DWG view extras — the equipment schedule tab
   with its CSV, the 3D view of model space with picking for Properties and the section plane, the dynamic-blocks list,
   "Shown, similar name" pictures, the desktop's project folder (the drawing's folder and its subfolders, or one opened),
   the help's reader context — all at dwgviewdiff parity). Left: text in the 3D view is drawn over the view, not hidden
   behind faces (0.5 draws texture quads with depth), and in the app's UI font rather than Helvetica; the 3D view has
   the standard-view bar but not 0.5's corner view cube; the web build cannot walk folders (0.5's folder picker /
   drop of a folder: pictures and links are added by hand there); translated help (0.5 ships none yet). Touch is
   checked through egui's multi-touch events only, not on a tablet.
4. **CivilCraft app view** (M11): drawing tools, typed traverse / deed calls, grips, point moves and Delete (M11.7),
   the profile panel with PVI add / drag / delete and the PI / PVI tables (M11.8), the section panel and sample lines
   (M11.9), point selection with copy / cut / paste / duplicate (M11.10), cross-section sheets (PDF) and mass haul
   (M11.11), feature lines in the profile and the curve "why" fixes (M11.12), the Properties edits (M11.13), the lasso
   with window / crossing / fence and the renumber settings (M11.14) are in at byte parity (cvtooldiff 76/76).
   Then (M11.18–M11.22, cvtooldiff-civil2 / cvuidiff-civil2, 0 differences in UTC and America/Denver): superelevation's
   per-curve table and diagram, storm drainage (the Drainage block, structure / pipe rows, the Catchment tool, Size
   pipes), a parcel's legal description Copy / Download, Settings › CivilCraft's other fields kept between runs with the
   mass haul factor (desktop: civilcraft.json), the Import points dialog (latitude / longitude through the project's
   system), touch's draft bar, the 3D view's Drive panel and Sun menu, GIS layers (import dialog, the left panel,
   picked features, GIS › Export with zoned dates), the Coordinates window (search, the systems the site fits) and
   lat/lon in the status bar, map layers (pictures with world files, tiles, WMS, WMTS, ArcGIS) carried by the PDF and DWG.
   Then (M11.26–M11.31, cvtooldiff-civil3, 0 differences in UTC, America/Denver and es-MX): the Coordinates window in
   full (Ground / Local, .prj files, grid shift files, converting the project's coordinates), askCrs (the system picker
   for GIS files, latitude / longitude point files and pictures without a .prj), GIS layers moved with the system and
   Use for the surface, terrain (elevation grids, LiDAR; the surface out as a GeoTIFF), DWG / DXF linework with block
   points, RGB GeoTIFF pictures, map layers draped in 3D, the assistant tools in the control channel, touch's long press.
   Map tiles, WMS / WMTS / ArcGIS map servers and cdn.proj.org grid-shift downloads are **web only (owner,
   2026-11-03)**: the desktop app has no HTTP client by decision. Missing: a single picked point is the selected point, so
   finishing a line drops it (0.5 keeps it picked); GeoTIFF pictures are kept as the app's own PNG / JPEG (0.5: the
   browser canvas's). Speed: reading 500,000 point rows 2.0× the JS, the 33 MB GeoJSON read 1.3×, its import 1.8×, GIS
   export 1.4–2.4×; a 4000² DEM import 1.0×; section sheets PDF runs 1.4× the JS (S.2).
5. **ModelCraft** (M6.17–M6.35): every 0.5 feature in, at mcuidiff parity in en and es-MX (panels, components,
   3D-print check, inference keys M6.17; copy / paste, flip, 3D text M6.19; solids, storeys, axes M6.20; components
   that stretch M6.21; sun shadows M6.22; material textures M6.23; Lights M6.24; Render a picture M6.25 with lamp
   shadows, glowing bulbs and bending glass M6.28; Play M6.26; the WebM film M6.27 / M6.32; the entourage M6.29;
   imported pictures as textures M6.30; terrain, the starter library, modeler keys, the Views menu, Snap / Collide
   M6.31; view marks M6.33; Settings › ModelCraft kept between runs, the view cube / axis icon, trackpad scrolling and
   touch, axes and guide lines in the 3D scene M6.35; pictures as textures in an array of their own, up to 256 a scene
   (WebGPU's default layer limit), 1024 / 512 / 256 texels a picture by how many (64 MB at most bar the 256 floor), small
   ones magnified smoothly as 0.5's LinearFilter M6.39; the film's VP8 inter frames, a key frame every 2 s, 5 s of the
   sample 2.90 → 0.65 MB M6.40). Left, by decision or limit: beyond 256 pictures a scene the rest show their average
   colour (0.5: each its own texture at its own size); the film's motion search is whole-pixel (0.5's MediaRecorder:
   VP9, 8 Mbit/s asked; libvpx realtime at that rate makes 0.88 MB VP8 / 1.4 MB VP9 of the same 5 s). The numpad's
   views work from the keyboard on the web and the desktop (M6.37, M6.38), the touch loupe cuts its marks at the disc
   (M6.38).
6. **BimCraft**: done for 0.5 apart from what needs the library service (M7.13–M7.24): IFC edit + save, the storey
   plan + PDF, Draw tools, schedules, plan grips, library items placed from the plan, residential sync, the Library
   panel (This file, Files… adapters; LibraryCraft and feeds on the web), swap / update, copy / paste of placements and
   elements; the Build menu's residential tools (roof plane, foundation, countertop, stair, railing, framing with show /
   see through, terrain from survey text / DXF / DWG contours / LAS / LAZ / GeoTIFF / spots, building pad, paving,
   section line, electrical with switch legs) with their plan symbols, previews, Properties, Delete and the Lumber /
   Devices / Circuits schedules; LandXML; Sheets (plans, elevations, sections, schedules, framing; set PDF); Takeoff
   (the takeoff inside the PDF for TakeoffCraft); the IFC equipment schedule and Library credits. Still web-limited:
   the library sign-in and Check for updates (the library service; no desktop HTTP client by decision). The Takeoff
   hand-off opens TakeoffCraft in a tab on the web in 0.5; the fork saves / downloads the PDF (TakeoffCraft opens it).
7. **PDF sheets: MarkupCraft and TakeoffCraft** (M8/M9): done for 0.5 (M9.13–M9.28): every MarkupCraft tool, panel,
   export, compare, BCF, Find text, sheet-callout links, bookmarks, custom columns, slip-sheet, flattened copy, print
   and Close the set; every TakeoffCraft panel, revisions, the 3D view (camera, standard views, the sheet on the ground,
   PNG, levels), snapping to the drawing's linework, typed lengths and 45°. What stays different, by the renderer: BCF
   snapshot pictures and Find changes' pixel counts are hayro's, not pdf.js's canvas (the BCF data and the marks flagged
   match; a pixel match would need pdf.js itself); the 3D PNG is the fork's own view. 0.5 has no "close one PDF of a
   set": its Close closes the set, as the fork's now does.
8. **PartCraft** (M13): part view on the mesh kernel — open part / script, sample, 3D with face picking, history,
   parameters, undo, rollback, suppress, Save, STL / 3MF / STEP / IFC at byte parity; the sketcher (every 0.5 sketch
   tool, relations, dimensions, live drag) and the feature tools (extrude … shell, edge / face picking, edit, delete, move,
   rename) at byte parity (M13.3); rebuilds over 60 ms run on a thread and a parameter edit follows `configs` (M13.4).
   Measure, Mass properties and the Section view (M13.5); the More menu, reference geometry, draft, thread and the
   design extras (M13.6); the Edit menu with copy / paste between parts and sketch Project (M13.7); DXF of a sketch or
   face, design-table CSV import (M13.8); drawings with GD&T, section, detail, hole table, title block, revisions and
   PDF (M13.9); draft / zebra / curvature analysis (M13.10); assemblies: copies, inserts, joints, limits, motion and
   interference checks, edit in place, Edit menu, save / open (M13.11); part properties, BOM, exploded views, typed
   moves and the assembly's exports (M13.12); es-MX at parity in every scenario. The drag gizmo is in (M13.14: Drag to move / Drag to
   turn, the explode step's Drag direction; three.js TransformControls' maths in gizmo3.rs, pcuidiff gizmo scenarios
   0 differences); base planes in the view are in (M13.13); the exact kernel's features (sweep, loft, surfaces, bodies, sheet metal, rib) say
   "not built", as 0.5's mesh build does.
   **Studio** (M16): the local control channel (M16.1) and the headless MCP server with 0.5's 22 tools (M16.2) are in; LISP scripts are in (M4.40; `drawing_plot` since M4.12, plot.js ported). The window's live tools are in (M16.3, drawing_plot M4.12) except view_screenshot and DetailCraft's (app_info only). Studio Live's protocol core passes the shared vectors (M16.4); its network side (WebSocket to a host or the relay, the PAKE handshake, sealed frames, snapshots, host handoff) and the app adapters are not built. The start screen is in (M16.5); Studio's suite parts (installs, updates, licence, assistants page, Live hosting UI) are not.
   **DetailCraft** (M14.1, M14.3): view, properties, reports, clash, every 0.5 export, and the modelling tools (placing on
   grid intersections with snapping and Add by grid, connections and their parameters with Apply to similar, copy / cut /
   paste / duplicate, move / rotate / mirror, Change on all of them, window / crossing / lasso selection, grids, levels,
   phases, holes, copes, custom profiles, Settings, plan and elevation views) at parity with the frozen JS doing the same.
   Missing: dragging selected parts to move them (D2), the view cube and axis icon, a plan / elevation that clips parts
   crossing its band exactly (one section plane; parts wholly outside are hidden), the drawings dialog's preview and issue
   log, settings kept between runs,
   touch long-press, es-MX labels; the bar's view buttons (Iso, Top, Front, Right) are plain English.
   Missing: sketch Project (needs exact edges), sketch copy / paste between parts, the reference-geometry / sweep / loft /
   surface / body / sheet-metal / rib / thread tools of the More menu, assemblies, drawings (PDF), DXF of a sketch or
   face, measure / mass / section, design-table CSV import, the exact kernel's features (they say "not built", as 0.5's
   mesh build does), Spanish words.
   **Studio** (M16): the local control channel (M16.1) and the headless MCP server with 0.5's 22 tools (M16.2) are in; LISP scripts are in (M4.40; `drawing_plot` since M4.12, plot.js ported). The window's live tools are all in (M16.3, M16.10). Studio Live (M16.4, M16.9, M16.11–M16.16): the protocol core, the session server, the SPAKE2 handshake and sealed frames byte for byte 0.5's, our own LAN WebSocket, `cadcraft-cli live-server`; all eight apps co-edit (0.5's live.js adapters) with the 0.5 page and between Rust windows, on the fork's server and on 0.5's; LAN discovery (mDNS `_ccstudio._tcp`, found by and finding 0.5 Studio's mdns-sd), the join QR, signed-in names checked offline against the pinned keys, the Live window in Studio's words. Host handoff (both ways with 0.5 and between Rust windows, a joiner that can't reach the new host told), one-time codes, rejoin after a drop, CadCraft's in-drawing extras (others' cursors and selections, LIVEHOLD layer / area, LIVELOCK / LIVEUNLOCK, selection holds) and the same-file join are in (M16.17). Not built: the relay (wss://, the internet path: web only, no desktop HTTP / TLS client by decision) and invite links; getting a signed-in name of one's own (needs the site's `POST /api/v1/live/assertion`: the desktop has no HTTP client, so joiners from the fork join unticked; hosts check the ticks others bring); the browser edition's joiner on the LAN (0.5 serves its canvas-2D page over plain http from the host; the fork's web build needs WebGPU, which browsers give only to secure contexts, and `http://<LAN address>` is not one: measured in Chromium, `navigator.gpu` absent there; needs an owner decision: https on the LAN, or the relay). The start screen is in (M16.5); Studio's suite parts (installs, updates, licence, assistants page) are not.
   **DetailCraft** (M14.1, M14.3–M14.7): view, properties, reports, clash, every 0.5 export, the modelling tools,
   dragging selected parts (D2), the view cube / axis icon, plan / elevation cut exactly, the Drawings dialog with its
   preview and issue log, the shop drawing dialog, bolts picked in 3D, settings kept between runs, the touch long press,
   edits on big models at 1.3–2× the JS, es-MX at parity with the frozen JS doing the same; open + build (S.16–S.17,
   the state held as records, warm, in one process) 1.6–5× the JS at its best of 5 or 20 and 1.1–1.4× at its best of
   100; with marks 1.8–4.5× at every count.
   The clipboard between windows as 0.5's localStorage (M14.9): the storage this user's windows share (a folder on the
   desktop, localStorage on the web; dcclipdiff 73/73 en and es-MX).
9. **Words** (M3.6–M3.7): every app speaks en or es-MX (0.5's catalogs unchanged; Settings or the start screen
   switches; the desktop keeps it, the web keeps it in the browser or follows `?lang=` / the browser's language). es-MX
   parity: kdiff 4426/4426, mkuidiff 17/17, cvuidiff all, cvtooldiff 76/76 + 2084/2084, dcuidiff 58/58, pcuidiff all,
   tkopsdiff 61/61 + 262/262, mcuidiff 1200/1200 + 1243/1243 (harness copies `*-viewer.mjs`). With 0.5's keys since
   M3.11: CadCraft's save (app.save.written with the format's label), COUNT / PUBLISH / credits downloads (count.saved),
   TakeoffCraft's exports (file.written), MarkupCraft's save (save.done), ModelCraft's imports (app.import.skp.done,
   app.import.dae, app.import.site … with what was converted or left out) and opens (app.open.done), the sheet view's
   status (nav.label.sheet, nav.zoom, hint.zoom). Still plain English, no 0.5 key: the "Rust test version" tag, the
   UI_COMMANDS descriptions (agent docs, not on screen), the sheet view's page size in pt and render time, the timing
   lines (DetailCraft / BimCraft / PartCraft "Timings", `import … ms`), the 3D test scene's status line, bimedit's IFC
   attribute names (ObjectType, NominalValue: IFC's own), "There are no recovery copies to offer." and the damaged-copies
   count (0.5 says nothing there). A drawing already open keeps the command line's language
   until it is opened again (0.5 reloads the page to change language). Hub relative times follow es-MX
   (Intl.RelativeTimeFormat's words); MarkupCraft's stamp dates too.

10. Accessibility: full screen-reader support is a **known issue, skipped** (owner, 2026-10-15). Icon buttons get
   accesskit labels where it is free. The desktop build leaves out eframe's `accesskit` bridge (2026-10-17): on Linux it
   pulled zbus crates RustSec lists as unmaintained (RUSTSEC-2026-0370/0371/0372, no upgrade); it comes back with the
   screen-reader work.

11. **Local-time dates (M16.8):** every date 0.5 writes in the user's local time is now written in the local time in the
   ported apps too: zip dates (MarkupCraft XLSX / BCF, TakeoffCraft XLSX, DetailCraft NC / DWG zips), the KISS header,
   CivilCraft LandXML date / time, and MarkupCraft's list / Properties dates. All harnesses show 0 differences under UTC,
   America/Denver, Asia/Kolkata and Pacific/Auckland, and with the clock set at a DST change. M16.18: the sheet-set
   archive zip, LISP CDATE and CivilCraft's Sun menu follow `app.tz` (they read the machine's zone before); APPLOAD's
   history shows its dates (`toLocaleString`, en-US / es-MX forms); tests under the four zones against the frozen JS
   run by node under `TZ=`. The recovery dialog, the start screen's list, CivilCraft's sun offset, the .dbf / GIS zips
   already did. Not ported, so no date to take a zone yet: ModelCraft's paper print and its caption, PartCraft's
   CraftScript `clock()` (no CraftScript interpreter in the fork), BimCraft's project folder listing, Studio's MCP
   activity log. Spec gap: years
   before 1 print as plain numbers in the English date text; the hub's relative times are in English only.

Closed: DWG reading R13–R2018 at full-model parity with 0.5 (M2, 2026-10-16); DXF reading and the 2D viewer (M3);
the command line, LINE … TRIM, undo, selection, DWG writing, CadCraft's DWG import and DWG / DXF saving at byte parity (M4).

12. **The 0.7 look (M17)**: Tokens from 0.7's tokens.css (paper / model, plus medium light, medium dark and high
    contrast), Archivo, the app shell, every app's toolbar and docks, the panels' section heads (15 px bold at 112 %
    with the sections' rules, folds, sub-heads, 14 px notes, 1.5 px ink dock edges; M17.16), the dialogs (0.7's frame,
    head, foot with Cancel then the filled main action at the right, centred, 40 px buttons; the Plot dialog's column
    and preview; Settings as 0.7's sections dialog; M17.19), CadCraft's kept drafting toggles and snap kinds and its
    opening history line (M17.17), TakeoffCraft's kept Snap / Snap to 45° (M17.18) are in (docs/ui-notes.md). Still
    unlike 0.7, and why: the 0.7-only pieces (Find, Problems, Save for offline, Full screen in the app bar; 0.7's
    extra toolbar groups and dialogs such as CivilCraft's codes dialog, Settings' Version / Toolbar / Tour sections)
    are 0.7 features, not 0.5 looks; TakeoffCraft keeps 0.5's PDF-view layout (no Quantities dock at the bottom, Snap on
    a row under the toolbar rather than in the status bar); panel fields and selects fill their row or column as 0.7's
    `width: 100%` (M17.20; a long choice is cut with … where the browser's select clips it); egui's combo boxes, check boxes and radios keep their own drawing (no native `<select>` chevron); the
    inner layout of the less used dialogs (CRS, GIS import, linework, render) is 0.5's order in 0.7's frame, not
    re-measured one by one. A dialog foot's buttons are at the right edge from the first frame (M17.20: the pass is laid
    out again once their width is known).
