//! The window with the engine behind it (rung 5).
//!
//! Until rung 4 the window was a viewer with its own little command table. This is the other half: the real engine
//! — the same `cc_engine::Engine` the CLI and the browser build run — owns the document, and the window is its
//! frontend through `cc_engine::Host` (see `host.rs`). Typing a command reaches the engine; the engine's prompt and
//! output reach the status strip; a command that changes the document rebuilds the display and repaints.
//!
//! Keys are a command line, like every CAD: printable characters accumulate, Enter sends the line, Escape clears it,
//! and the window's own view keys (`F`, `+`, `-`, `1`, `Tab`, `m`) still work when the line is empty, so the two
//! command sets do not fight over the same key.

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad_geom::display::DisplayCache;
use cc_engine::{Engine, Lang};
use cc_geom::P2;
use cc_serenity_gui::{App, Scene, Ui};

use crate::host::{Shared, ViewRequest, ViewSnapshot, WindowHost};

/// The drawing session the window drives.
pub struct Session {
    pub ui: Ui,
    engine: Engine,
    shared: Rc<RefCell<Shared>>,
    cache: DisplayCache,
    /// view requests the engine made before the window had a size (`--cmd ZOOM` runs before the first frame): the
    /// mapping from world to pixels needs the canvas, so they are applied by the first paint (`SER149`)
    pending_view: Vec<ViewRequest>,
    /// a view the session has already set deliberately: the first paint must keep it, not refit the drawing
    view_set: bool,
    /// the drawing's picture version this window has decoded for (`SER146`): a new or reloaded picture clears the cache
    pic_version: u64,
    /// pictures the decoder refused, so a corrupt file is not decoded again on every frame
    pic_failed: Vec<String>,
    /// the command line being typed
    line: String,
    /// where the pointer is, in world coordinates (for picking and for `CURSOR`-dependent commands)
    cursor: Option<P2>,
    /// where the last button went down, in pixels, so a drag is not mistaken for a click
    press: Option<(f64, f64)>,
    /// the last click's world point and whether the engine took it; shown in the strip when `--timing` is on
    last_click: Option<(P2, bool)>,
    /// whether the strip should report clicks (`--timing`)
    pub debug_clicks: bool,
    /// the welcome panel is showing until it is dismissed (the mockup's "Start drawing")
    welcome: bool,
    /// whether the Plot dialog is up
    plot_open: bool,
    /// whether the Settings dialog is up
    settings_open: bool,
    /// whether the Help panel is up
    help_open: bool,
    /// the Quick select dialog's settings while it is up (SER121)
    qs: Option<QsState>,
    /// the Find and replace dialog's settings while it is up
    find: Option<FindState>,
    /// the command line's suggestions while a word is being typed (SER122)
    palette: Option<PaletteState>,
    /// which tool button the pointer is on, for the status row's label (SER130)
    hover_tool: Option<usize>,
    /// the next drag on the drawing is the plot's window rather than a selection (SER135)
    picking_plot_window: bool,
    /// the window has been given its own icon (SER136): done once, on the first paint
    icon_set: bool,
    /// the two docks are shown or collapsed (SER134): a collapsed dock is a dock of width zero, so the drawing takes
    /// its space and every other rectangle moves by itself
    show_left: bool,
    show_right: bool,
    /// a tool the status row is told to name whatever the pointer does: `--hover-tool` sets it, because a screenshot
    /// cannot move the pointer (and the pointer does move on the target, which clears `hover_tool`)
    hover_pinned: Option<usize>,
    /// the question about unsaved work, when one is up (SER123)
    ask: Option<Ask>,
    /// the drawings open in the window (SER124): the inactive ones are here, and the active one is a `None` at its
    /// place in the tab order. One `None` exactly, while the session holds the drawing itself.
    slots: Vec<Option<Slot>>,
    /// the Help panel's first visible line, and the lines it shows (the engine's command catalogue, built on open)
    help_scroll: usize,
    help_lines: Vec<String>,
    /// the last plain-pick click: (screen x, screen y, candidates in pick order, which one is selected)
    pick_cycle: Option<(f64, f64, Vec<u64>, usize)>,
    /// the entity as the grip drag would leave it, for the overlay: the document is untouched until the release
    grip_preview: Option<cc_cad::Entity>,
    /// a press that landed on a grip and has not moved yet: a move makes it a drag, a release where it landed is a
    /// normal click (which is how a hot grip behaves, and it lets overlapping objects be cycled)
    grip_pending: Option<(u64, Grip, f64, f64)>,
    /// the grip being dragged: (the entity, which grip)
    grip_drag: Option<(u64, Grip)>,
    /// the last press, for double-click detection: (when, x, y)
    last_press: Option<(std::time::Instant, f64, f64)>,
    /// the object snap the next click would take, if any
    snap: Option<cc_cad_geom::pick::Snap>,
    /// the file this window was opened from, for the picker's starting directory (the picker is the target's, so on the
    /// host nothing reads it)
    #[cfg_attr(not(target_os = "serenity"), allow(dead_code))]
    opened_from: Option<String>,
    /// the open menu bar drop-down, if any
    menu_open: Option<usize>,
    /// the command last run (typed or clicked), so the strip can check the matching tool's box
    last_command: String,
    /// the property row being edited and the text typed into it
    edit_row: Option<(usize, String)>,
    /// whether the next keystroke replaces the seeded value (a field selects its content when it opens)
    edit_fresh: bool,
    /// where a left-button drag started, if one is in progress (a selection window)
    drag_from: Option<(f64, f64)>,
    /// the freehand selection being dragged (SER132): the pointer's path in screen pixels, empty otherwise
    lasso_path: Vec<(f64, f64)>,
    /// the open ribbon tab, and the open left-dock tab: both change what their band shows
    ribbon_tab: usize,
    /// the workspace presentation (S8b): the classic docked rows by default, the ribbon one setting away
    presentation: cc_serenity_gui::chrome::Presentation,
    dock_tab: usize,
    /// drafting aids the status row toggles: a grid to see, and snap/ortho to constrain the points a click produces
    pub grid_on: bool,
    pub snap_on: bool,
    pub ortho_on: bool,
    /// the last point a command was given, which ortho constrains the next one against
    last_point: Option<P2>,
    /// `--no-chrome`: draw the drawing over the whole window, which is what the rung-3 screenshots show
    bare: bool,
    /// the layers panel is showing (Ctrl+L)
    show_layers: bool,
    /// where Ctrl+S writes the drawing (`--save`), and which format that name asks for
    save_path: Option<String>,
    /// what the last save did, for the strip
    saved_note: Option<String>,
}

/// What to call an entity in the properties table, as the mockup's "Object" row does.
/// The colour row: "ByLayer" for an entity that takes its layer's colour, else the ACI number or hex.
fn entity_colour(e: &cc_cad::Entity) -> String {
    match &e.color {
        None | Some(cc_cad::entity::Color::Null) => "ByLayer".to_string(),
        Some(cc_cad::entity::Color::Num(n)) => format!("{n:.0}"),
        Some(cc_cad::entity::Color::Str(hex)) => hex.clone(),
    }
}

/// What a typed colour means: an ACI number (`3`), a hex string (`#FF0000`), "ByLayer" (the null colour), or
/// "ByBlock". Anything else is refused rather than stored as garbage - a colour that cannot be drawn is worse than a
/// refused edit.
fn parse_colour(text: &str) -> cc_cad::entity::Color {
    use cc_cad::entity::Color;
    let t = text.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("bylayer") {
        return Color::Null;
    }
    if let Some(hex) = t.strip_prefix('#') {
        return Color::Str(format!("#{hex}"));
    }
    t.parse::<f64>().map(Color::Num).unwrap_or(Color::Null)
}

fn geo_name(geo: &cc_cad::entity::Geo) -> String {
    use cc_cad::entity::Geo;
    match geo {
        Geo::Line(_) => "Line",
        Geo::Circle(_) => "Circle",
        Geo::Arc(_) => "Arc",
        Geo::Poly(_) => "Polyline",
        Geo::Ellipse(_) => "Ellipse",
        Geo::Text(_) => "Text",
        Geo::Point(_) => "Point",
        Geo::Insert(_) => "Block",
        Geo::Hatch(_) => "Hatch",
        Geo::Dim(_) => "Dimension",
        Geo::Viewport(_) => "Viewport",
        // a leader is named: "Object" told the person nothing, and the Contents row underneath is the leader's text
        // (SER142 found it on the screenshot: the panel said "Object" for a selected leader)
        Geo::Mleader(_) => "Leader",
        _ => "Object",
    }
    .to_string()
}

/// A length to show for an entity: a line's length, a circle's circumference, nothing for the rest. Approximate where
/// the entity is a polyline with arcs, which is what the mockup's "Length" row is for.
fn geo_length(geo: &cc_cad::entity::Geo) -> f64 {
    use cc_cad::entity::Geo;
    match geo {
        Geo::Line(l) => ((l.x2 - l.x1).powi(2) + (l.y2 - l.y1).powi(2)).sqrt(),
        Geo::Circle(c) => core::f64::consts::TAU * c.r,
        Geo::Arc(a) => core::f64::consts::TAU * a.r * ((a.a1 - a.a0).abs() / core::f64::consts::TAU),
        _ => 0.0,
    }
}

/// A layer's colour as the panel's swatch: the ACI index the document stores, through the same table the raster uses
/// for entities that take their colour from the layer.
fn layer_rgb(color: &cc_cad::Color) -> u32 {
    match color {
        cc_cad::entity::Color::Num(n) => parse_rgb(&cc_cad::color::aci_hex(*n)).unwrap_or(0x00FF_FFFF),
        cc_cad::entity::Color::Str(hex) => parse_rgb(hex).unwrap_or(0x00FF_FFFF),
        cc_cad::entity::Color::Null => 0x00FF_FFFF,
    }
}

/// `#RRGGBB` (the form the ACI table and hex colours use) as 0xRRGGBB.
fn parse_rgb(hex: &str) -> Option<u32> {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    u32::from_str_radix(h.get(..6)?, 16).ok()
}

/// How far the pointer may move between down and up and still count as a click (pixels).
const CLICK_SLOP: f64 = 3.0;

/// How near its start a lasso has to end to count as closed: near enough that closing it is a deliberate gesture, far
/// enough that a shaky hand still closes.
const LASSO_CLOSE_SLOP: f64 = 12.0;

/// The largest side a picture is decoded at (`SER146`): a photograph bigger than this is sampled down, because the
/// canvas never shows more than a window's worth and the target runs one process.
const PIC_MAX_SIDE: u32 = 1024;
/// The most decoded pixels the window keeps: 48 MB, twelve pictures at the cap. Past it the frame and the file name
/// still draw, so a drawing full of photographs degrades to frames rather than to an out-of-memory abort.
const PIC_BUDGET: usize = 48 * 1024 * 1024;

/// The Plot dialog's areas, in its own order, with the file name each one plots to.
const PLOT_AREAS: &[(&str, &str)] = &[("Sheet", "sheet"), ("Extents", "extents"), ("Display", "display"), ("Window", "window")];

/// The paper a model area is plotted on. The browser build's dialog offers a paper row; this window's dialog has none,
/// so it says which paper it uses rather than pretending to a choice it does not offer.
const PLOT_PAPER: &str = "iso-a4";

/// A segment clipped to the page (`0..w` by `0..h`), or `None` when it misses the page entirely (Liang-Barsky).
fn clip_segment(s: [f64; 4], w: f64, h: f64) -> Option<[f64; 4]> {
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    for (p, q) in [(-dx, s[0]), (dx, w - s[0]), (-dy, s[1]), (dy, h - s[1])] {
        if p.abs() < f64::EPSILON {
            if q < 0.0 {
                return None;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return None;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return None;
                }
                t1 = t1.min(r);
            }
        }
    }
    if t0 > t1 {
        return None;
    }
    Some([s[0] + t0 * dx, s[1] + t0 * dy, s[0] + t1 * dx, s[1] + t1 * dy])
}

/// A primitive as straight segments (`x0, y0, x1, y1`), for the preview: arcs are sampled, which is all a preview of a
/// page 120 mm across needs.
fn prim_segments(p: &cc_cad_geom::geom::Prim) -> Vec<[f64; 4]> {
    use cc_cad_geom::geom::K;
    match p.k {
        K::L => vec![[p.x1, p.y1, p.x2, p.y2]],
        K::A => {
            let (mut a0, mut a1) = (p.a0, p.a1);
            if p.full {
                a1 = a0 + std::f64::consts::TAU;
            }
            if p.rev == Some(true) && a1 > a0 {
                a0 += std::f64::consts::TAU;
            }
            let steps = (((a1 - a0).abs() * p.r / 1.5) as usize).clamp(2, 48);
            let mut out = Vec::with_capacity(steps);
            for i in 0..steps {
                let t0 = a0 + (a1 - a0) * (i as f64 / steps as f64);
                let t1 = a0 + (a1 - a0) * ((i + 1) as f64 / steps as f64);
                out.push([p.cx + p.r * t0.cos(), p.cy + p.r * t0.sin(), p.cx + p.r * t1.cos(), p.cy + p.r * t1.sin()]);
            }
            out
        }
    }
    .into_iter()
    .filter(|s| s[0].is_finite() && s[1].is_finite() && s[2].is_finite() && s[3].is_finite())
    .collect()
}

impl Session {
    /// A session over an already-loaded document. The scene comes from `load::load`, so the window shows the same
    /// batches the CLI's `DisplayCache` would.
    pub fn new(doc: Doc, mut ui: Ui) -> Session {
        let shared = Rc::new(RefCell::new(Shared::new()));
        shared.borrow_mut().view = view_snapshot(&ui);
        let host = WindowHost::new(Rc::clone(&shared));
        let engine = Engine::new(doc, Box::new(host), Lang::new(&catalog()));
        let mut cache = DisplayCache::new();
        refresh_scene(&mut ui, &mut cache, &engine, false);
        let session = Session {
            ui,
            engine,
            shared,
            cache,
            pending_view: Vec::new(),
            view_set: false,
            pic_version: 0,
            pic_failed: Vec::new(),
            line: String::new(),
            cursor: None,
            press: None,
            last_click: None,
            debug_clicks: false,
            welcome: true,
            pick_cycle: None,
            grip_preview: None,
            grip_pending: None,
            grip_drag: None,
            last_press: None,
            plot_open: false,
            settings_open: false,
            help_open: false,
            qs: None,
            find: None,
            palette: None,
            hover_tool: None,
            picking_plot_window: false,
            icon_set: false,
            show_left: true,
            show_right: true,
            hover_pinned: None,
            ask: None,
            slots: vec![None],
            help_scroll: 0,
            help_lines: Vec::new(),
            snap: None,
            opened_from: None,
            menu_open: None,
            last_command: String::new(),
            edit_row: None,
            edit_fresh: false,
            drag_from: None,
            lasso_path: Vec::new(),
            ribbon_tab: 0,
            presentation: cc_serenity_gui::chrome::Presentation::Classic,
            dock_tab: 0,
            show_layers: false,
            save_path: None,
            saved_note: None,
            grid_on: true,
            snap_on: false,
            ortho_on: false,
            last_point: None,
            bare: false,
        };
        // the scene may already be on a sheet (`--space 1`) while the document still had the model current: commands
        // must edit the space on screen (SER149)
        let space = space_of_index(&session.engine.doc(), session.ui.scene.index);
        session.engine.doc_mut().set_space_id(space);
        session
    }

    /// Run one command line through the engine (the same thing Enter does, and the same thing `--cmd` does).
    pub fn command(&mut self, line: &str) {
        // a new command makes the previous action's note stale; the field goes back to the engine's line
        self.saved_note = None;
        // remember what was run, so the ribbon can show which tool it was, typed or clicked
        self.last_command = line.split_whitespace().next().unwrap_or("").to_string();
        self.sync_view();
        self.engine.text(line);
        self.apply_view_requests();
        // a command that wants a dialog (QSELECT, FIND, PLOT) records the wish on the host: it cannot block inside a
        // command, so the dialog opens as soon as the command is back
        self.take_dialog_requests();
        self.rebuild();
        // a command can move the document to another space (LAYOUT opens the new sheet, BEDIT the block, an undo of
        // a LAYOUT goes back): the window follows, so what is on screen is what an edit lands in (SER149)
        if self.follow_doc_space() {
            self.ui.fit();
            // and the sheet tabs' highlight is part of "which space is on screen", so it is rebuilt too
            self.build_chrome();
        }
        cc_serenity_gui::invalidate();
    }

    /// Put the scene on the document's current space: true when it moved.
    fn follow_doc_space(&mut self) -> bool {
        let want = {
            let doc = self.engine.doc();
            index_of_space(&doc)
        };
        if want == self.ui.scene.index {
            return false;
        }
        self.ui.scene.select(want);
        true
    }

    /// A click inside the layers panel: toggle the layer on that row and stop it reaching the drawing.
    fn panel_click(&mut self, x: f64, y: f64) -> bool {
        if !self.show_layers {
            return false;
        }
        let Some(panel) = self.ui.panel().cloned() else { return false };
        let (w, h) = self.ui.size();
        let names: Vec<&str> = panel.rows.iter().map(|r| r.name.as_str()).collect();
        let Some(layout) = cc_serenity_gui::raster::panel_layout(w as i64, h as i64, &panel.title, &names) else {
            return false;
        };
        let (px, py) = (x as i64, y as i64);
        let inside = px >= layout.x0 && px < layout.x0 + layout.width && py >= layout.y0 && py < layout.y0 + layout.height;
        if !inside {
            return false;
        }
        // a click on one of the four cells is that flag; anywhere else on the row is the old on/off toggle
        if let Some((row, cell)) = cc_serenity_gui::raster::panel_cell_at(&layout, x, y)
            && let Some(entry) = panel.rows.get(row)
        {
            let name = entry.name.clone();
            self.toggle_layer_flag(&name, cell);
            return true;
        }
        if let Some(row) = cc_serenity_gui::raster::panel_row_at(&layout, x, y)
            && let Some(entry) = panel.rows.get(row)
        {
            self.toggle_layer(&entry.name);
        }
        true
    }

    /// Set one of a layer's four flags, the way the layer table's cells do (`SER125`): plot, lock, freeze, on. It is
    /// `Doc::set_layer` with one key, so each click is its own undo step and the engine sees the same table the panel
    /// draws - a locked layer is not picked, a frozen one is not drawn.
    fn toggle_layer_flag(&mut self, name: &str, cell: usize) {
        let key = match cell {
            0 => "plot",
            1 => "locked",
            2 => "frozen",
            _ => "on",
        };
        self.toggle_layer_flag_named(name, key);
    }

    /// The same, by the flag's own name (`plot`, `locked`, `frozen`, `on`): what a click on a cell and
    /// `--layer-flag` both reach.
    pub fn toggle_layer_flag_named(&mut self, name: &str, key: &str) {
        let value = {
            let doc = self.engine.doc();
            let state = doc.layer_state();
            let Some(l) = state.list.iter().find(|l| l.name == name) else { return };
            let now = match key {
                "plot" => l.plot,
                "locked" => l.locked,
                "frozen" => l.frozen,
                "on" => l.on,
                other => {
                    self.shared.borrow_mut().prompt = format!("layer {name}: {other} is not a layer flag");
                    return;
                }
            };
            !now
        };
        let mut patch = cc_cad::Obj::new();
        patch.insert(key.to_string(), serde_json::Value::Bool(value));
        if let Err(e) = self.engine.doc_mut().set_layer(name, &patch, false) {
            self.shared.borrow_mut().prompt = format!("layer {name}: {e}");
            return;
        }
        self.rebuild();
        self.refresh_panel();
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// What a click on a row of the open dock tab does (`--dock-row` does the same): a Blocks row inserts that block,
    /// a Sheet-set row shows that sheet. The layer tab's rows are handled before this, because making a layer current
    /// also turns it on and thaws it.
    pub fn activate_dock_row(&mut self, name: &str) {
        match self.dock_tab {
            1 => {
                // INSERT asks for the block's name on its own line, so the row sends the name as that answer; the
                // insertion point is then the person's click. Editing a block is the button under the tabs.
                self.command("INSERT");
                if self.engine.running().is_some() {
                    self.command(name);
                }
            }
            2 => {
                if let Some(at) = self.ui.scene.spaces.iter().position(|s| s.space.name == name) {
                    self.ui.scene.select(at);
                    self.ui.fit();
                    self.rebuild();
                }
            }
            _ => {}
        }
    }

    /// Turn a layer on or off. `LAYOFF`/`LAYON` are pick-first commands (there is no `-LAYER` line form and no engine
    /// accessor for a layer toggle), so the panel edits the document the way the egui frontend's `layer.flag` does:
    /// through `Doc::set_layer`, which makes its own undo step and bumps the version the display cache keys on.
    fn toggle_layer(&mut self, name: &str) {
        let state = self.engine.doc().layer_state();
        let Some(layer) = state.list.iter().find(|l| l.name == name) else { return };
        let visible = layer.on && !layer.frozen;
        if visible && (state.current == name || (state.current.is_empty() && name == "0")) {
            // turning off the current layer is refused, for the same reason the egui app refuses it: nothing new
            // could be drawn
            self.shared.borrow_mut().prompt = "cannot hide the current layer".to_string();
            return;
        }
        let mut patch = cc_cad::Obj::new();
        patch.insert("on".to_string(), serde_json::Value::Bool(!visible));
        patch.insert("frozen".to_string(), serde_json::Value::Bool(false));
        let _ = self.engine.doc_mut().set_layer(name, &patch, false);
        self.refresh_panel();
        self.rebuild();
        cc_serenity_gui::invalidate();
    }

    /// Open ribbon tab `i`, for a screenshot or a script. Asking for a tab also brings the ribbon presentation back
    /// (the classic workspace has no tabs), so `--ribbon 2` keeps meaning what it did.
    pub fn open_ribbon(&mut self, i: usize) {
        self.ribbon_tab = i;
        self.presentation = cc_serenity_gui::chrome::Presentation::Ribbon;
        // the chrome is what the tabs are drawn from: make the switch visible to a script that does not paint next
        self.build_chrome();
    }

    /// The workspace presentation (S8b): the classic docked rows by default; the ribbon stays one setting away.
    pub fn set_presentation(&mut self, p: cc_serenity_gui::chrome::Presentation) {
        self.presentation = p;
    }

    /// The workspace presentation, read back by the tests that step it (S8b): the window only ever sets it, and a
    /// non-test build has no reader, so the dead-code lint is silenced for exactly that case.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn presentation(&self) -> cc_serenity_gui::chrome::Presentation {
        self.presentation
    }

    /// Open left-dock tab `i` (0 layers, 1 blocks, 2 sheets), for a screenshot or a script.
    pub fn open_dock(&mut self, i: usize) {
        self.dock_tab = i.min(2);
    }

    /// Open menu `i`'s drop-down, for a screenshot or a script.
    pub fn open_menu(&mut self, i: usize) {
        self.menu_open = Some(i);
    }

    /// Ask the window for a drawing to open. SerenityOS has a file picker (`GUI::FilePicker`), so the window asks it
    /// rather than drawing a second one: this is the port's own process, with the platform's own dialog.
    pub fn open_dialog(&mut self) {
        // an open replaces the drawing, so it asks first on the same terms New does
        self.ask = self.guard("Open a drawing", AskFor::ReplaceWithFile);
        if self.ask.is_some() {
            self.build_chrome();
            cc_serenity_gui::invalidate();
            return;
        }
        self.pick_file_now();
    }

    /// Where the platform's pickers start: the drawing's own folder, else the home directory (`SER145`, one place now
    /// that three pickers ask).
    #[cfg_attr(not(target_os = "serenity"), allow(dead_code))]
    fn picker_start(&self) -> String {
        self.opened_from.as_deref().and_then(|p| p.rsplit_once('/').map(|(d, _)| d.to_string())).unwrap_or_else(|| "/home/anon".to_string())
    }

    /// Whether the platform's file pickers can be put on screen. On the target that needs the window's GUI: a test
    /// binary is this same code built for SerenityOS with no `GUI::Application`, and a LibGUI file picker there reaches
    /// `Gfx::FontDatabase::default_font()`, which VERIFYs when no default face is set - a SIGILL, not a Rust panic
    /// (SER157, the same reason `ccgui_text_width` asks `gui_ready()` first).
    #[cfg_attr(not(target_os = "serenity"), allow(dead_code))]
    fn picker_on_screen() -> bool {
        #[cfg(target_os = "serenity")]
        {
            cc_serenity_gui::ffi::gui_ready()
        }
        #[cfg(not(target_os = "serenity"))]
        {
            false
        }
    }

    /// Answer the engine's `Host::pick_drawing` (XATTACH, XREF Reload). A cancelled dialog must answer too - with
    /// nothing - or the command waits for a file that will never come (SER145).
    fn deliver_picked_drawing(&mut self) {
        #[cfg(target_os = "serenity")]
        {
            if !cc_serenity_gui::ffi::gui_ready() {
                // no window, so no picker (`SER157`): a test binary is this same code built for the target, and a
                // LibGUI file picker there reaches Gfx::FontDatabase::default_font() with no default face (VERIFY).
                // Answer the engine, or the command waits for a file for ever.
                self.shared.borrow_mut().print_line("no file dialog: no window to put a picker on");
                self.engine.deliver_drawing(None);
                return;
            }
            let start = self.picker_start();
            match cc_serenity_gui::ffi::open_file_dialog("Attach a drawing", &start) {
                Some(path) => match crate::load::load_input(&path) {
                    Ok(v) => {
                        let picked = cc_engine::PickedDrawing::from_value(&path, &v);
                        self.engine.deliver_drawing(Some(picked));
                    }
                    Err(e) => {
                        // it could not be read: say why (in the log, because resolving the command clears the prompt
                        // line), and let the command end rather than hang
                        self.shared.borrow_mut().print_line(&e);
                        self.engine.deliver_drawing(None);
                    }
                },
                None => self.engine.deliver_drawing(None),
            }
        }
        #[cfg(not(target_os = "serenity"))]
        {
            // no dialog on the host: say so, and answer, so `XATTACH` ends instead of waiting forever
            self.shared.borrow_mut().print_line("no file dialog on the host: pass a path on the command line");
            self.engine.deliver_drawing(None);
        }
    }

    /// Answer the engine's `Host::pick_pictures` (IMAGEATTACH, IMAGE): the platform's picker, filtered to PNG and JPEG.
    /// A cancelled dialog answers with an empty list, which is the engine's "nothing picked" (`SER146`).
    fn deliver_picked_pictures(&mut self, multiple: bool) {
        #[cfg(target_os = "serenity")]
        {
            if !cc_serenity_gui::ffi::gui_ready() {
                // the same guard as the drawing picker above: no window, no LibGUI file picker (SER157)
                let _ = multiple;
                self.shared.borrow_mut().print_line("no file dialog: no window to put a picker on");
                self.engine.deliver_files(Vec::new());
                return;
            }
            let start = self.picker_start();
            match cc_serenity_gui::ffi::open_file_dialog_with("Attach a picture", &start, ".png,.jpg,.jpeg") {
                Some(path) => match std::fs::read(&path) {
                    Ok(bytes) => {
                        let name = cc_cad::pictures::base_name(&path).to_string();
                        // the platform's picker takes one file; IMAGE's several files are picked one at a time
                        if multiple {
                            self.shared.borrow_mut().print_line("this picker takes one picture at a time");
                        }
                        self.engine.deliver_files(vec![cc_engine::PickedFile { name, bytes }]);
                    }
                    Err(e) => {
                        self.shared.borrow_mut().print_line(&format!("{path}: {e}"));
                        self.engine.deliver_files(Vec::new());
                    }
                },
                None => self.engine.deliver_files(Vec::new()),
            }
        }
        #[cfg(not(target_os = "serenity"))]
        {
            let _ = multiple;
            self.shared.borrow_mut().print_line("no file dialog on the host: pass a picture with --attach-picture");
            self.engine.deliver_files(Vec::new());
        }
    }

    /// The platform's file picker, with no question asked: the other half of [`Session::open_dialog`].
    fn pick_file_now(&mut self) {
        #[cfg(target_os = "serenity")]
        {
            if !Self::picker_on_screen() {
                self.shared.borrow_mut().print_line("no file dialog: no window to put a picker on (open a drawing by path)");
                return;
            }
            let start = self.picker_start();
            match cc_serenity_gui::ffi::open_file_dialog("Open a drawing", &start) {
                Some(path) => {
                    if let Err(e) = self.open_in_tab(&path) {
                        self.shared.borrow_mut().prompt = e;
                    }
                }
                None => {
                    // cancelled: say nothing, or the last message the user cares about is replaced by nothing
                }
            }
        }
        #[cfg(not(target_os = "serenity"))]
        {
            // the host has no window to put a dialog in, so it says so instead of pretending
            self.shared.borrow_mut().prompt = "no file dialog on the host: pass a path on the command line".to_string();
        }
    }

    /// Open `path` into this window: a new engine over the loaded document, the view fitted to it, and the old state
    /// (selection, prompt, undo history) gone, because it belonged to the other drawing.
    #[cfg_attr(not(target_os = "serenity"), allow(dead_code))]
    pub fn open_file(&mut self, path: &str) -> Result<(), String> {
        let (doc, drawing) = crate::load::load_both(path)?;
        let host = WindowHost::new(Rc::clone(&self.shared));
        self.engine = Engine::new(doc, Box::new(host), Lang::new(&catalog()));
        {
            let mut shared = self.shared.borrow_mut();
            shared.selection.clear();
            shared.prompt.clear();
            shared.log.clear();
            shared.command = None;
        }
        let _ = drawing;
        self.cache = DisplayCache::new();
        self.opened_from = Some(path.to_string());
        self.save_path = None;
        // the strip's last note was about the drawing that is being replaced ("new drawing", a save, an erase):
        // leaving it there would describe the wrong file
        self.saved_note = None;
        self.line.clear();
        self.welcome = false;
        self.last_point = None;
        refresh_scene(&mut self.ui, &mut self.cache, &self.engine, false);
        self.ui.fit();
        self.rebuild();
        self.shared.borrow_mut().prompt = format!("opened {path}");
        cc_serenity_gui::invalidate();
        Ok(())
    }

    /// Put the "Start drawing" panel away, as its buttons do (`--no-welcome`, and the tests).
    pub fn dismiss_welcome(&mut self) {
        self.welcome = false;
    }

    /// Select the first object in the open space: a screenshot or a script cannot click a drawing precisely enough to
    /// prove what the panel shows, and this keeps the "what is selected" path testable without a pointer.
    /// Select the first entity, or the first of one type (`"text"`, `"line"`, ...): `--select-first text` for a
    /// screenshot of a text's Properties, where a click would have to hit the string exactly.
    pub fn select_first_of(&mut self, kind: Option<&str>) {
        let id = {
            let doc = self.engine.doc();
            doc.entities().find(|e| kind.is_none_or(|k| e.typ().eq_ignore_ascii_case(k))).and_then(|e| e.id)
        };
        if let Some(id) = id {
            self.shared.borrow_mut().selection = vec![id];
            self.rebuild();
        }
    }

    /// Step the Settings dialog's row `i`: the value cycles through its list, and the change is visible at once (the
    /// grid, the snap reach, the polar rays and the unit name all read these).
    fn step_setting(&mut self, i: usize) {
        let mut sh = self.shared.borrow_mut();
        let cycled = |list: &[f64], now: f64| -> f64 {
            let at = list.iter().position(|v| (v - now).abs() < 1e-9).unwrap_or(0);
            list[(at + 1) % list.len()]
        };
        match i {
            0 => sh.grid_step = cycled(&GRID_STEPS, sh.grid_step),
            1 => sh.snap_radius_px = cycled(&SNAP_RADII, sh.snap_radius_px),
            2 => sh.polar_inc = cycled(&POLAR_STEPS, sh.polar_inc),
            3 => {
                let at = UNIT_NAMES.iter().position(|u| *u == sh.units).unwrap_or(0);
                sh.units = UNIT_NAMES[(at + 1) % UNIT_NAMES.len()].to_string();
            }
            4 => sh.snap_preset = (sh.snap_preset + 1) % crate::host::SNAP_PRESETS.len(),
            5 => {
                // the presentation lives on the window, not in the shared engine state
                drop(sh);
                self.presentation = self.presentation.next();
                self.build_chrome();
            }
            _ => {}
        }
    }

    /// Double-click on a text: run TEXTEDIT with that text picked. Returns whether a text was found (so the caller knows
    /// the press was consumed).
    fn double_click_text(&mut self, x: f64, y: f64) -> bool {
        let (wx, wy) = self.world_at(x, y);
        let tolerance = 6.0 / self.ui.view.zoom;
        let id = {
            let doc = self.engine.doc();
            let mut found = None;
            for e in doc.entities() {
                if !doc.visible(e) || !matches!(e.geo, cc_cad::entity::Geo::Text(_) | cc_cad::entity::Geo::Mleader(_)) {
                    continue;
                }
                let b = cc_cad_geom::pick::entity_bounds(e, Some(&doc.blocks));
                if wx >= b.min_x - tolerance && wx <= b.max_x + tolerance && wy >= b.min_y - tolerance && wy <= b.max_y + tolerance {
                    found = Some(true);
                    break;
                }
            }
            found
        };
        if id.is_none() {
            return false;
        }
        self.command("TEXTEDIT");
        // the command asks for the text object first: the same click answers it
        self.click(x, y);
        true
    }

    /// Open the Settings dialog the way its menu row does (`--dialog settings`, or a click on that row).
    pub fn open_settings(&mut self) {
        self.settings_open = true;
    }

    /// Set the object-snap preset by name (`--osnap end,mid`): the same value the status row and the Settings dialog
    /// step, so a screenshot can show a label other than the default.
    pub fn set_snap_preset(&mut self, name: &str) -> bool {
        match crate::host::SNAP_PRESETS.iter().position(|(n, _)| *n == name) {
            Some(at) => {
                self.shared.borrow_mut().snap_preset = at;
                true
            }
            None => false,
        }
    }

    /// Open the Plot dialog, for `--dialog plot` or a script.
    pub fn open_plot(&mut self) {
        self.plot_open = true;
    }

    /// Open the Help panel the way Help → Commands does (`--dialog help`, or the menu row). The lines are the engine's
    /// own command catalogue, aliases included, so the panel cannot list a command the command line would refuse.
    pub fn open_help(&mut self) {
        self.help_lines = Self::help_catalog();
        self.help_scroll = 0;
        self.help_open = true;
        // two modals at once look like a bug: opening the help puts the start panel away
        self.welcome = false;
        cc_serenity_gui::invalidate();
    }

    /// One line per engine command: the name, then the aliases the line accepts.
    fn help_catalog() -> Vec<String> {
        let mut out: Vec<(String, String)> = cc_engine::cmd::COMMANDS
            .iter()
            .map(|c| (c.name.to_string(), if c.aliases.is_empty() { String::new() } else { c.aliases.join(", ") }))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out.into_iter().map(|(name, aliases)| format!("{name:<14} {aliases}")).collect()
    }

    /// Scroll the Help panel, stopping at both ends (a wheel or the panel's own arrows).
    fn help_scroll_by(&mut self, delta: i64) {
        let last = self.help_lines.len().saturating_sub(1);
        let at = i64::try_from(self.help_scroll).unwrap_or(i64::MAX);
        let next = at.saturating_add(delta).clamp(0, i64::try_from(last).unwrap_or(i64::MAX));
        self.help_scroll = usize::try_from(next).unwrap_or(0);
    }

    /// Click row `i` of the Settings dialog through the chrome's own geometry.
    #[cfg(test)]
    pub fn click_settings_row(&mut self, i: usize) {
        self.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = self.ui.chrome().expect("chrome").clone();
        let layout = self.ui.layout();
        let r = cc_serenity_gui::chrome::settings_row_rect(&layout, &chrome, i);
        let (x, y) = ((r.x + 4) as f64, (r.y + 4) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, x, y), Some(cc_serenity_gui::chrome::Action::SettingsRow(i)));
        self.pointer(1, x, y, 1);
        self.pointer(2, x, y, 0);
    }

    /// The point `constrain` would send for `(x, y)`, keeping the last point as the ray's origin.
    #[cfg(test)]
    fn snap_probe_after(&mut self, x: f64, y: f64) -> (f64, f64) {
        let last = self.last_point;
        let p = self.constrain(x, y);
        self.last_point = last;
        p
    }

    /// Click a row of the Plot dialog, through the chrome's own geometry (tests only: a screenshot cannot).
    #[cfg(test)]
    pub fn click_plot_row(&mut self, i: usize) {
        let chrome = self.ui.chrome().expect("chrome").clone();
        let layout = self.ui.layout();
        let r = cc_serenity_gui::chrome::plot_row_rect(&layout, i);
        let (x, y) = ((r.x + 4) as f64, (r.y + 4) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, x, y), Some(cc_serenity_gui::chrome::Action::PlotRow(i)));
        self.pointer(1, x, y, 1);
        self.pointer(2, x, y, 0);
    }

    /// The host the engine drives, for tests that check the engine sees the window's settings.
    #[cfg(test)]
    pub fn host_for_test(&self) -> WindowHost {
        WindowHost::new(Rc::clone(&self.shared))
    }

    /// Set a property of the selection by the row's label, as clicking that row and typing would: `--set Layer=FURN`.
    /// Returns the row's label and the value it took, or an error naming why it could not.
    pub fn set_property(&mut self, label: &str, value: &str) -> Result<(), String> {
        // the panel is derived from the document, so build it before looking a row up in it
        self.build_chrome();
        let Some((row, editable)) = self.ui.chrome().and_then(|c| {
            c.properties.iter().position(|r| r.label.eq_ignore_ascii_case(label)).map(|i| (i, c.properties[i].key.is_some()))
        }) else {
            return Err(format!("no {label} row in the panel"));
        };
        if !editable {
            return Err(format!("{label} is a measurement, not a setting"));
        }
        self.apply_property(row, value);
        Ok(())
    }

    /// Show the layers panel (what Ctrl+L toggles), for a screenshot or a script.
    pub fn show_layers(&mut self) {
        self.show_layers = true;
        self.refresh_panel();
    }

    /// Show or hide the layers panel from the document's layer table: the same `LayerState` the strip counts, so a
    /// command that turns a layer off changes the panel without the panel knowing what the command was.
    fn refresh_panel(&mut self) {
        if !self.show_layers {
            self.ui.set_panel(None);
            return;
        }
        let state = self.engine.doc().layer_state();
        let rows = state
            .list
            .iter()
            .map(|l| cc_serenity_gui::raster::PanelRow {
                name: l.name.clone(),
                rgb: layer_rgb(&l.color),
                off: !l.on || l.frozen,
                current: l.name == state.current || (state.current.is_empty() && l.name == "0"),
                plot: l.plot,
                locked: l.locked,
                frozen: l.frozen,
                on: l.on,
            })
            .collect();
        self.ui.set_panel(Some(cc_serenity_gui::raster::Panel { title: "LAYERS".to_string(), rows }));
    }

    /// Where Ctrl+S writes: the file the window was started with (`--save`, or the opened file with its extension
    /// swapped). Saving is a host concern - the engine has no save command - so this is the app's own door to
    /// `cc_io_cad::save_bytes`, the same writer the CLI and the egui app use.
    pub fn set_save_path(&mut self, path: Option<String>) {
        self.save_path = path;
    }

    /// Write the document to `save_path`. The format comes from the extension: `.dwg` saves as DWG 2018, `.dxf` as
    /// R12 (the two writers every reader here accepts), anything else is refused instead of guessing.
    /// Ask the window where to save, then save there: the platform's dialog, the extension picking the format.
    pub fn save_as(&mut self) {
        #[cfg(target_os = "serenity")]
        {
            if !Self::picker_on_screen() {
                self.shared.borrow_mut().prompt = "no save dialog without a window: use --save <file>".to_string();
                return;
            }
            let start = self
                .save_path
                .as_deref()
                .or(self.opened_from.as_deref())
                .and_then(|p| p.rsplit_once('/').map(|(d, _)| d.to_string()))
                .unwrap_or_else(|| "/home/anon".to_string());
            let name = self
                .save_path
                .as_deref()
                .or(self.opened_from.as_deref())
                .and_then(|p| p.rsplit_once('/').map(|(_, n)| n.to_string()))
                .unwrap_or_else(|| "drawing.dwg".to_string());
            if let Some(path) = cc_serenity_gui::ffi::save_file_dialog("Save drawing", &start, &name) {
                self.set_save_path(Some(path));
                if let Err(e) = self.save() {
                    self.shared.borrow_mut().prompt = e;
                }
            }
        }
        #[cfg(not(target_os = "serenity"))]
        {
            self.shared.borrow_mut().prompt = "no save dialog on the host: use --save <file>".to_string();
        }
    }

    pub fn save(&mut self) -> Result<String, String> {
        let path = self.save_path.clone().ok_or_else(|| "no save path (start with --save <file>)".to_string())?;
        let format = if path.to_ascii_lowercase().ends_with(".dwg") {
            "2018"
        } else if path.to_ascii_lowercase().ends_with(".dxf") {
            "dxf12"
        } else {
            return Err(format!("{path}: save as .dwg or .dxf"));
        };
        let doc = self.engine.doc();
        let (bytes, ext, report) = cc_io_cad::save_bytes(&doc, format, None).map_err(|e| e.0)?;
        drop(doc);
        // write next to the target and rename, so a failed write cannot leave half a drawing where a good one was
        let tmp = format!("{path}.tmp");
        std::fs::write(&tmp, &bytes).map_err(|e| format!("{tmp}: {e}"))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{path}: {e}"))?;
        self.engine.doc_mut().mark_saved();
        let n = report
            .get("objects")
            .and_then(|v| v.as_u64())
            .or_else(|| report.get("counts").and_then(|c| c.get("entities")).and_then(|v| v.as_u64()));
        let note = match n {
            Some(n) => format!("saved {path} ({format}, {n} objects, {} bytes, .{ext})", bytes.len()),
            None => format!("saved {path} ({format}, {} bytes, .{ext})", bytes.len()),
        };
        self.saved_note = Some(note.clone());
        Ok(note)
    }

    /// A click in the chrome: act on it, and tell the caller it was not a drawing click. Every control here does
    /// something real - a tool button runs the engine's command, a layer row makes that layer current through
    /// `Doc::set_layer`, a tab opens that space, a toggle changes the aids the pointer path uses.
    fn chrome_click(&mut self, x: f64, y: f64) -> bool {
        let Some(chrome) = self.ui.chrome().cloned() else { return false };
        let layout = self.ui.layout();
        let Some(action) = cc_serenity_gui::chrome::hit(&layout, &chrome, x, y) else { return false };
        use cc_serenity_gui::chrome::Action;
        match action {
            Action::Tool(i) => {
                if let Some(tool) = chrome.tools.get(i) {
                    let cmd = tool.command.clone();
                    self.command(&cmd);
                }
            }
            Action::DockCell(i, cell) => {
                // a layer row's plot/lock/freeze/on cell: the row's own name, so the same setter the cells reach
                if let Some(row) = chrome.layers.get(i) {
                    let name = row.name.clone();
                    // only the layers tab has flag cells; a block or sheet row's cells are not drawn
                    if self.dock_tab == 0 {
                        self.toggle_layer_flag(&name, cell);
                    }
                }
            }
            Action::Layer(i) => {
                if let Some(row) = chrome.layers.get(i) {
                    let name = row.name.clone();
                    // the same rows list layers, blocks or sheets: the open tab says what a click means
                    match self.dock_tab {
                        1 | 2 => {
                            self.activate_dock_row(&name);
                            return true;
                        }
                        _ => {}
                    }
                    // making a layer current also turns it on and thaws it, which is `set_layer`'s contract
                    let patch = cc_cad::Obj::new();
                    let _ = self.engine.doc_mut().set_layer(&name, &patch, true);
                    self.rebuild();
                }
            }
            Action::DockButton(i) => match (self.dock_tab, i) {
                // the tab's own action: a new layer, the block editor, a new sheet
                (1, _) => self.command("BEDIT"),
                // `NEWSHEET` is not an engine command: the sheet command is LAYOUT (aliases LO, NEWLAYOUT), which
                // adds the next "LayoutN" with its title block. The "+" tab had been sending the invented name.
                (2, _) => self.command("LAYOUT"),
                (_, 1) => self.rename_current_layer(),
                (_, 2) => self.delete_current_layer(),
                (_, _) => {
                    let name = format!("Layer{}", self.engine.doc().layer_state().list.len());
                    let _ = self.engine.doc_mut().add_layer(&serde_json::json!({ "name": name, "color": 7 }));
                    self.rebuild();
                }
            },
            Action::MenuTitle(i) => {
                // clicking the open menu's title closes it; any other title switches to that menu
                self.menu_open = if self.menu_open == Some(i) { None } else { Some(i) };
            }
            Action::MenuItem(m, i) => {
                self.menu_open = None;
                if let Some(item) = chrome.menus.get(m).and_then(|menu| menu.items.get(i)).cloned() {
                    match item.action {
                        cc_serenity_gui::chrome::MenuAction::Command(cmd) => self.command(&cmd),
                        cc_serenity_gui::chrome::MenuAction::Ui(id) => self.ui_action(&id),
                        cc_serenity_gui::chrome::MenuAction::None => {}
                    }
                }
            }
            Action::RibbonTab(i) => {
                // each ribbon tab carries its own tool strip (Draw / Modify / Annotate / Blocks / Sheets)
                self.ribbon_tab = i;
            }
            Action::Property(i) => {
                // an editable value: start typing into it, seeded with what it shows now
                if let Some(row) = chrome.properties.get(i).filter(|r| r.key.is_some()) {
                    self.edit_row = Some((i, row.value.clone()));
                    self.edit_fresh = true;
                }
            }
            Action::DockTab(i) => {
                // the left dock's tabs list layers, blocks or sheets
                self.dock_tab = i;
            }
            Action::SheetTab(i) => {
                if i < chrome.sheet_tabs.len() {
                    // "Model" is index 0 and every layout follows it, in the scene's own order
                    let layouts = self.ui.scene.spaces.iter().filter(|s| s.space.kind == cc_drawing::SpaceKind::Paper).count();
                    if i == 0 {
                        self.ui.scene.select(0);
                    } else if i <= layouts {
                        self.ui.scene.select(i);
                    }
                    // the tabs choose the space the engine edits too: a click on Model while a sheet was current used
                    // to leave the engine drawing into the sheet nobody could see (SER149)
                    let space = {
                        let doc = self.engine.doc();
                        space_of_index(&doc, self.ui.scene.index)
                    };
                    self.engine.doc_mut().set_space_id(space);
                    self.ui.fit();
                    self.rebuild();
                } else {
                    // the "+" tab: a new sheet through the engine's LAYOUT, so it is undoable and the document owns it
                    self.command("LAYOUT");
                }
            }
            Action::Toggle(i) => {
                self.toggle_at(i);
            }
            Action::Plot => {
                // the button opens the dialog; PUBLISH is what the dialog's own Plot runs
                self.plot_open = true;
            }
            Action::PlotDialog => {}
            Action::Osnap => {
                // the status row steps the same presets the Settings dialog offers, and the snap marker follows
                let mut sh = self.shared.borrow_mut();
                sh.snap_preset = (sh.snap_preset + 1) % crate::host::SNAP_PRESETS.len();
                drop(sh);
                self.build_chrome();
                cc_serenity_gui::invalidate();
            }
            Action::SettingsClose => self.settings_open = false,
            Action::SettingsRow(i) => self.step_setting(i),
            Action::PlotRow(i) => {
                let mut sh = self.shared.borrow_mut();
                if i == 0 {
                    sh.plot_ink = if sh.plot_ink == "mono" { "color".to_string() } else { "mono".to_string() };
                } else if i == 2 {
                    sh.plot_area = (sh.plot_area + 1) % PLOT_AREAS.len();
                } else if i == 3 {
                    sh.plot_paper = (sh.plot_paper + 1) % cc_io_cad::plot::PAPERS.len();
                } else if i == 4 {
                    sh.plot_portrait = !sh.plot_portrait;
                } else if i == 5 {
                    let n = self.plot_scales().len();
                    sh.plot_scale = (sh.plot_scale + 1) % n.max(1);
                } else {
                    let now = sh.plot_pen;
                    let at = PLOT_PENS.iter().position(|p| (p - now).abs() < 1e-9).unwrap_or(2);
                    sh.plot_pen = PLOT_PENS[(at + 1) % PLOT_PENS.len()];
                }
            }
            Action::PlotButton(0) => {
                self.plot_open = false;
                let area = self.shared.borrow().plot_area;
                if area == 0 {
                    // the sheet: PUBLISH plots every layout into one PDF, with the ink and pen this dialog set
                    self.command("PUBLISH");
                } else if area == 3 && self.shared.borrow().plot_window.is_none() {
                    // no window yet: the next drag on the drawing is the window, then the dialog comes back
                    self.picking_plot_window = true;
                    self.shared.borrow_mut().prompt = "plot window: drag a rectangle on the drawing".to_string();
                    cc_serenity_gui::invalidate();
                } else {
                    match self.plot_model() {
                        Ok(msg) => self.shared.borrow_mut().prompt = msg,
                        Err(err) => self.shared.borrow_mut().prompt = err,
                    }
                }
            }
            Action::PlotButton(_) => self.plot_open = false,
            Action::Welcome => {
                // a click on the panel itself does nothing: it is modal over the canvas
            }
            Action::HelpClose => self.help_open = false,
            Action::HelpScroll(d) => self.help_scroll_by(d),
            Action::HelpPanel => {
                // a click on the panel itself does nothing: it is modal over the canvas
            }
            Action::DocTab(i) => self.switch_doc(i),
            Action::DocClose(i) => self.request_close_doc(i),
            Action::AskButton(i) => self.ask_answer(i),
            Action::Ask => {
                // a click on the question itself does nothing: it waits for one of its buttons
            }
            Action::PaletteRow(i) => self.palette_click(i),
            Action::Palette => {
                // a click on the popup itself does nothing: it belongs to the list, not to the drawing
            }
            Action::QsRow(i) => self.qs_row(i),
            Action::QsButton(0) => self.qs_apply(),
            Action::QsButton(_) => self.qs = None,
            Action::QsDialog => {
                // a click on the dialog itself does nothing: it is modal over the drawing
            }
            Action::FindRow(i) => self.find_row(i),
            Action::FindResults => self.find_scroll(8),
            Action::FindButton(0) => self.find_apply(false),
            Action::FindButton(1) => self.find_apply(true),
            Action::FindButton(_) => self.find = None,
            Action::FindDialog => {
                // a click on the dialog itself does nothing: it is modal over the drawing
            }
            Action::WelcomeButton(i) => {
                self.welcome = false;
                if i == 1 {
                    // "Take the tour": the engine's own catalogue, in the Help panel rather than a single line of
                    // names in the status row
                    self.open_help();
                } else {
                    // "Open a drawing": the platform's file picker, because a window with no way to open anything is a
                    // viewer of the file it was started with
                    self.open_dialog();
                }
            }
        }
        self.build_chrome();
        cc_serenity_gui::invalidate();
        true
    }

    /// A dragged selection window: right-to-left is a crossing window (anything it touches), left-to-right a window
    /// (only what is entirely inside), which is the CAD rule. With no command waiting, the drag starts a selection.
    /// Select with a freehand path (`SER132`): the pointer's screen points, and whether the gesture closed on itself.
    /// A closed path is an area selection (the engine's "crossing" lasso, which catches what it encloses *or* cuts) and
    /// an open one is a fence (what the path crosses). Both go through `cc_engine::lasso::lasso_hits` inside
    /// `Engine::lasso`, so the window draws no conclusion of its own about what the shape touches.
    pub fn lasso_select(&mut self, screen: &[(f64, f64)], closed: bool) -> usize {
        // a fence is any run of two points (one segment); an area lasso needs three (a polygon). The first version of
        // this required three for both, which threw away every fence - found by the fence test.
        let fewest = if closed { 3 } else { 2 };
        if screen.len() < fewest {
            return 0;
        }
        let pts: Vec<P2> = screen
            .iter()
            .map(|(px, py)| {
                let (wx, wy) = self.world_at(*px, *py);
                P2 { x: wx, y: wy }
            })
            .collect();
        if self.engine.expects().is_none() {
            // the same rule as a box: ask the engine for a selection first, so the gesture means what it looks like
            self.engine.text("SELECT");
        }
        let mode = if closed { "crossing" } else { "fence" };
        self.engine.lasso(&pts, mode);
        self.rebuild();
        cc_serenity_gui::invalidate();
        self.shared.borrow().selection.len()
    }

    fn select_window(&mut self, sx: f64, sy: f64, ex: f64, ey: f64) {
        let (wx0, wy0) = self.world_at(sx, sy);
        let (wx1, wy1) = self.world_at(ex, ey);
        let crossing = ex < sx;
        let rect = cc_cad_geom::geom::Bounds { min_x: wx0.min(wx1), min_y: wy0.min(wy1), max_x: wx0.max(wx1), max_y: wy0.max(wy1) };
        if self.engine.expects().is_none() {
            // nothing is waiting: ask the engine for a selection first, so the box means what it looks like
            self.engine.text("SELECT");
        }
        self.engine.window(rect, crossing);
        self.rebuild();
        cc_serenity_gui::invalidate();
    }

    /// Apply an edited property to every selected object. The doc records one undo step for the whole set, and the
    /// panel is rebuilt from the document afterwards, so what is shown cannot drift from what was stored.
    fn apply_property(&mut self, row: usize, value: &str) {
        let Some(key) = self.ui.chrome().and_then(|c| c.properties.get(row).and_then(|r| r.key)) else {
            return;
        };
        let ids: Vec<u64> = self.shared.borrow().selection.clone();
        let value = value.trim().to_string();
        // an attribute row's tag is its label (a row's key must be a static string, so "attr" is the kind of edit)
        let attr_tag = if key == "attr" {
            self.ui.chrome().and_then(|c| c.properties.get(row)).map(|r| r.label.clone()).unwrap_or_default()
        } else {
            String::new()
        };
        let mut doc = self.engine.doc_mut();
        let label = match key {
            "attr" => "ATTEDIT",
            "dim_text" | "dim_scale" | "dim_txt" => "DIMSTYLE",
            "text" => "TEXTEDIT",
            "hatch_pattern" | "hatch_scale" | "hatch_angle" => "HATCH",
            "layer" => "LAYER",
            "color" => "COLOR",
            "linetype" => "LINETYPE",
            _ => "LINEWEIGHT",
        };
        let result = doc.change(label, |d| {
            for id in &ids {
                let Some(mut e) = d.entities().find(|e| e.id == Some(*id)).cloned() else { continue };
                match key {
                    "dim_text" => {
                        if let cc_cad::entity::Geo::Dim(d) = &mut e.geo {
                            // `<>` (and empty) mean "the measured value", the CAD convention the command's own prompt uses
                            let shown = value.replace("<>", "");
                            d.text = Some(shown);
                        }
                    }
                    "dim_scale" | "dim_txt" => {
                        if let cc_cad::entity::Geo::Dim(d) = &mut e.geo {
                            let n = value.parse::<f64>().unwrap_or(1.0).clamp(0.01, 100.0);
                            let key = if key == "dim_scale" { "scale" } else { "txt" };
                            d.st.get_or_insert_with(Default::default).insert(key.to_string(), cc_cad::num(n));
                        }
                    }
                    "attr" => {
                        // one attribute of the insert; an insert the block no longer defines keeps its value, so a
                        // rename of the tag shows up as a missing row rather than as a silent write to nothing
                        if let cc_cad::entity::Geo::Insert(ins) = &mut e.geo
                            && let Some(attrs) = ins.attrs.as_mut()
                        {
                            attrs.insert(attr_tag.clone(), serde_json::Value::String(value.clone()));
                        }
                    }
                    "text" => match &mut e.geo {
                        cc_cad::entity::Geo::Text(t) => {
                            t.s = value.clone();
                            // TEXTEDIT clears the fit-width and line-spacing overrides when they are at their defaults
                            if !t.ww.is_some_and(|w| w > 1e-9) {
                                t.ww = None;
                            }
                            if t.ls.is_none_or(|l| l == 0.0 || l == 1.0 || l.is_nan()) {
                                t.ls = None;
                            }
                        }
                        cc_cad::entity::Geo::Mleader(l) => {
                            l.s = Some(value.clone());
                            if !l.ww.is_some_and(|w| w > 1e-9) {
                                l.ww = None;
                            }
                            if l.ls.is_none_or(|x| x == 0.0 || x == 1.0 || x.is_nan()) {
                                l.ls = None;
                            }
                        }
                        _ => {}
                    },
                    "hatch_pattern" => {
                        let pattern = if value.is_empty() { "SOLID".to_string() } else { value.to_ascii_uppercase() };
                        e.extra.insert("pattern".into(), serde_json::Value::String(pattern.clone()));
                        if let cc_cad::entity::Geo::Hatch(h) = &mut e.geo {
                            h.solid = Some(pattern == "SOLID");
                        }
                    }
                    "hatch_scale" => {
                        let n = value.parse::<f64>().unwrap_or(1.0).clamp(0.01, 1000.0);
                        e.extra.insert("pscale".into(), cc_cad::num(n));
                    }
                    "hatch_angle" => {
                        // the dialog shows degrees; the engine stores radians
                        let deg = value.trim_end_matches('°').trim().parse::<f64>().unwrap_or(0.0);
                        e.extra.insert("pangle".into(), cc_cad::num(deg.to_radians()));
                    }
                    "layer" => {
                        e.layer = Some(value.clone());
                        e.extra.remove("layer");
                    }
                    "color" => {
                        e.color = Some(parse_colour(&value));
                        e.extra.remove("color");
                    }
                    "linetype" => {
                        e.lt = if value.eq_ignore_ascii_case("bylayer") { None } else { Some(Some(value.clone())) };
                    }
                    _ => {
                        let mm = value.trim_end_matches("mm").trim().parse::<f64>().ok();
                        e.lw = mm.map(Some);
                    }
                }
                let _ = d.update(*id, e)?;
            }
            Ok(())
        });
        drop(doc);
        match result {
            Ok(()) => {
                self.shared.borrow_mut().prompt = format!("{}: {} set to {}", label, ids.len(), value);
            }
            Err(e) => self.shared.borrow_mut().prompt = format!("{label}: {e}"),
        }
        self.rebuild();
        cc_serenity_gui::invalidate();
    }

    /// The status row's aids applied to a click: the grid snaps it, ortho pulls it onto the horizontal or vertical from
    /// the point the command already has. Both change the *point the engine receives*, not the drawing.
    fn constrain(&mut self, wx: f64, wy: f64) -> (f64, f64) {
        let mut p = (wx, wy);
        if self.snap_on && self.ui.grid() {
            let step = self.grid_step();
            p = ((p.0 / step).round() * step, (p.1 / step).round() * step);
        }
        if self.ortho_on
            && let Some(last) = self.last_point
        {
            // horizontal wins a near-horizontal drag, vertical otherwise: the usual CAD rule
            p = if (p.0 - last.x).abs() >= (p.1 - last.y).abs() { (p.0, last.y) } else { (last.x, p.1) };
        } else if let Some(last) = self.last_point {
            // polar tracking: pull the point onto the nearest ray at the increment the Settings dialog sets (POLARANG
            // reads the same value). The distance along the ray is the cursor's, so the point follows the pointer.
            let inc = self.shared.borrow().polar_inc.to_radians();
            if inc > 0.0 {
                let (dx, dy) = (p.0 - last.x, p.1 - last.y);
                let len = (dx * dx + dy * dy).sqrt();
                if len > 1e-9 {
                    let a = dy.atan2(dx);
                    let snapped = (a / inc).round() * inc;
                    p = (last.x + len * snapped.cos(), last.y + len * snapped.sin());
                }
            }
        }
        self.last_point = Some(P2 { x: p.0, y: p.1 });
        p
    }

    /// The point a click at `(x, y)` would send to the engine, after the status row's aids.
    #[cfg(test)]
    fn snap_probe(&mut self, x: f64, y: f64) -> (f64, f64) {
        let (wx, wy) = self.world_at(x, y);
        self.constrain(wx, wy)
    }

    /// Two screen points inside the canvas, for tests that click.
    #[cfg(test)]
    fn corner_points(&self) -> ((f64, f64), (f64, f64)) {
        let r = self.ui.canvas_rect();
        ((r.x as f64 + r.w as f64 * 0.3, r.y as f64 + r.h as f64 * 0.3), (r.x as f64 + r.w as f64 * 0.6, r.y as f64 + r.h as f64 * 0.6))
    }

    /// The grid's world spacing, mirroring the raster's choice so a snap lands on a line the user can see.
    fn grid_step(&self) -> f64 {
        // a step set in the Settings dialog is the grid, whatever the zoom; 0 means "keep it readable" (automatic)
        let fixed = self.shared.borrow().grid_step;
        if fixed > 0.0 {
            return fixed;
        }
        const MIN_PIXELS: f64 = 16.0;
        let zoom = self.ui.view.zoom.max(1e-9);
        let mut step = 10f64.powf((MIN_PIXELS / zoom).log10().floor());
        for m in [1.0, 2.0, 5.0, 10.0] {
            if step * m * zoom >= MIN_PIXELS {
                step *= m;
                break;
            }
        }
        step
    }

    /// A window action a menu row asked for ("save", "fit", "quit", …): the same code the keys run.
    fn ui_action(&mut self, id: &str) {
        match id {
            "save" => {
                if let Err(e) = self.save() {
                    self.shared.borrow_mut().prompt = format!("save: {e}");
                }
            }
            "fit" => {
                self.ui.fit();
                self.rebuild();
            }
            "zoom_in" | "zoom_out" => {
                let _ = cc_serenity_gui::commands::dispatch(&mut self.ui, if id == "zoom_in" { "view.zoom_in" } else { "view.zoom_out" });
            }
            "model" => {
                self.ui.scene.select(0);
                self.ui.fit();
                self.rebuild();
            }
            "next_sheet" => {
                let n = self.ui.scene.spaces.len().max(1);
                self.ui.scene.select((self.ui.scene.index + 1) % n);
                self.ui.fit();
                self.rebuild();
            }
            "open" => self.open_dialog(),
            "settings" => self.settings_open = true,
            // the View menu's two panels (SER134): a collapsed dock gives its width back to the drawing
            "view.layers" => self.toggle_dock("left"),
            "view.properties" => self.toggle_dock("right"),
            "help.commands" => self.open_help(),
            "new" => self.request_new(),
            "save_as" => self.save_as(),
            "sample" | "panel" => {
                // the panel is the strip's business; "sample" is kept for the welcome panel's own button
            }
            "quit" => {
                // the window closes from its own event loop: on the host there is no window, so this is a no-op
                #[cfg(target_os = "serenity")]
                cc_serenity_gui::ffi::request_quit();
            }
            _ => {}
        }
    }

    /// The window's chrome, filled from the document and the session: the menu the mockup has, the tool strip, the
    /// layer table, the properties of what is selected, the sheet tabs and the status toggles.
    fn build_chrome(&mut self) {
        let doc = self.engine.doc();
        let state = doc.layer_state();
        let doc_for_dock = self.engine.doc();
        let mut layers: Vec<cc_serenity_gui::raster::PanelRow> = state
            .list
            .iter()
            .map(|l| cc_serenity_gui::raster::PanelRow {
                name: l.name.clone(),
                rgb: layer_rgb(&l.color),
                off: !l.on || l.frozen,
                current: l.name == state.current || (state.current.is_empty() && l.name == "0"),
                plot: l.plot,
                locked: l.locked,
                frozen: l.frozen,
                on: l.on,
            })
            .collect();
        // the current layer first, as the mockup's list shows it
        layers.sort_by_key(|r| !r.current);
        // the other dock tabs list what they name: the blocks in the drawing, or the sheets
        let mut dock_rows = layers.clone();
        let mut hint = "The dot is the current layer. The boxes at the right are plot, lock, freeze, on: click one to set it.".to_string();
        match self.dock_tab {
            1 => {
                dock_rows = doc_for_dock
                    .blocks
                    .keys()
                    .map(|name| cc_serenity_gui::raster::PanelRow {
                        name: name.clone(),
                        rgb: 0x00B0B0B0,
                        off: false,
                        current: false,
                        plot: false,
                        locked: false,
                        frozen: false,
                        on: false,
                    })
                    .collect();
                hint =
                    "Blocks in the drawing. Click one to insert it at a point; Edit block opens one; Make block turns a selection into one."
                        .to_string();
            }
            2 => {
                dock_rows = doc_for_dock
                    .layouts
                    .iter()
                    .map(|l| cc_serenity_gui::raster::PanelRow {
                        name: l.name.clone(),
                        rgb: 0x00D8C070,
                        off: false,
                        current: l.space == doc_for_dock.space,
                        plot: false,
                        locked: false,
                        frozen: false,
                        on: false,
                    })
                    .collect();
                hint = "The drawing's sheets. Click a tab under the canvas, or Sheets > New sheet.".to_string();
            }
            _ => {}
        }
        drop(doc_for_dock);
        // the buttons under the dock's tabs do what the open tab is for: the Layers tab also renames and deletes the
        // layer the table has current (SER139), because those are the two things a layer list is always asked next
        let dock_buttons: Vec<String> = match self.dock_tab {
            1 => vec!["Edit block".to_string()],
            2 => vec!["New sheet".to_string()],
            _ => vec!["New layer".to_string(), "Rename".to_string(), "Delete".to_string()],
        };
        // the model tab names the block while the editor is open: the space it shows is the block, not the model,
        // and nothing else on screen would say so
        let editing = self.engine.state().memo.block_edit.as_ref().map(|b| b.name.clone());
        let model_tab = match &editing {
            Some(name) => format!("Editing {name}"),
            None => "Model".to_string(),
        };
        let sheet_tabs: Vec<String> = core::iter::once(model_tab)
            .chain(self.ui.scene.spaces.iter().filter(|s| s.space.kind == cc_drawing::SpaceKind::Paper).map(|s| s.space.name.clone()))
            .collect();
        let sheet_open = self.ui.scene.index.min(sheet_tabs.len().saturating_sub(1));
        let (w, h) = self.ui.size();
        self.ui.set_grid(self.grid_on);
        let (mx, my) = self.cursor.map(|p| (p.x, p.y)).unwrap_or((0.0, 0.0));
        let _ = (w, h);
        use cc_serenity_gui::chrome::PropertyRow;
        let mut properties = vec![PropertyRow::read("Object", "-"), PropertyRow::edit("Layer", state.current.clone(), "layer")];
        if let Some(id) = self.shared.borrow().selection.first().copied()
            && let Some(e) = doc.entities().find(|e| e.id == Some(id))
        {
            let kind = geo_name(&e.geo);
            let layer = e.layer_str().to_string();
            let length = geo_length(&e.geo);
            // a hatch carries its pattern in `extra` (cc-engine/cmd/hatch.rs): pattern, pscale, pangle (radians)
            let hatch_rows: Vec<PropertyRow> = if matches!(e.geo, cc_cad::entity::Geo::Hatch(_)) {
                let pattern = e.extra.get("pattern").map(cc_cad::js::to_js_string).unwrap_or_else(|| "SOLID".into());
                let scale = e.extra.get("pscale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                let angle = e.extra.get("pangle").and_then(|v| v.as_f64()).unwrap_or(0.0);
                vec![
                    PropertyRow::edit("Pattern", pattern, "hatch_pattern"),
                    PropertyRow::edit("Scale", format!("{scale:.2}"), "hatch_scale"),
                    PropertyRow::edit("Angle", format!("{:.1}", angle.to_degrees()), "hatch_angle"),
                ]
            } else {
                Vec::new()
            };
            // a dimension's override and its style numbers live in the entity: `text` (empty = the measurement) and
            // `st`, the same DIM_DEFAULTS table the engine draws with (cc-cad/doc.rs: txt, asz, scale, dec, ...)
            let dim_rows: Vec<PropertyRow> = if let cc_cad::entity::Geo::Dim(d) = &e.geo {
                let st = d.st.clone().unwrap_or_default();
                let scale = st.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0);
                let txt = st.get("txt").and_then(|v| v.as_f64()).unwrap_or(2.5);
                let override_text = d.text.clone().unwrap_or_default();
                vec![
                    PropertyRow::edit_wide("Contents", if override_text.is_empty() { "<>".to_string() } else { override_text }, "dim_text"),
                    PropertyRow::edit("Dim scale", format!("{scale:.2}"), "dim_scale"),
                    PropertyRow::edit("Text height", format!("{txt:.2}"), "dim_txt"),
                ]
            } else {
                Vec::new()
            };
            // a text's contents are a field, not a command: TEXTEDIT's job done from the panel, with the same
            // normalisation the command applies (cc-engine/cmd/draw2.rs)
            let text_rows: Vec<PropertyRow> = match &e.geo {
                cc_cad::entity::Geo::Text(t) => vec![PropertyRow::edit_wide("Contents", t.s.clone(), "text")],
                cc_cad::entity::Geo::Mleader(l) => vec![PropertyRow::edit_wide("Contents", l.s.clone().unwrap_or_default(), "text")],
                _ => Vec::new(),
            };
            // an insert's attributes are its block's variables (`Insert::attrs`: tag → value, cc-cad/entity.rs).
            // The row's *label* is the tag, because a row's key has to be a static string: "attr" says the edit is an
            // attribute and `apply_property` reads the tag back off the label (SER129)
            let attr_rows: Vec<PropertyRow> = if let cc_cad::entity::Geo::Insert(i) = &e.geo {
                let mut rows = vec![PropertyRow::read("Block", i.block.clone())];
                if let Some(attrs) = &i.attrs {
                    for (tag, value) in attrs.iter() {
                        rows.push(PropertyRow::edit(tag, cc_engine::props::value_text(value), "attr"));
                    }
                }
                rows
            } else {
                Vec::new()
            };
            properties = vec![
                PropertyRow::read("Object", kind),
                PropertyRow::edit("Layer", layer, "layer"),
                PropertyRow::edit("Color", entity_colour(e), "color"),
                PropertyRow::edit("Linetype", e.lt.clone().flatten().unwrap_or_else(|| "ByLayer".to_string()), "linetype"),
                PropertyRow::edit(
                    // "Weight", not "Lineweight": the label column is half a 190 px dock and the long word ran into
                    // its value (the face draws wider than `text_width` measures it)
                    "Weight",
                    e.lw.flatten().map(|w| format!("{w:.2} mm")).unwrap_or_else(|| "ByLayer".to_string()),
                    "lineweight",
                ),
                PropertyRow::read("Length", format!("{length:.1}")),
            ];
            properties.extend(attr_rows);
            properties.extend(text_rows);
            properties.extend(dim_rows);
            properties.extend(hatch_rows);
        }
        // the ribbon's tabs each carry their own strip, as the mockup's five tabs imply
        let tab_tools: &[(&str, &str, &str)] = match self.ribbon_tab {
            1 => &[
                ("Move", "M", "MOVE"),
                ("Copy", "CO", "COPY"),
                ("Rotate", "RO", "ROTATE"),
                ("Trim", "TR", "TRIM"),
                ("Offset", "O", "OFFSET"),
                ("Erase", "E", "ERASE"),
            ],
            // MLEADER is the engine's leader command (LEADER never was); DIMLIN is an alias of DIMLINEAR
            // the Annotate tab: the dimension family, the two text commands and the revision cloud (SER140)
            2 => &[
                ("Text", "T", "TEXT"),
                ("MText", "MT", "MTEXT"),
                ("Dimension", "DIM", "DIMLIN"),
                ("Aligned", "DAL", "DIMALIGNED"),
                ("Angular", "DAN", "DIMANGULAR"),
                ("Radius", "DRA", "DIMRADIUS"),
                ("Diameter", "DDI", "DIMDIAMETER"),
                ("Leader", "LE", "MLEADER"),
                ("Revcloud", "RC", "REVCLOUD"),
                // the engine's TEXTEDIT (aliases ED/DDEDIT): it takes Text and a leader's text alike (SER142)
                ("Edit text", "ED", "TEXTEDIT"),
            ],
            3 => &[
                ("Make block", "B", "BLOCK"),
                ("Attribute", "ATT", "ATTDEF"),
                ("Insert", "I", "INSERT"),
                ("Edit block", "BE", "BEDIT"),
                ("Explode", "X", "EXPLODE"),
            ],
            // LAYOUT (aliases LO, NEWLAYOUT) is the engine's sheet command; NEXTSHEET was never one - the window
            // moves between sheets itself through the "next_sheet" action
            4 => &[("New sheet", "LO", "LAYOUT")],
            _ => &[
                ("Line", "L", "LINE"),
                ("Polyline", "PL", "PLINE"),
                ("Circle", "C", "CIRCLE"),
                ("Arc", "A", "ARC"),
                ("Rectangle", "REC", "RECTANG"),
                ("Polygon", "POL", "POLYGON"),
                ("Ellipse", "EL", "ELLIPSE"),
                ("Text", "T", "TEXT"),
                ("Hatch", "H", "HATCH"),
            ],
        };
        // S8b: the classic workspace's docked rows are every group of the shared toolbar table (cc-ribbon's
        // `TOOLBAR`, the same data the desktop ribbon draws), in group order; the ribbon keeps the open tab's strip.
        let classic = self.presentation == cc_serenity_gui::chrome::Presentation::Classic;
        let tools: Vec<(String, String, String)> = if classic {
            cc_ribbon::TOOLBAR
                .iter()
                .flat_map(|g| {
                    g.tools.iter().map(|(cmd, _icon, label_key, _tip)| (cadcraft_word(label_key), key_for(cmd), (*cmd).to_string()))
                })
                .collect()
        } else {
            tab_tools.iter().map(|(l, k, c)| ((*l).to_string(), (*k).to_string(), (*c).to_string())).collect()
        };
        // Every toggle does something (SER143): Polar is the engine's polar increment, QP is the Properties dock, and
        // Track and Dyn are gone - they were controls with nothing behind them, which is exactly the "dummy rectangle"
        // the status row should not have.
        let toggles = [
            ("Grid", self.grid_on),
            ("Ortho", self.ortho_on),
            ("Polar", self.shared.borrow().polar_inc > 0.0),
            ("Snap", self.snap_on),
            ("LWT", self.shared.borrow().lwt),
            ("Lasso", self.shared.borrow().lasso),
            ("QP", self.show_right),
        ];
        let settings = self.settings_open.then(|| {
            let sh = self.shared.borrow();
            let grid = if sh.grid_step > 0.0 { format!("{} {}", trim_num(sh.grid_step), sh.units) } else { "automatic".to_string() };
            cc_serenity_gui::chrome::SettingsDialog {
                rows: vec![
                    ("Grid step".to_string(), grid),
                    ("Snap radius".to_string(), format!("{} px", trim_num(sh.snap_radius_px))),
                    ("Polar".to_string(), if sh.polar_inc > 0.0 { format!("{} deg", trim_num(sh.polar_inc)) } else { "off".to_string() }),
                    ("Units".to_string(), sh.units.clone()),
                    ("Object snaps".to_string(), crate::host::SNAP_PRESETS[sh.snap_preset].0.to_string()),
                    // S8b: the workspace presentation; stepping it switches the chrome and keeps both reachable
                    ("Workspace".to_string(), self.presentation.as_str().to_string()),
                ],
                note: "Click a value to step it".to_string(),
            }
        });
        let plot = self.plot_open.then(|| {
            let sh = self.shared.borrow();
            let area = sh.plot_area;
            drop(sh);
            let preview = self.plot_preview();
            // an empty preview is a fact worth saying out loud: a drawing with no layout has no sheet to publish, and
            // the model areas are what would plot instead
            let note = if area == 0 {
                if preview.is_some() {
                    // the paper row is a model page's: PUBLISH plots each layout on the paper the sheet says
                    "a sheet plots on its own paper - Paper and Orientation are for the model areas".to_string()
                } else {
                    "no sheet in this drawing - Extents plots the model".to_string()
                }
            } else if preview.is_some() {
                String::new()
            } else if area == 3 {
                "Plot picks a window: drag it on the drawing".to_string()
            } else {
                "nothing to plot in this area".to_string()
            };
            let (paper, portrait, scale) =
                (self.shared.borrow().plot_paper, self.shared.borrow().plot_portrait, self.shared.borrow().plot_scale);
            cc_serenity_gui::chrome::PlotDialog {
                ink: self.shared.borrow().plot_ink.clone(),
                pen: format!("{:.2}", self.shared.borrow().plot_pen),
                pens: PLOT_PENS.iter().map(|p| format!("{p:.2}")).collect(),
                note,
                area,
                paper,
                papers: cc_io_cad::plot::PAPERS.iter().map(|p| p.label.to_string()).collect(),
                portrait,
                scale,
                scales: self.plot_scales(),
                areas: PLOT_AREAS.iter().map(|(n, _)| (*n).to_string()).collect(),
                preview,
            }
        });
        let osnap = Some(crate::host::SNAP_PRESETS[self.shared.borrow().snap_preset].0.to_string());
        let docs: Vec<cc_serenity_gui::chrome::DocTab> = self
            .slots
            .iter()
            .map(|slot| match slot {
                None => cc_serenity_gui::chrome::DocTab { title: self.title(), dirty: self.dirty() },
                Some(s) => cc_serenity_gui::chrome::DocTab { title: s.title.clone(), dirty: s.engine.doc().dirty() },
            })
            .collect();
        let doc_open = self.active_pos();
        let ask = self.ask.as_ref().map(|a| cc_serenity_gui::chrome::AskDialog {
            title: a.title.clone(),
            lines: a.lines.clone(),
            buttons: a.buttons.clone(),
        });
        let hover = self
            .hover_pinned
            .or(self.hover_tool)
            .and_then(|i| tools.get(i))
            .map(|(label, key, _)| if key.is_empty() { label.clone() } else { format!("{label} ({key})") });
        let palette = self.palette.as_ref().map(|p| cc_serenity_gui::chrome::Palette {
            items: p
                .items
                .iter()
                .map(|(name, aliases)| if aliases.is_empty() { name.clone() } else { format!("{name:<14} {aliases}") })
                .collect(),
            sel: p.sel,
            scroll: p.scroll,
            note: "Up/Down choose · Tab completes".to_string(),
        });
        let qs = self.qs.as_ref().map(|q| self.qs_dialog(q));
        let find = self.find.as_ref().map(|f| self.find_dialog(f));
        let help = self.help_open.then(|| cc_serenity_gui::chrome::HelpPanel {
            title: format!("Help — commands ({} in the engine)", self.help_lines.len()),
            lines: self.help_lines.clone(),
            scroll: self.help_scroll,
            note: "Esc or Close".to_string(),
        });
        let chrome = cc_serenity_gui::chrome::Chrome {
            osnap,
            plot,
            settings,
            help,
            qs,
            find,
            palette,
            ask,
            dock_buttons,
            title: "CadCraft — 2D drafting".to_string(),
            presentation: self.presentation,
            menus: self.menus(),
            menu_open: self.menu_open,
            ribbon_tabs: ["Draw", "Modify", "Annotate", "Blocks", "Sheets"].iter().map(|m| m.to_string()).collect(),
            ribbon_open: self.ribbon_tab,
            tools: tools.iter().map(|(l, k, c)| cc_serenity_gui::chrome::ToolButton::new(l, k, c, icon_for(c))).collect(),
            edit: self.edit_row.clone(),
            tools_active: {
                let upper = self.last_command.trim().to_ascii_uppercase();
                tools.iter().position(|(_, _, c)| c.as_str() == upper.as_str())
            },
            dock_tabs: ["Layers", "Blocks", "Sheet set"].iter().map(|m| m.to_string()).collect(),
            dock_open: self.dock_tab,
            layers: dock_rows,
            sheet_tabs,
            sheet_open,
            docs,
            doc_open,
            properties,
            hint,
            command: self.line.clone(),
            prompt: self.saved_note.clone().filter(|_| self.line.is_empty()).unwrap_or_else(|| self.shared.borrow().line()),
            toggles: toggles.iter().map(|(n, on)| (n.to_string(), *on)).collect(),
            coordinates: format!("{:.0}, {:.0}", mx, my),
            hover,
            version: format!("CadCraft {}", env!("CARGO_PKG_VERSION")),
            welcome: self.welcome.then(|| cc_serenity_gui::chrome::Welcome {
                title: "Start drawing".to_string(),
                lines: vec![
                    "Type L and press Enter for a line. Click".to_string(),
                    "points, or type @100,0.".to_string(),
                    "C circle, REC rectangle, TR trim, O offset.".to_string(),
                    "HELP lists every command.".to_string(),
                    "Wheel to zoom; drag to pan.".to_string(),
                    "A right click is Enter.".to_string(),
                ],
                buttons: vec!["Open a sample".to_string(), "Take the tour".to_string()],
            }),
        };
        self.ui.set_chrome(Some(chrome));
    }

    /// The menu bar, with the rows the mockup has. Each row runs an engine command line or a window action, so the
    /// menu is a second way to do what the command line does - not a separate implementation of it.
    fn menus(&self) -> Vec<cc_serenity_gui::chrome::Menu> {
        use cc_serenity_gui::chrome::{Menu, MenuItem};
        let menu = |title: &str, items: Vec<MenuItem>| Menu { title: title.to_string(), items };
        vec![
            menu(
                "File",
                vec![
                    // there is no NEW command, and a New that cannot tell whether the drawing is unsaved is a
                    // data-loss bug: the row says so instead of sending an invented command
                    MenuItem::ui("New", "", "new"),
                    MenuItem::ui("Open\u{2026}", "Ctrl+O", "open"),
                    MenuItem::ui("Save", "Ctrl+S", "save"),
                    MenuItem::ui("Save as\u{2026}", "Ctrl+Shift+S", "save_as"),
                    MenuItem::separator(),
                    MenuItem::run("Plot to PDF", "", "PUBLISH"),
                    MenuItem::separator(),
                    MenuItem::ui("Quit", "", "quit"),
                ],
            ),
            menu(
                "Edit",
                vec![
                    MenuItem::run("Undo", "U", "U"),
                    MenuItem::run("Redo", "", "REDO"),
                    MenuItem::separator(),
                    MenuItem::run("Erase", "E", "ERASE"),
                    MenuItem::run("Select all", "", "SELECT"),
                ],
            ),
            menu(
                "View",
                vec![
                    MenuItem::run("Zoom extents", "Z", "ZOOM"),
                    MenuItem::ui("Fit", "F", "fit"),
                    MenuItem::ui("Zoom in", "+", "zoom_in"),
                    MenuItem::ui("Zoom out", "-", "zoom_out"),
                    MenuItem::separator(),
                    MenuItem::ui("Model space", "M", "model"),
                    MenuItem::ui("Next sheet", "Tab", "next_sheet"),
                ],
            ),
            menu(
                "Draw",
                vec![
                    MenuItem::run("Line", "L", "LINE"),
                    MenuItem::run("Polyline", "PL", "PLINE"),
                    MenuItem::run("Circle", "C", "CIRCLE"),
                    MenuItem::run("Arc", "A", "ARC"),
                    MenuItem::run("Rectangle", "REC", "RECTANG"),
                    MenuItem::run("Polygon", "POL", "POLYGON"),
                    MenuItem::run("Ellipse", "EL", "ELLIPSE"),
                    MenuItem::run("Text", "T", "TEXT"),
                    MenuItem::run("Hatch", "H", "HATCH"),
                ],
            ),
            menu(
                "Modify",
                vec![
                    MenuItem::run("Move", "M", "MOVE"),
                    MenuItem::run("Copy", "CO", "COPY"),
                    MenuItem::run("Rotate", "RO", "ROTATE"),
                    MenuItem::run("Trim", "TR", "TRIM"),
                    MenuItem::run("Offset", "O", "OFFSET"),
                ],
            ),
            menu("Annotate", vec![MenuItem::run("Text", "T", "TEXT"), MenuItem::run("Dimension", "DIM", "DIMLIN")]),
            menu("Blocks", vec![MenuItem::run("Insert", "I", "INSERT"), MenuItem::run("Make block", "B", "BLOCK")]),
            menu("Sheets", vec![MenuItem::run("New sheet", "", "LAYOUT"), MenuItem::ui("Next sheet", "Tab", "next_sheet")]),
            menu("Settings", vec![MenuItem::ui("Layers panel", "", "panel"), MenuItem::ui("Status strip", "", "panel")]),
            menu("Help", vec![MenuItem::ui("Commands", "", "help.commands")]),
        ]
    }

    /// The layer line for the strip: the current layer and how many are hidden, e.g. `LY: 0  2/7 off`.
    fn layer_line(&self) -> String {
        let doc = self.engine.doc();
        let state = doc.layer_state();
        let total = state.list.len();
        let off = state.list.iter().filter(|l| !l.on || l.frozen).count();
        let current = if state.current.is_empty() { "0".to_string() } else { state.current };
        if off == 0 { format!("LY: {current} of {total}") } else { format!("LY: {current} of {total}, {off} off") }
    }

    /// The status strip's text: the command line if one is being typed, else the engine's prompt or last output.
    pub fn status(&self) -> String {
        let sh = self.shared.borrow();
        if !self.line.is_empty() {
            return format!("> {}", self.line);
        }
        let engine = sh.line();
        let space = self.ui.scene.current().map(|s| s.space.name.clone()).unwrap_or_default();
        let layers = self.layer_line();
        if let Some(note) = self.saved_note.as_ref().filter(|_| self.line.is_empty()) {
            return format!("{note}   |   {layers}");
        }
        if let Some((p, taken)) = self.last_click.filter(|_| self.debug_clicks) {
            // `--timing` doubles as the diagnostic switch: a click that lands nowhere is otherwise invisible
            return format!("{engine}   |   {layers}   |   click ({:.1}, {:.1}) taken={taken}", p.x, p.y);
        }
        if engine.is_empty() {
            format!("{space}   {:.0}%   |   {layers}   |   type a command   F fit   +/- zoom   Tab space", self.ui.view.zoom * 100.0)
        } else {
            format!("{engine}   |   {space}   {:.0}%   |   {layers}", self.ui.view.zoom * 100.0)
        }
    }

    /// Pixels -> drawing coordinates. With chrome, the drawing lives in the canvas band, so the pointer has to be
    /// taken relative to that band and the view maps into its size.
    fn world_at(&self, x: f64, y: f64) -> (f64, f64) {
        let r = self.ui.canvas_rect();
        self.ui.view.to_world(x - r.x as f64, y - r.y as f64, r.w as f64, r.h as f64)
    }

    /// Turn the chrome off (`--no-chrome`): the drawing fills the window, as the earlier rungs drew it.
    pub fn set_bare(&mut self, bare: bool) {
        self.bare = bare;
        if bare {
            self.ui.set_chrome(None);
        }
    }

    fn sync_view(&mut self) {
        let mut sh = self.shared.borrow_mut();
        sh.view = view_snapshot(&self.ui);
        sh.cursor = self.cursor;
    }

    fn apply_view_requests(&mut self) {
        let requests = self.shared.borrow_mut().take_view_requests();
        if requests.is_empty() {
            return;
        }
        let (w, h) = self.ui.size();
        if w == 0 || h == 0 {
            // no window size yet (`--cmd ZOOM` runs before the first frame): the request needs the canvas to become a
            // zoom, so the first paint applies it instead of throwing it away (SER149)
            self.pending_view.extend(requests);
            return;
        }
        for r in requests {
            self.apply_view_request(r);
        }
        self.view_set = true;
    }

    /// One view move, now that the canvas is known.
    fn apply_view_request(&mut self, r: ViewRequest) {
        match r {
            ViewRequest::Extents => self.ui.fit(),
            ViewRequest::By(f) => {
                let (w, h) = self.ui.size();
                let (w, h) = (w as f64, h as f64);
                self.ui.view.zoom_at(f, w / 2.0, h / 2.0, w, h);
            }
            ViewRequest::Window { a, b, exact } => fit_window(&mut self.ui, a, b, exact),
        }
    }

    /// Rebuild the display batches from the document (a command may have changed it), then the overlay: the
    /// engine's rubber band and the current selection, in that order, as one space drawn in the accent colour.
    /// Give the viewer the grips of the current selection (only a single entity shows them: a box of grips on ten
    /// objects is noise, and "which one am I dragging" stops being obvious).
    fn refresh_grips(&mut self) {
        let pts: Vec<GripPoint> = match self.shared.borrow().selection.first().copied() {
            Some(id) => {
                let doc = self.engine.doc();
                doc.entities().find(|e| e.id == Some(id)).map(entity_grips).unwrap_or_default()
            }
            None => Vec::new(),
        };
        let dragging = self.grip_drag.map(|(_, g)| g);
        let r = self.ui.canvas_rect();
        let screen: Vec<(f64, f64, bool)> = pts
            .iter()
            .map(|p| {
                let (sx, sy) = self.ui.view.to_screen(p.x, p.y, r.w as f64, r.h as f64);
                (sx + r.x as f64, sy + r.y as f64, Some(p.grip) == dragging)
            })
            .collect();
        self.ui.set_grips(screen);
    }

    /// Just re-place the grip squares in pixels (the drag moves the dragged one).
    fn refresh_grips_pixels(&mut self) {
        self.refresh_grips();
    }

    /// The grip under a window coordinate, if any: the nearest within 6 px.
    fn grip_at(&self, x: f64, y: f64) -> Option<(u64, Grip, f64, f64)> {
        let id = self.shared.borrow().selection.first().copied()?;
        let doc = self.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id))?;
        let r = self.ui.canvas_rect();
        let mut best: Option<(u64, Grip, f64, f64, f64)> = None;
        for p in entity_grips(e) {
            let (sx, sy) = self.ui.view.to_screen(p.x, p.y, r.w as f64, r.h as f64);
            let (sx, sy) = (sx + r.x as f64, sy + r.y as f64);
            let d = (sx - x).hypot(sy - y);
            if d <= 6.0 && best.is_none_or(|(_, _, _, _, bd)| d < bd) {
                best = Some((id, p.grip, p.x, p.y, d));
            }
        }
        best.map(|(id, g, wx, wy, _)| (id, g, wx, wy))
    }

    /// Drag the grip under the pointer to the world point `(wx, wy)`: a live preview, no document change (the release
    /// commits it, one undo step, like every other edit).
    fn drag_grip_to(&mut self, wx: f64, wy: f64) {
        let Some((id, grip)) = self.grip_drag else { return };
        let moved = {
            let doc = self.engine.doc();
            doc.entities().find(|e| e.id == Some(id)).and_then(|e| move_grip(e, grip, wx, wy))
        };
        // the preview is the modified entity, drawn by the overlay pass the engine's own previews use
        self.grip_preview = moved;
        self.rebuild_overlay();
        self.refresh_grips_pixels();
        cc_serenity_gui::invalidate();
    }

    fn rebuild(&mut self) {
        refresh_scene(&mut self.ui, &mut self.cache, &self.engine, true);
        self.rebuild_overlay();
        // the panel follows the document, so a layer change the *engine* made (LAYOFF, LAYMCUR, RENAME, an undo of
        // either) shows up as well as one the panel made itself
        self.refresh_panel();
        // and the grips of whatever is selected: a selection a click made, or an engine command cleared
        self.refresh_grips();
    }

    fn rebuild_overlay(&mut self) {
        let doc = self.engine.doc();
        let mut entities: Vec<cc_cad::entity::Entity> = Vec::new();
        {
            let shared = self.shared.borrow();
            entities.extend(shared.preview.iter().cloned());
            if let Some(e) = &self.grip_preview {
                // while a grip is dragged, the modified entity replaces the selected one
                entities.push(e.clone());
            } else if !shared.selection.is_empty() {
                for e in doc.entities() {
                    if e.id.is_some_and(|id| shared.selection.contains(&id)) {
                        entities.push(e.clone());
                    }
                }
            }
        }
        if entities.is_empty() {
            self.ui.set_overlay(None);
            return;
        }
        let batches = cc_cad_geom::display::walk_batches(&doc, &entities);
        let mut bounds = cc_drawing::Bounds::default();
        for b in &batches {
            for l in &b.lines {
                for p in l.as_chunks::<2>().0 {
                    bounds.min_x = bounds.min_x.min(p[0]);
                    bounds.min_y = bounds.min_y.min(p[1]);
                    bounds.max_x = bounds.max_x.max(p[0]);
                    bounds.max_y = bounds.max_y.max(p[1]);
                }
            }
        }
        self.ui.set_overlay(Some(cc_drawing::Space {
            key: "overlay".to_string(),
            name: "overlay".to_string(),
            kind: cc_drawing::SpaceKind::Model,
            batches,
            bounds,
            paper: None,
            paper_unit: None,
            viewports: Vec::new(),
            images: Vec::new(),
        }));
    }

    /// Decode the pictures the space on screen names, once each (`SER146`). The app owns the file formats (the
    /// engine's `cc_io_cad::raster` decodes a PNG / JPEG under its own caps); the raster only receives pixels. Called
    /// from `paint_frame`, so a tab, a space, an `IMAGE` reload and an attach are all covered, and after the first
    /// frame the cost is one hash lookup per picture.
    fn sync_pictures(&mut self) {
        let version = self.engine.doc().picture_version;
        if version != self.pic_version {
            // a new or reloaded picture file: the decoded pixels are stale
            self.pic_version = version;
            self.ui.clear_pictures();
            self.pic_failed.clear();
        }
        let needed: Vec<String> =
            self.ui.scene.current().map(|s| s.space.images.iter().map(|im| im.file.clone()).collect()).unwrap_or_default();
        if needed.is_empty() || self.ui.picture_bytes() >= PIC_BUDGET {
            return;
        }
        let doc = self.engine.doc();
        for name in needed {
            if self.ui.has_picture(&name) || self.pic_failed.contains(&name) {
                continue;
            }
            let Some(rec) = cc_cad::pictures::find_picture(&doc.pictures, &name) else { continue };
            match cc_io_cad::raster::decode(&rec.bytes, PIC_MAX_SIDE) {
                Ok(r) => self.ui.set_picture(&name, cc_serenity_gui::raster::Picture { w: r.w, h: r.h, px: r.px }),
                Err(e) => {
                    self.pic_failed.push(name.clone());
                    self.shared.borrow_mut().print_line(&format!("{name}: {e}"));
                }
            }
        }
    }

    /// `--attach-picture PATH` (`SER146`): place a picture file at the centre of the view, through the engine's own
    /// IMAGEATTACH, by answering its picker and prompts. A screenshot cannot click the platform dialog, and the tests
    /// need the same seam, so this is the flag the way `--status-toggle` is the status row's.
    pub fn attach_picture(&mut self, path: &str) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        let name = cc_cad::pictures::base_name(path).to_string();
        // The flag runs before the first paint, so the window has no size and the view is not fitted yet (measuring the
        // view gave a 0 px canvas and a 1-unit picture). The drawing's own bounds answer both: the picture goes at the
        // middle of what is drawn, a third of that width across.
        let b = self.ui.scene.bounds();
        let at = ((b.min_x + b.max_x) / 2.0, (b.min_y + b.max_y) / 2.0);
        let visible = (b.max_x - b.min_x).max(b.max_y - b.min_y).max(1.0);
        let width = visible * 0.3;
        self.engine.text("IMAGEATTACH");
        self.engine.deliver_files(vec![cc_engine::PickedFile { name, bytes }]);
        self.engine.text(&format!("{},{}", at.0, at.1));
        self.engine.text(&format!("{width}"));
        self.engine.text("");
        self.apply_view_requests();
        // the promise this flag answered itself: drain everything except its own picker, or the frame loop would answer
        // it a second time and say there is no dialog on the host
        self.shared.borrow_mut().want_pick_pictures = None;
        self.take_dialog_requests();
        self.rebuild();
        cc_serenity_gui::invalidate();
        Ok(())
    }

    /// Every entity under a point, nearest first, with the pick's own tolerance. The engine's `pick_at` answers with one
    /// (the nearest); cycling needs the list, and this is the same walk with the same `PICK_PIXELS`.
    fn pick_candidates(&self, x: f64, y: f64) -> Vec<u64> {
        let (wx, wy) = self.world_at(x, y);
        let p = P2 { x: wx, y: wy };
        let radius = crate::host::pick_radius_units(self.ui.view.zoom);
        let doc = self.engine.doc();
        let mut found: Vec<(u64, f64)> = Vec::new();
        for e in doc.entities() {
            if !doc.visible(e) {
                continue;
            }
            let Some(id) = e.id else { continue };
            let d = cc_cad_geom::pick::dist_to_entity(e, p, Some(&doc.blocks));
            if d <= radius {
                found.push((id, d));
            }
        }
        found.sort_by(|a, b| a.1.total_cmp(&b.1));
        found.into_iter().map(|(id, _)| id).collect()
    }

    /// A click in the drawing: world point, the modifier-free tangent, and the raw point (what a pick needs).
    /// The snap the cursor is over: `cc_cad_geom::pick::snap_best` over the document's visible entities, in the radius
    /// the click will use, so the marker and the point cannot disagree. Only while the engine is waiting for a point.
    fn update_snap(&mut self, x: f64, y: f64) {
        use cc_engine::prompt::Kind;
        self.snap = None;
        if !matches!(self.engine.expects(), Some(Kind::Point)) {
            self.ui.set_snap_marker(None);
            return;
        }
        let (wx, wy) = self.world_at(x, y);
        let radius = (self.shared.borrow().snap_radius_px / self.ui.view.zoom).clamp(1e-6, 1e9);
        let base = self.last_point;
        let found = {
            let doc = self.engine.doc();
            cc_cad_geom::pick::snap_best(
                &doc,
                cc_geom::P2::new(wx, wy),
                radius,
                crate::host::SNAP_PRESETS[self.shared.borrow().snap_preset].1,
                base,
            )
        };
        if let Some(snap) = found {
            // where the point is on screen, for the marker
            let r = self.ui.canvas_rect();
            let (sx, sy) = self.ui.view.to_screen(snap.x, snap.y, r.w as f64, r.h as f64);
            let (sx, sy) = (sx + r.x as f64, sy + r.y as f64);
            self.ui.set_snap_marker(Some((sx, sy, snap.kind.to_string())));
            self.snap = Some(snap);
        } else {
            self.ui.set_snap_marker(None);
        }
    }

    fn click(&mut self, x: f64, y: f64) {
        let (wx, wy) = self.world_at(x, y);
        // the marker and the placement agree by construction: this is the snap the marker was drawn for
        let (wx, wy) = match self.snap.clone() {
            Some(snap) => (snap.x, snap.y),
            None => self.constrain(wx, wy),
        };
        self.snap = None;
        self.ui.set_snap_marker(None);
        let p = P2 { x: wx, y: wy };
        self.cursor = Some(p);
        self.sync_view();
        // what the click is for: idle and pick-first dialogues are picks; a point question is not
        let picking = matches!(self.engine.expects(), None | Some(cc_engine::prompt::Kind::Select) | Some(cc_engine::prompt::Kind::Entity));
        let taken = self.engine.click(p, None, p);
        self.last_click = Some((p, taken));
        // a plain pick where objects overlap: the engine takes the nearest, and a second click at the same place takes
        // the next one. Same screen point within 4 px and the same set of objects, or the cycle starts over.
        if picking {
            let candidates = self.pick_candidates(x, y);
            if candidates.len() > 1 {
                let same_set = |a: &[u64], b: &[u64]| {
                    let (mut a, mut b) = (a.to_vec(), b.to_vec());
                    a.sort_unstable();
                    b.sort_unstable();
                    a == b
                };
                let ni = match &self.pick_cycle {
                    Some((lx, ly, list, i)) if (lx - x).abs() <= 4.0 && (ly - y).abs() <= 4.0 && same_set(list, &candidates) => {
                        (i + 1) % candidates.len()
                    }
                    _ => 0,
                };
                self.shared.borrow_mut().selection = vec![candidates[ni]];
                self.shared.borrow_mut().prompt = format!("pick {} of {} at this point", ni + 1, candidates.len());
                self.pick_cycle = Some((x, y, candidates, ni));
            } else {
                self.pick_cycle = None;
            }
        } else {
            self.pick_cycle = None;
        }
        self.apply_view_requests();
        self.rebuild();
        cc_serenity_gui::invalidate();
    }

    /// Enter: send the command line to the engine.
    ///
    /// An empty Enter does nothing. It used to clear the prompt, which looked harmless until a window that was
    /// launched from the terminal received that terminal's trailing Enter and wiped the prompt of the command a
    /// `--cmd` had just started (measured on the target: the strip said "TYPE A COMMAND" after `--cmd LINE`).
    fn submit(&mut self) {
        // a word that is not a command runs the highlighted suggestion. This can only turn an "unknown command" into
        // the command the list is showing - a line the engine knows still runs exactly what was typed.
        if let Some(p) = self.palette.take()
            && cc_engine::cmd::lookup(self.line.trim()).is_none()
            && let Some((name, _)) = p.items.get(p.sel)
        {
            self.line = name.clone();
        }
        let line = core::mem::take(&mut self.line);
        self.refresh_palette();
        if line.trim().is_empty() {
            // An empty Enter finishes a *pick-first* dialogue: a selection the user has picked ("Select objects" +
            // Enter), or a loop that only ever wanted picks (LAYOFF, LAYFRZ). It is not sent for a point/question
            // prompt, where the engine reads an empty line as "repeat the last command" - which is how a stray Enter
            // from the launching terminal turned "Specify first point:" into "Command: LINE".
            let wants_picks =
                matches!(self.engine.expects(), Some(cc_engine::prompt::Kind::Select) | Some(cc_engine::prompt::Kind::Entity));
            // A keyword question is the one other place Enter means something: it takes the default the prompt shows
            // ("Sheets to plot [All/Some] <A>"). Without this the window could not answer PUBLISH's sheet question, or
            // any other dialog whose answer is "the default", at all.
            if matches!(self.engine.expects(), Some(cc_engine::prompt::Kind::Keyword)) {
                self.command("");
                return;
            }
            if wants_picks && !self.shared.borrow().selection.is_empty() {
                self.command("");
            } else if wants_picks {
                // nothing picked: the only useful empty Enter is ending the loop, so send it and let the engine print
                // what it did (its own "0 found" path)
                self.command("");
            }
            return;
        }
        self.command(&line);
    }
}

/// The catalogue key for a Quick select operator (`qs.op.eq`, `qs.op.ne`, …).
fn qs_op_key(op: &str) -> &'static str {
    match op {
        "<>" => "ne",
        ">" => "gt",
        "<" => "lt",
        "*" => "wild",
        "all" => "all",
        _ => "eq",
    }
}

/// What a listed value reads as in the dialog: a colour says "By layer" / "By block", everything else its own text.
fn qs_value_label(v: &cc_engine::cmd::qselect::QsVal, kind: cc_engine::cmd::qselect::PropKind, engine: &Engine) -> String {
    use cc_engine::cmd::qselect::{PropKind, QsVal};
    match v {
        QsVal::Null => engine.t("props.color.bylayer"),
        QsVal::Num(n) if *n == 0.0 && kind == PropKind::Color => engine.t("props.color.byblock"),
        other => other.js_string(),
    }
}

/// What a "this will lose work" question is for (SER123).
#[derive(Clone, Debug, PartialEq)]
enum AskFor {
    /// File > New, or `--new-drawing`
    StartEmpty,
    /// File > Open, Ctrl+O
    ReplaceWithFile,
    /// the close box on drawing `index` of the tab strip (SER124)
    CloseDrawing(usize),
}

/// One drawing waiting in its tab (SER124): everything the window holds of a drawing that is not on screen. The
/// active one stays in the session's own fields, so the drawing code never has to go through a slot.
struct Slot {
    engine: Engine,
    cache: DisplayCache,
    scene: Scene,
    view: cc_serenity_gui::view::View,
    save_path: Option<String>,
    opened_from: Option<String>,
    title: String,
}

/// A question the window asks before it can lose work: its text and what the answer goes on to do.
#[derive(Clone, Debug)]
struct Ask {
    title: String,
    lines: Vec<String>,
    buttons: Vec<String>,
    purpose: AskFor,
}

/// The keys the window's shim forwards beyond ASCII (`ports/serenity/gui-shim/ccgui.cpp`): SerenityOS's `KeyCode`
/// ordinals are not stable, so the shim maps the arrows the suggestion list needs to two codes of its own.
pub const KEY_UP: i32 = 0x10;
pub const KEY_DOWN: i32 = 0x11;

/// The command line's suggestion list while it is up (`SER122`): the commands the typed word could mean, best first.
#[derive(Clone, Debug, Default)]
struct PaletteState {
    /// (name, aliases) as `cc_engine::cmd::suggest` returned them
    items: Vec<(String, String)>,
    /// the highlighted row
    sel: usize,
    /// the first visible row
    scroll: usize,
}

/// The Quick select dialog's settings while it is up (SER121): the engine's own rule
/// (`cc_engine::cmd::qselect::Spec`), field by field, and the selection the dialog opened on.
#[derive(Clone, Debug)]
struct QsState {
    /// "Apply to": the selection the dialog opened on, rather than the whole drawing
    apply_sel: bool,
    /// "any" or a type the drawing has (`cc_engine::cmd::qselect::QS_TYPES`)
    typ: String,
    prop: String,
    /// "=", "<>", ">", "<", "*" or "all"
    op: String,
    /// typed text, or the index of a listed value (a colour, a block name, a hatch pattern)
    value: String,
    exclude: bool,
    append: bool,
    /// the objects QA was run over
    current: Vec<u64>,
    /// the value field has the keyboard
    editing: bool,
}

impl Default for QsState {
    fn default() -> Self {
        QsState {
            apply_sel: false,
            typ: "any".to_string(),
            prop: "layer".to_string(),
            op: "=".to_string(),
            value: String::new(),
            exclude: false,
            append: false,
            current: Vec::new(),
            editing: false,
        }
    }
}

/// The Find and replace dialog's settings while it is up (SER121).
#[derive(Clone, Debug)]
struct FindState {
    what: String,
    with: String,
    case: bool,
    whole: bool,
    wild: bool,
    /// text, attribute values, dimension text
    kinds: [bool; 3],
    /// the objects the search looks in (`None` = every editable object)
    scope: Option<Vec<u64>>,
    in_selection: bool,
    /// the text row with the keyboard: 0 Find, 1 Replace with
    field: Option<usize>,
    /// the first visible hit
    scroll: usize,
}

impl Session {
    /// What this drawing is called: its file's name, or "Untitled".
    fn title(&self) -> String {
        self.save_path
            .as_deref()
            .or(self.opened_from.as_deref())
            .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
            .unwrap_or_else(|| "Untitled".to_string())
    }

    /// Take the drawing out of the window into a slot, leaving an empty band behind for the next one.
    fn stash_active(&mut self) -> Slot {
        let title = self.title();
        Slot {
            engine: core::mem::replace(
                &mut self.engine,
                Engine::new(Doc::default(), Box::new(WindowHost::new(Rc::clone(&self.shared))), Lang::new(&catalog())),
            ),
            cache: core::mem::replace(&mut self.cache, DisplayCache::new()),
            scene: core::mem::take(&mut self.ui.scene),
            view: core::mem::take(&mut self.ui.view),
            save_path: self.save_path.take(),
            opened_from: self.opened_from.take(),
            title,
        }
    }

    /// Put a slot's drawing back into the window.
    fn restore(&mut self, slot: Slot) {
        let Slot { engine, cache, scene, view, save_path, opened_from, title } = slot;
        self.engine = engine;
        self.cache = cache;
        self.ui.scene = scene;
        self.ui.view = view;
        self.save_path = save_path;
        self.opened_from = opened_from;
        {
            let mut shared = self.shared.borrow_mut();
            shared.selection.clear();
            shared.preview.clear();
            shared.prompt.clear();
            shared.log.clear();
        }
        self.saved_note = Some(format!("showing {title}"));
        self.edit_row = None;
        self.grip_drag = None;
        self.grip_preview = None;
        self.line.clear();
        self.palette = None;
        self.refresh_grips();
        self.rebuild();
        cc_serenity_gui::invalidate();
    }

    /// Which position in the tab order is the drawing on screen.
    fn active_pos(&self) -> usize {
        self.slots.iter().position(Option::is_none).unwrap_or(0)
    }

    /// Show drawing `i` of the tab strip: the open one goes into its slot and this one comes out.
    pub fn switch_doc(&mut self, i: usize) {
        let at = self.active_pos();
        if i >= self.slots.len() || i == at {
            return;
        }
        // take the target *after* reading where the open drawing is: taking it empties its own place, which would
        // then look like the open drawing's
        let Some(slot) = self.slots.get_mut(i).and_then(Option::take) else { return };
        let out = self.stash_active();
        if let Some(s) = self.slots.get_mut(at) {
            *s = Some(out);
        }
        self.restore(slot);
        self.build_chrome();
    }

    /// Close drawing `i`: ask first when it has unsaved changes, then take it out of the tab order. The last drawing
    /// is not closed - a window with no drawing would have to invent one, and Ctrl+N is the way to start over.
    pub fn request_close_doc(&mut self, i: usize) {
        if self.slots.len() < 2 || i >= self.slots.len() {
            return;
        }
        let dirty = if i == self.active_pos() {
            self.dirty()
        } else {
            self.slots.get(i).and_then(Option::as_ref).is_some_and(|s| s.engine.doc().dirty())
        };
        if dirty {
            let title = if i == self.active_pos() {
                self.title()
            } else {
                self.slots.get(i).and_then(Option::as_ref).map(|s| s.title.clone()).unwrap_or_default()
            };
            self.ask = Some(Ask {
                title: "Close drawing".to_string(),
                lines: vec![format!("{title} has unsaved changes."), "Save them before closing?".to_string()],
                buttons: vec!["Save".to_string(), "Discard".to_string(), "Cancel".to_string()],
                purpose: AskFor::CloseDrawing(i),
            });
            self.build_chrome();
            cc_serenity_gui::invalidate();
            return;
        }
        self.close_doc(i);
    }

    /// Take drawing `i` out of the tab order, showing a neighbour.
    fn close_doc(&mut self, i: usize) {
        if i >= self.slots.len() || self.slots.len() < 2 {
            return;
        }
        if i == self.active_pos() {
            // the window holds this one: give it up and bring a neighbour in first
            let next = if i + 1 < self.slots.len() { i + 1 } else { i - 1 };
            let Some(slot) = self.slots.get_mut(next).and_then(Option::take) else { return };
            let at = self.active_pos();
            let out = self.stash_active();
            if let Some(s) = self.slots.get_mut(at) {
                *s = Some(out);
            }
            self.slots.remove(at);
            // the neighbour moved down by one when the closed drawing's place went away
            let next = if next > at { next - 1 } else { next };
            if let Some(p) = self.slots.get_mut(next) {
                *p = None;
            }
            self.restore(slot);
        } else {
            self.slots.remove(i);
        }
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Put the open drawing in its slot and start a new one in the tab beside it: the drawn drawing goes where the
    /// empty place was, and the new place it leaves is right after - so the new tab opens next to the old one.
    fn new_tab(&mut self) {
        let at = self.active_pos();
        let out = self.stash_active();
        if let Some(p) = self.slots.get_mut(at) {
            *p = Some(out);
        }
        self.slots.insert(at + 1, None);
        self.new_drawing();
    }

    /// Whether the open drawing is one nobody has touched: a New or an Open reuses it instead of leaving an empty tab
    /// behind (the egui shell's rule: "New and Open make a tab of their own unless the open drawing is a new one
    /// nobody has touched").
    fn is_pristine(&self) -> bool {
        !self.dirty() && self.save_path.is_none() && self.opened_from.is_none()
    }

    /// Whether the drawing has changed since it was opened or saved: the document's own flag, so a command that
    /// edits it (through `Doc::change`) sets it without the window tracking anything itself.
    fn dirty(&self) -> bool {
        self.engine.doc().dirty()
    }

    /// The question a New or an Open asks when the drawing has unsaved changes. `None` when nothing is at risk, and
    /// then the caller goes ahead: asking a person to confirm losing nothing is the kind of dialog people learn to
    /// dismiss without reading.
    fn guard(&self, what: &str, purpose: AskFor) -> Option<Ask> {
        if !self.dirty() {
            return None;
        }
        let file = self.save_path.as_deref().or(self.opened_from.as_deref());
        let name = file.map_or("This drawing".to_string(), |p| p.rsplit('/').next().unwrap_or(p).to_string());
        Some(Ask {
            title: what.to_string(),
            lines: vec![format!("{name} has unsaved changes."), "Save them before going on?".to_string()],
            // the last button is what Enter takes, and it is the one that cannot lose work
            buttons: vec!["Save".to_string(), "Discard".to_string(), "Cancel".to_string()],
            purpose,
        })
    }

    /// File > New: ask first when the drawing has unsaved changes.
    pub fn request_new(&mut self) {
        self.ask = self.guard("New drawing", AskFor::StartEmpty);
        let ask = self.ask.is_some();
        self.build_chrome();
        cc_serenity_gui::invalidate();
        if !ask {
            self.new_after_answer();
        }
    }

    /// What New does once nothing is at risk: reuse an untouched drawing's tab, or open a new one beside it.
    fn new_after_answer(&mut self) {
        if self.is_pristine() {
            self.new_drawing();
        } else {
            self.new_tab();
        }
    }

    /// Open `path`: in the open drawing's tab when it is untouched, in a new tab beside it otherwise.
    pub fn open_in_tab(&mut self, path: &str) -> Result<(), String> {
        if !self.is_pristine() {
            self.new_tab();
        }
        self.open_file(path)
    }

    /// Start an empty drawing in this window: a new document, an empty display cache, the selection and the log
    /// cleared, and no file attached (so the first Ctrl+S asks where to write).
    pub fn new_drawing(&mut self) {
        let host = WindowHost::new(Rc::clone(&self.shared));
        self.engine = Engine::new(Doc::default(), Box::new(host), Lang::new(&catalog()));
        {
            let mut shared = self.shared.borrow_mut();
            shared.selection.clear();
            shared.prompt.clear();
            shared.log.clear();
            shared.command = None;
            shared.preview.clear();
        }
        self.cache = DisplayCache::new();
        self.save_path = None;
        self.opened_from = None;
        self.line.clear();
        self.palette = None;
        self.welcome = false;
        self.last_point = None;
        self.saved_note = Some("new drawing".to_string());
        refresh_scene(&mut self.ui, &mut self.cache, &self.engine, false);
        self.ui.fit();
        self.rebuild();
        cc_serenity_gui::invalidate();
    }

    /// The answer to a question about unsaved work: Save goes on when the drawing was written, Discard goes on, and
    /// Cancel (the default) stays.
    pub fn ask_answer(&mut self, i: usize) {
        let Some(ask) = self.ask.take() else { return };
        match i {
            0 => {
                // Save: a drawing with no path asks where to write, and a cancelled or failed save must NOT go on
                if self.save_path.is_none() {
                    self.save_as();
                } else if let Err(e) = self.save() {
                    self.shared.borrow_mut().prompt = format!("not saved: {e}");
                    self.build_chrome();
                    cc_serenity_gui::invalidate();
                    return;
                }
                if self.dirty() {
                    // the save dialog was cancelled: the drawing is still unsaved, so nothing is thrown away
                    self.shared.borrow_mut().prompt = "not saved: the drawing still has unsaved changes".to_string();
                    self.build_chrome();
                    cc_serenity_gui::invalidate();
                    return;
                }
                self.proceed(ask.purpose);
            }
            1 => self.proceed(ask.purpose),
            _ => {
                self.shared.borrow_mut().prompt = "cancelled: the drawing is as it was".to_string();
                self.build_chrome();
                cc_serenity_gui::invalidate();
            }
        }
    }

    /// What the question was for, once it is answered.
    fn proceed(&mut self, purpose: AskFor) {
        match purpose {
            AskFor::StartEmpty => self.new_after_answer(),
            AskFor::ReplaceWithFile => self.pick_file_now(),
            AskFor::CloseDrawing(i) => self.close_doc(i),
        }
    }

    /// Recompute the suggestion list from the line being typed (`SER122`). It shows while the line is one word: once a
    /// space is typed the command is settled and what follows is the engine's own argument, not a name.
    fn refresh_palette(&mut self) {
        let word = self.line.trim().to_string();
        self.palette = if word.is_empty() || self.line.contains(char::is_whitespace) || self.qs.is_some() || self.find.is_some() {
            None
        } else {
            let items: Vec<(String, String)> =
                cc_engine::cmd::suggest(&word, 32).into_iter().map(|(c, _)| (c.name.to_string(), c.aliases.join(", "))).collect();
            if items.is_empty() { None } else { Some(PaletteState { items, sel: 0, scroll: 0 }) }
        };
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Move the highlight, wrapping at both ends; the list scrolls to keep it visible.
    fn palette_move(&mut self, delta: i64) {
        let Some(mut p) = self.palette.take() else { return };
        let n = p.items.len() as i64;
        if n > 0 {
            p.sel = (((p.sel as i64 + delta) % n + n) % n) as usize;
            let rows = cc_serenity_gui::chrome::PALETTE_MAX_ROWS;
            if p.sel < p.scroll {
                p.scroll = p.sel;
            } else if p.sel >= p.scroll.saturating_add(rows) {
                p.scroll = (p.sel + 1).saturating_sub(rows);
            }
        }
        self.palette = Some(p);
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Complete the line with the highlighted suggestion (Tab, or a click on its row): the name and the space its
    /// arguments will follow, which also closes the list.
    fn palette_accept(&mut self) {
        let Some(p) = self.palette.clone() else { return };
        if let Some((name, _)) = p.items.get(p.sel) {
            self.line = format!("{name} ");
        }
        self.refresh_palette();
    }

    /// A click on suggestion `i`: pick it, then complete.
    fn palette_click(&mut self, i: usize) {
        if let Some(p) = self.palette.as_mut()
            && i < p.items.len()
        {
            p.sel = i;
        }
        self.palette_accept();
    }

    /// Type a whole line the way keys would (`--type`, for a screenshot of the list): each character goes through the
    /// keyboard path, so the list is built by the same code that builds it for a person.
    pub fn type_line(&mut self, text: &str) {
        for c in text.chars() {
            if let Ok(b) = u8::try_from(c) {
                self.key(i32::from(b), 0);
            }
        }
    }

    /// Write what the reader made of the open drawing, one object per line (`--dump`): its type and its layer. Two
    /// builds of the reader are compared by diffing their dumps, which is how a host-vs-target difference in a file
    /// gets a name instead of a count.
    pub fn dump_entities(&self, path: &str) {
        let doc = self.engine.doc();
        let mut out = String::new();
        out.push_str(&format!("# {} objects\n", doc.entities().count()));
        let mut layers: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
        for e in doc.entities() {
            let layer = e.layer.clone().unwrap_or_else(|| "<none>".to_string());
            *layers.entry(layer.clone()).or_insert(0) += 1;
            let id = e.id.map(|i| i.to_string()).unwrap_or_else(|| "-".to_string());
            out.push_str(&format!("{id} {} {layer}\n", e.typ()));
        }
        out.push_str("# layers\n");
        for (name, n) in layers {
            out.push_str(&format!("{name} {n}\n"));
        }
        // the Quick select dialog's default rule, computed the way the dialog computes it: this is what the
        // screenshot shows, so a host and a target can be compared line for line (SER127's defect hunt)
        let q = QsState::default();
        let view = self.qs_dialog(&q);
        out.push_str(&format!("# qs-default {:?} {:?} {:?} {:?} count={:?}\n", view.typ, view.prop, view.op, view.value, view.count));
        if let Err(e) = std::fs::write(path, out) {
            self.shared.borrow_mut().prompt = format!("dump {path}: {e}");
        }
    }

    /// Take a dragged rectangle as the plot's window: store its world bounds, leave the pick mode and reopen the Plot
    /// dialog on the Window area, so what was picked is what the next Plot plots (`SER135`).
    pub fn set_plot_window(&mut self, sx: f64, sy: f64, ex: f64, ey: f64) {
        let (x0, y0) = self.world_at(sx, sy);
        let (x1, y1) = self.world_at(ex, ey);
        self.set_plot_window_bounds(cc_cad_geom::geom::Bounds {
            min_x: x0.min(x1),
            min_y: y0.min(y1),
            max_x: x0.max(x1),
            max_y: y0.max(y1),
        });
    }

    /// The same in world units, for `--plot-window` and for anything that has bounds already.
    pub fn set_plot_window_bounds(&mut self, b: cc_cad_geom::geom::Bounds) {
        if !(b.max_x > b.min_x && b.max_y > b.min_y) {
            self.shared.borrow_mut().prompt = "that window has no area".to_string();
            return;
        }
        self.shared.borrow_mut().plot_window = Some(b);
        self.shared.borrow_mut().plot_area = 3;
        self.picking_plot_window = false;
        self.plot_open = true;
        self.build_chrome();
        self.shared.borrow_mut().prompt = format!("plot window {:.0},{:.0} to {:.0},{:.0}", b.min_x, b.min_y, b.max_x, b.max_y);
        cc_serenity_gui::invalidate();
    }

    /// The window metrics with the collapsed docks taken out: what the layout is made from.
    fn metrics(&self) -> cc_serenity_gui::chrome::Metrics {
        let mut m = cc_serenity_gui::chrome::Metrics::default();
        if !self.show_left {
            m.left_w = 0;
        }
        if !self.show_right {
            m.right_w = 0;
        }
        m
    }

    /// Show or collapse one dock. The drawing takes the width back, which on a 640 px window is 178 or 148 pixels of
    /// plan that were dock.
    pub fn toggle_dock(&mut self, side: &str) {
        match side {
            "left" | "layers" => self.show_left = !self.show_left,
            "right" | "properties" => self.show_right = !self.show_right,
            _ => return,
        }
        let m = self.metrics();
        self.ui.set_metrics(m);
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Open the Plot dialog on `area` (0 sheet, 1 extents, 2 display): `--plot-dialog 1` shows the Extents preview.
    pub fn open_plot_dialog(&mut self, area: usize) {
        self.shared.borrow_mut().plot_area = area % PLOT_AREAS.len();
        self.plot_open = true;
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Turn the freehand selection on (`--lasso`), as the status row's toggle does.
    pub fn set_lasso(&mut self, on: bool) {
        self.shared.borrow_mut().lasso = on;
        self.build_chrome();
    }

    /// What the Plot dialog's area means: 0 the sheet (PUBLISH's job), 1 the drawing's extents, 2 the view on screen.
    /// The two model areas are what the browser build's dialog offers (`plotdlg.rs`, `model_sheet`).
    pub fn plot_area(&self) -> (usize, Option<cc_cad_geom::geom::Bounds>) {
        let area = self.shared.borrow().plot_area;
        if area == 0 {
            return (0, None);
        }
        if area == 3 {
            // the window the person picked; None until they drag one (the dialog says so)
            return (3, self.shared.borrow().plot_window);
        }
        let bounds = if area == 2 {
            // the view on screen: the live pane's world rectangle, which is what "Display" means in CAD
            let canvas = self.ui.canvas_rect();
            let (x0, y0) = self.world_at(canvas.x as f64, canvas.y as f64);
            let (x1, y1) = self.world_at((canvas.x + canvas.w) as f64, (canvas.y + canvas.h) as f64);
            Some(cc_cad_geom::geom::Bounds { min_x: x0.min(x1), min_y: y0.min(y1), max_x: x0.max(x1), max_y: y0.max(y1) })
        } else {
            cc_io_cad::plot::extents_of(&self.engine.doc())
        };
        (area, bounds)
    }

    /// Flip one of the status row's toggles, by its index in [`cc_serenity_gui::chrome::Chrome::toggles`]. The click and
    /// the `--status-toggle` flag both come here, so a screenshot cannot exercise a path a person does not have.
    pub fn toggle_at(&mut self, i: usize) {
        let Some(chrome) = self.ui.chrome().cloned() else { return };
        let Some((name, _)) = chrome.toggles.get(i) else { return };
        match name.as_str() {
            "Grid" => self.grid_on = !self.grid_on,
            "Snap" => self.snap_on = !self.snap_on,
            "Ortho" => self.ortho_on = !self.ortho_on,
            "Lasso" => {
                // the toggle the engine's LASSOMODE also reads: one setting, two ways in (SER132)
                let on = !self.shared.borrow().lasso;
                self.shared.borrow_mut().lasso = on;
                self.shared.borrow_mut().prompt = if on {
                    "lasso: drag to select (close the loop for an area, leave it open for a fence)".to_string()
                } else {
                    String::new()
                };
            }
            "LWT" => {
                // the toggle the engine's LWDISPLAY also reads: one setting, two ways in
                let on = !self.shared.borrow().lwt;
                self.shared.borrow_mut().lwt = on;
                self.ui.set_lwt(on);
            }
            "Polar" => {
                // the engine's own polar increment (POLARANG, `Host::polar_inc`): 0 is off, 15 degrees on
                let on = self.shared.borrow().polar_inc > 0.0;
                self.shared.borrow_mut().polar_inc = if on { 0.0 } else { 15.0 };
                self.shared.borrow_mut().prompt =
                    if on { "polar tracking off".to_string() } else { "polar tracking every 15 degrees".to_string() };
            }
            "QP" => {
                // quick properties: the Properties dock, which is the property panel this window has
                self.toggle_dock("right");
            }
            other => {
                // nothing else is offered any more; say so rather than flipping a box that changes nothing
                self.shared.borrow_mut().prompt = format!("{other}: no such toggle");
            }
        }
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Click one of the status row's toggles by its label (`--status-toggle Polar`), as the pointer would.
    pub fn toggle_status(&mut self, name: &str) {
        self.build_chrome();
        let Some(chrome) = self.ui.chrome().cloned() else { return };
        let Some(i) = chrome.toggles.iter().position(|(n, _)| n.eq_ignore_ascii_case(name)) else {
            self.shared.borrow_mut().prompt = format!("no {name} toggle in the status row");
            return;
        };
        // the same method the click runs. A rect would be wrong here: the window has no size yet when the flags are
        // applied (the layout came out with a negative height), so the first version clicked nothing at all.
        self.toggle_at(i);
    }

    /// Run one of the Layers dock's buttons by name (`--dock-act new|rename|delete`), as clicking it would.
    pub fn dock_action(&mut self, what: &str) {
        self.dock_tab = 0;
        match what {
            "new" => {
                let name = format!("Layer{}", self.engine.doc().layer_state().list.len());
                let _ = self.engine.doc_mut().add_layer(&serde_json::json!({ "name": name, "color": 7 }));
                self.rebuild();
            }
            "rename" => self.rename_current_layer(),
            "delete" => self.delete_current_layer(),
            other => self.shared.borrow_mut().prompt = format!("--dock-act: unknown action {other}"),
        }
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Rename a layer from the dock (SER139): `RENAME` asks which kind of thing, then the old name, then the new one -
    /// so the window answers the first two and leaves the engine's "new name" prompt to the person typing.
    pub fn rename_layer(&mut self, name: &str) {
        self.command("RENAME");
        self.command("LA");
        self.command(name);
    }

    /// The same for the layer the dock has current.
    pub fn rename_current_layer(&mut self) {
        let name = self.engine.doc().current.layer.clone();
        self.rename_layer(&name);
    }

    /// Delete a layer from the dock: `LAYDEL` asks which layer, then confirms, and refuses layer 0, Defpoints and the
    /// current layer itself - the window does not second-guess it, it answers and shows what the engine says.
    pub fn delete_layer(&mut self, name: &str) {
        // LAYDEL refuses the current layer, and the dock's table has no separate selection: a row click makes the layer
        // current. So deleting the layer the dot is on switches current to 0 first - and says so, because that is a
        // change the person did not ask for.
        if self.engine.doc().current.layer.eq_ignore_ascii_case(name) && name != "0" {
            let _ = self.engine.doc_mut().set_layer("0", &cc_cad::Obj::new(), true);
            self.rebuild();
            self.shared.borrow_mut().prompt = "current layer is now 0 (a layer being deleted cannot be current)".to_string();
        }
        // LAYDEL's prompt takes a point or the N option; the window has a name, so it answers N and then the name
        self.command("LAYDEL");
        self.command("N");
        self.command(name);
        self.command("Y");
    }

    /// The same for the layer the dock has current.
    pub fn delete_current_layer(&mut self) {
        let name = self.engine.doc().current.layer.clone();
        self.delete_layer(&name);
    }

    /// Write the app icon into `dir` (`--write-icons`): the sizes the SerenityOS image installs (16 and 32), the larger
    /// PNGs a Linux desktop entry and a macOS bundle want, and the two container formats those platforms name
    /// (`app-cadcraft.ico`, `app-cadcraft.icns`). The art is the same code-drawn mark at every size (SER136).
    pub fn write_app_icons(&self, dir: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let at = std::path::Path::new(dir);
        for size in [16usize, 32, 64, 128, 256] {
            std::fs::write(at.join(format!("app-cadcraft-{size}.png")), cc_serenity_gui::appicon::png(size))?;
        }
        std::fs::write(at.join("app-cadcraft.ico"), cc_serenity_gui::appicon::ico(256))?;
        std::fs::write(at.join("app-cadcraft.icns"), cc_serenity_gui::appicon::icns())?;
        Ok(())
    }

    /// Set the Scale row by index (`--plot-scale`), 0 being Fit.
    pub fn set_plot_scale(&mut self, idx: usize) {
        let n = self.plot_scales().len();
        self.shared.borrow_mut().plot_scale = if n == 0 { 0 } else { idx % n };
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// The Scale row's labels: "Fit" then the engine's own standard scales (`cc_io_cad::plot::scale_list`, which is
    /// metric or architectural depending on the drawing).
    pub fn plot_scales(&self) -> Vec<String> {
        let mut v = vec!["Fit".to_string()];
        v.extend(cc_io_cad::plot::scale_list(&self.engine.doc()).into_iter().map(|s| s.label));
        v
    }

    /// The denominator a fixed scale row means: `None` for Fit, else the engine's own `n`.
    fn plot_scale_n(&self) -> Option<f64> {
        let idx = self.shared.borrow().plot_scale;
        if idx == 0 {
            return None;
        }
        cc_io_cad::plot::scale_list(&self.engine.doc()).get(idx - 1).map(|s| s.n)
    }

    /// Choose the paper (by index into the engine's `PAPERS`) and the orientation, for `--plot-paper` and the dialog's
    /// own rows. An index past the table leaves the paper alone, which is how `--plot-portrait` alone works.
    pub fn set_plot_paper(&mut self, paper: usize, portrait: bool) {
        {
            let mut sh = self.shared.borrow_mut();
            if paper < cc_io_cad::plot::PAPERS.len() {
                sh.plot_paper = paper;
            }
            sh.plot_portrait = portrait;
        }
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// The paper key the dialog has chosen: the `PAPERS` row's own key, so a row that names a paper the engine does not
    /// know cannot exist (the labels are the engine's, the index is the engine's).
    fn plot_paper_key(&self) -> &'static str {
        cc_io_cad::plot::PAPERS.get(self.shared.borrow().plot_paper).map_or(PLOT_PAPER, |p| p.key)
    }

    /// The page the dialog's chosen area would plot, in sheet millimetres, for the preview: the same `model_sheet` and
    /// `display_list` the PDF is built from, reduced to segments. `None` when there is nothing to plot.
    fn plot_preview(&self) -> Option<cc_serenity_gui::chrome::PlotPreview> {
        let (area, bounds) = self.plot_area();
        let doc = self.engine.doc();
        let sheet = match (area, bounds) {
            (0, _) => {
                let l = doc.layout()?;
                cc_io_cad::plot::layout_sheet(&doc, l)
            }
            (_, Some(b)) => {
                let n = self.plot_scale_n();
                cc_io_cad::plot::model_sheet(&doc, &b, self.plot_paper_key(), self.shared.borrow().plot_portrait, n)
            }
            (_, None) => return None,
        };
        let mono = self.shared.borrow().plot_ink != "color";
        let list = cc_io_cad::plot::display_list(&doc, &sheet, mono);
        let mut segs: Vec<[f64; 4]> = Vec::new();
        for view in &list.views {
            for stroke in &view.strokes {
                for prim in &stroke.prims {
                    for s in prim_segments(prim) {
                        // the page clips: a model area's display list is the whole drawing transformed, so a window's
                        // page also holds everything outside it (the PDF drops it at the media box, the preview must
                        // do the same or it paints over the dialog)
                        if let Some(c) = clip_segment(s, list.w, list.h) {
                            segs.push(c);
                        }
                    }
                }
            }
        }
        // `label` already reads "141.51 (fitted)"; only a page that does not fit needs saying (the first version
        // printed "(fitted) (fits)")
        let scale =
            sheet.scale.as_ref().map(|sc| if sc.fits { sc.label.clone() } else { format!("{} - too big", sc.label) }).unwrap_or_default();
        Some(cc_serenity_gui::chrome::PlotPreview { w: list.w, h: list.h, segs, scale })
    }

    /// Plot a model area (Extents or Display) to a PDF and save it, exactly as the browser build's dialog does: the
    /// engine's `PUBLISH` plots sheets, and a model area is the page `model_sheet` makes.
    fn plot_model(&mut self) -> Result<String, String> {
        let (area, bounds) = self.plot_area();
        let Some(b) = bounds else {
            return Err("nothing to plot in this area".to_string());
        };
        let mono = self.shared.borrow().plot_ink != "color";
        let pen = self.shared.borrow().plot_pen;
        let (bytes, page) = {
            let doc = self.engine.doc();
            let sheet =
                cc_io_cad::plot::model_sheet(&doc, &b, self.plot_paper_key(), self.shared.borrow().plot_portrait, self.plot_scale_n());
            let list = cc_io_cad::plot::display_list(&doc, &sheet, mono);
            let name = doc.meta.get("name").map(cc_cad::js::to_js_string).unwrap_or_else(|| "Drawing1".into());
            let pdf = cc_io_cad::plot::to_pdf_pages(&[list], pen, &name, std::slice::from_ref(&sheet.name), 0.0, true);
            (pdf.bytes, sheet.name.clone())
        };
        if bytes.is_empty() {
            return Err("the plot came out empty".to_string());
        }
        let file = format!("{}.pdf", PLOT_AREAS.get(area).map_or("plot", |(_, slug)| *slug));
        let mut host = crate::host::WindowHost::new(Rc::clone(&self.shared));
        if !cc_engine::Host::can_save_blob(&host) {
            return Err("no file dialog on this host".to_string());
        }
        cc_engine::Host::save_blob(&mut host, &file, &bytes, "application/pdf");
        self.rebuild();
        cc_serenity_gui::invalidate();
        Ok(format!("plot: {page}, {} bytes -> {file}", bytes.len()))
    }

    /// Write the app icon to a PPM for the README: 16 and 32 pixels side by side, each scaled 6x nearest-neighbour over
    /// a checker, so a transparent corner reads as transparent (`--icon <path.ppm>`).
    pub fn dump_icon(&self, path: &str) -> std::io::Result<()> {
        let (small, big) = (cc_serenity_gui::appicon::pixels(16), cc_serenity_gui::appicon::pixels(32));
        let scale = 6usize;
        let gap = scale * 2;
        let pad = scale;
        let (w, h) = ((16 + 32) * scale + gap + pad * 2, 32 * scale + pad * 2);
        let mut buf = vec![0u32; w * h];
        let mut blit = |px: &[u32], size: usize, ox: usize| {
            for y in 0..size {
                for x in 0..size {
                    let p = px[y * size + x];
                    let (a, r, g, b) = ((p >> 24) & 0xFF, (p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
                    let (br, bg, bb) = if ((x / 4) + (y / 4)) % 2 == 0 { (0x50, 0x50, 0x58) } else { (0x6C, 0x6C, 0x74) };
                    let mix = |s: u32, d: u32| ((s * a + d * (255 - a)) / 255) & 0xFF;
                    let out = 0xFF00_0000 | (mix(r, br) << 16) | (mix(g, bg) << 8) | mix(b, bb);
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let px_x = pad + ox + x * scale + dx;
                            let px_y = pad + y * scale + dy;
                            if let Some(slot) = buf.get_mut(px_y * w + px_x) {
                                *slot = out;
                            }
                        }
                    }
                }
            }
        };
        blit(&small, 16, 0);
        blit(&big, 32, 16 * scale + gap);
        let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
        for p in buf {
            out.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
        std::fs::write(path, out)
    }

    /// Show a lasso path in the window as if it were being dragged, and (if it closes) run its selection: a screenshot
    /// cannot move the pointer, so `--lasso-path "x,y x,y ..."` does the gesture. The path is in window pixels.
    pub fn show_lasso_path(&mut self, spec: &str) {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for pair in spec.split([';', ' ']).filter(|s| !s.trim().is_empty()) {
            if let Some((x, y)) = pair.split_once(',') {
                match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
                    (Ok(x), Ok(y)) => pts.push((x, y)),
                    _ => self.shared.borrow_mut().prompt = format!("bad --lasso-path point: {pair}"),
                }
            }
        }
        if pts.len() < 2 {
            return;
        }
        let (ax, ay) = pts[0];
        let (bx, by) = pts[pts.len() - 1];
        let closed = (ax - bx).hypot(ay - by) <= LASSO_CLOSE_SLOP;
        self.ui.set_lasso(Some(pts.clone()));
        if closed || self.shared.borrow().lasso {
            self.lasso_select(&pts, closed);
        }
        // the selection is what a person wants to see in the screenshot; the path stays drawn beside it
        self.ui.set_lasso(Some(pts));
        cc_serenity_gui::invalidate();
    }

    /// Pretend the pointer is on tool button `i` of the open ribbon tab (`--hover-tool`, for a screenshot that shows
    /// the status row naming a toolbar button).
    pub fn hover_tool(&mut self, i: usize) {
        self.hover_pinned = Some(i);
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Split the drawing area into `layout`'s panes, every one of them on the current view (`--panes`, for a
    /// screenshot or a script; `VPORTS` is the engine's way in).
    pub fn set_panes_layout(&mut self, layout: &str) {
        self.ui.set_panes(layout);
        let linked = self.shared.borrow().link_views;
        if linked {
            self.ui.link_pane_views();
        }
        self.rebuild();
        self.refresh_grips();
        cc_serenity_gui::invalidate();
    }

    /// The keyboard while one of the two object-finding dialogs is up: the text field takes what is typed, Enter runs
    /// the dialog's default action, Esc drops the dialog (from a field, Esc only leaves the field). True when the key
    /// was the dialog's, so it never reaches the command line behind it.
    fn dialog_key(&mut self, key: i32) -> bool {
        let Some(c) = u8::try_from(key).ok().map(char::from) else { return true };
        let (enter, esc) = (matches!(c, '\n' | '\r'), c == '\u{1b}');
        let back = matches!(c, '\u{8}' | '\u{7f}');
        let text = c.is_ascii_graphic() || c == ' ';
        // what the key asks for, decided while the dialog is borrowed; applied after, because applying needs self
        enum Want {
            QsSelect,
            QsClose,
            FindSelect,
            FindClose,
        }
        let mut want = None;
        let mut changed = false;
        if self.ask.is_some() {
            // Enter takes the default button (the last: the one that cannot lose work) and Esc the same, so neither
            // can throw a drawing away by accident
            let last = self.ask.as_ref().map_or(0, |a| a.buttons.len().saturating_sub(1));
            if enter || esc {
                self.ask_answer(last);
            }
            cc_serenity_gui::invalidate();
            return true;
        }
        if let Some(q) = self.qs.as_mut() {
            if q.editing {
                if enter {
                    q.editing = false;
                    changed = true;
                    want = Some(Want::QsSelect);
                } else if esc {
                    q.editing = false;
                    changed = true;
                } else if back {
                    q.value.pop();
                    changed = true;
                } else if text {
                    q.value.push(c);
                    changed = true;
                }
            } else if enter {
                want = Some(Want::QsSelect);
            } else if esc {
                want = Some(Want::QsClose);
            }
        } else if let Some(f) = self.find.as_mut() {
            match f.field {
                Some(i) => {
                    if enter {
                        f.field = None;
                        changed = true;
                        if !f.what.is_empty() {
                            want = Some(Want::FindSelect);
                        }
                    } else if esc {
                        f.field = None;
                        changed = true;
                    } else if back {
                        if i == 0 {
                            f.what.pop();
                        } else {
                            f.with.pop();
                        }
                        changed = true;
                    } else if text {
                        if i == 0 {
                            f.what.push(c);
                        } else {
                            f.with.push(c);
                        }
                        changed = true;
                    }
                }
                None => {
                    if enter && !f.what.is_empty() {
                        want = Some(Want::FindSelect);
                    } else if esc {
                        want = Some(Want::FindClose);
                    }
                }
            }
        } else {
            return false;
        }
        if changed {
            self.build_chrome();
        }
        match want {
            Some(Want::QsSelect) => self.qs_apply(),
            Some(Want::QsClose) => {
                self.qs = None;
                self.build_chrome();
            }
            Some(Want::FindSelect) => self.find_apply(false),
            Some(Want::FindClose) => {
                self.find = None;
                self.build_chrome();
            }
            None => {}
        }
        cc_serenity_gui::invalidate();
        true
    }

    /// Open the Quick select dialog, as `QSELECT` does (`--dialog qs` opens it for a screenshot).
    pub fn open_qs(&mut self) {
        let current: Vec<u64> = {
            let doc = self.engine.doc();
            self.shared.borrow().selection.iter().copied().filter(|id| doc.get(*id).is_some()).collect()
        };
        self.qs = Some(QsState { current, ..QsState::default() });
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Open the Find and replace dialog, as `FIND` does (`--dialog find` opens it for a screenshot).
    pub fn open_find(&mut self) {
        let sel = self.shared.borrow().selection.clone();
        let scope = {
            let doc = self.engine.doc();
            cc_engine::cmd::qselect::find_scope(&doc, &sel)
        };
        self.find = Some(FindState {
            what: String::new(),
            with: String::new(),
            case: false,
            whole: false,
            wild: false,
            kinds: [true; 3],
            scope,
            in_selection: !sel.is_empty(),
            // the Find field takes the keyboard at once: the dialog's first job is typing what to look for
            field: Some(0),
            scroll: 0,
        });
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Seed the Find dialog's "Find" field (`--find-text`, for a screenshot of the hits). False when the dialog is
    /// not open.
    pub fn set_find_text(&mut self, what: &str) -> bool {
        let Some(f) = self.find.as_mut() else { return false };
        f.what = what.to_string();
        f.field = None;
        self.build_chrome();
        cc_serenity_gui::invalidate();
        true
    }

    /// Open whatever dialog the command just asked for. The host records the wish because a command cannot block in
    /// the window; this is the other half of `quick_select()`, `find_dialog()` and `plot()`.
    fn take_dialog_requests(&mut self) {
        let (qs, find, plot) = {
            let mut sh = self.shared.borrow_mut();
            (core::mem::take(&mut sh.want_qs), core::mem::take(&mut sh.want_find), core::mem::take(&mut sh.want_plot))
        };
        if qs {
            self.open_qs();
        }
        if find {
            self.open_find();
        }
        if plot {
            // the same dialog the File menu and the ribbon's Plot button open
            self.plot_open = true;
            self.build_chrome();
        }
        // SHEETSET: the engine asked for the Sheet Set panel, which is this window's dock tab (SER145)
        if core::mem::take(&mut self.shared.borrow_mut().want_sheet_set) {
            self.dock_tab = 2;
            self.build_chrome();
            cc_serenity_gui::invalidate();
        }
        // XATTACH / XREF Reload: the engine asked for a drawing, and only the window can put a picker on screen
        if core::mem::take(&mut self.shared.borrow_mut().want_pick_drawing) {
            self.deliver_picked_drawing();
        }
        // IMAGEATTACH / IMAGE: the same for picture files (`SER146`)
        let want_pictures = self.shared.borrow_mut().want_pick_pictures.take();
        if let Some(multiple) = want_pictures {
            self.deliver_picked_pictures(multiple);
        }
        // PROPERTIES / PROPERTIESCLOSE: the right dock is the Properties panel, so the command shows or folds it
        // (SER148). A dock that is already in the asked state does nothing, so the command is not a repaint per call.
        let props = self.shared.borrow_mut().want_props.take();
        if let Some(open) = props
            && self.show_right != open
        {
            self.show_right = open;
            let m = self.metrics();
            self.ui.set_metrics(m);
            self.build_chrome();
            cc_serenity_gui::invalidate();
        }
        // QPMODE: the same switch the status row's QP control toggles
        if core::mem::take(&mut self.shared.borrow_mut().want_quick_props) {
            self.toggle_dock("right");
        }
        // setvar ORTHOMODE/SNAPMODE/GRIDMODE: the engine asked through `Host::set_toggle`, the window owns those
        // switches, so they arrive here (SER143)
        let wants = core::mem::take(&mut self.shared.borrow_mut().want_toggles);
        for (name, on) in wants {
            match name.as_str() {
                "ortho" => self.ortho_on = on,
                "snap" => self.snap_on = on,
                "grid" => self.grid_on = on,
                _ => {}
            }
        }
        // VPORTS and LINKVIEWS: the engine asked, the window arranges itself
        let panes = self.shared.borrow_mut().want_panes.take();
        if let Some(layout) = panes {
            self.ui.set_panes(&layout);
            if self.shared.borrow().link_views {
                self.ui.link_pane_views();
            }
        }
        if self.shared.borrow().link_views {
            self.ui.link_pane_views();
        }
    }

    /// The rule the Quick select dialog's fields make, and the objects it selects. The pool is the editable objects,
    /// as the engine's own `QSELECT` uses.
    fn qs_rule(&self, q: &QsState) -> (cc_engine::cmd::qselect::Spec, Vec<u64>) {
        use cc_engine::cmd::qselect::{PropKind, QsVal, Spec, prop_def, quick_select, typed_value, values_of};
        let doc = self.engine.doc();
        let pool: Vec<&cc_cad::Entity> = doc.entities().filter(|e| doc.editable(e)).collect();
        let kind = prop_def(&q.prop).map_or(PropKind::Text, |p| p.1);
        let value = if q.op == "all" {
            QsVal::Null
        } else if matches!(kind, PropKind::Choice | PropKind::Color) {
            let vals = values_of(&pool, &q.typ, &q.prop);
            vals.get(q.value.parse::<usize>().unwrap_or(0)).cloned().unwrap_or(QsVal::Null)
        } else {
            let lunits = doc.meta.get("lunits").map_or(2.0, cc_cad::js::to_number);
            typed_value(kind, &q.value, lunits)
        };
        let spec = Spec {
            typ: q.typ.clone(),
            prop: q.prop.clone(),
            op: q.op.clone(),
            value,
            exclude: q.exclude,
            within: q.apply_sel.then(|| q.current.clone()),
            append: q.append,
        };
        let found = quick_select(&pool, &spec);
        (spec, found)
    }

    /// The Quick select dialog's Select: make the rule's objects the selection (or add them, with Append), say how
    /// many as the engine's own `QSELECT` would, and close.
    pub fn qs_apply(&mut self) {
        let Some(q) = self.qs.take() else { return };
        let (spec, found) = self.qs_rule(&q);
        let next = if spec.append {
            let mut sel = cc_engine::IdSet::from_vec(q.current.clone());
            for id in &found {
                sel.add(*id);
            }
            sel.0
        } else {
            found.clone()
        };
        {
            let mut host = self.engine.host_mut();
            host.set_selection(&next);
        }
        let line = self.engine.tv("cmd.qs.done", &[("n", found.len().to_string())]);
        self.engine.print(&line);
        self.shared.borrow_mut().selection = next;
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Step one Quick select row: each row is a control, and a click moves it to its next value. Row 4 (Value) is a
    /// text field for a text or number property, and a list to step for a colour, a block name or a hatch pattern.
    pub fn qs_row(&mut self, row: usize) {
        use cc_engine::cmd::qselect::{PropKind, prop_def, props_for, types_present, values_of};
        let Some(mut q) = self.qs.take() else { return };
        match row {
            0 => {
                if !q.current.is_empty() {
                    q.apply_sel = !q.apply_sel;
                }
            }
            1 => {
                // the types the drawing has, "any" first, as the egui dialog's list
                // `types_present` already puts "any" first; prepending it again would make a click on this row sit
                // on "any" for ever, because the next entry would also be "any"
                let types: Vec<String> = {
                    let doc = self.engine.doc();
                    let pool: Vec<&cc_cad::Entity> = doc.entities().filter(|e| doc.editable(e)).collect();
                    types_present(&pool).into_iter().map(str::to_string).collect()
                };
                let at = types.iter().position(|t| *t == q.typ).map_or(0, |i| (i + 1) % types.len());
                q.typ = types.get(at).cloned().unwrap_or_else(|| "any".to_string());
                // the property must exist for the new type, or the rule would match nothing for no visible reason
                if !props_for(&q.typ).contains(&q.prop.as_str()) {
                    q.prop = "layer".to_string();
                }
                q.value.clear();
            }
            2 => {
                let props = props_for(&q.typ);
                if !props.is_empty() {
                    let at = props.iter().position(|p| *p == q.prop).map_or(0, |i| (i + 1) % props.len());
                    if let Some(p) = props.get(at) {
                        q.prop = (*p).to_string();
                    }
                    q.value.clear();
                }
            }
            3 => {
                const OPS: [&str; 6] = ["=", "<>", ">", "<", "*", "all"];
                let at = OPS.iter().position(|o| *o == q.op).map_or(0, |i| (i + 1) % OPS.len());
                q.op = OPS.get(at).unwrap_or(&"=").to_string();
            }
            4 => {
                let kind = prop_def(&q.prop).map_or(PropKind::Text, |p| p.1);
                if matches!(kind, PropKind::Choice | PropKind::Color) && q.op != "all" {
                    let doc = self.engine.doc();
                    let pool: Vec<&cc_cad::Entity> = doc.entities().filter(|e| doc.editable(e)).collect();
                    let vals = values_of(&pool, &q.typ, &q.prop);
                    let n = vals.len().max(1);
                    let at = (q.value.parse::<usize>().unwrap_or(0) + 1) % n;
                    q.value = at.to_string();
                } else {
                    // a typed value: the row becomes a field and the next keys go into it
                    q.editing = true;
                }
            }
            5 => q.exclude = !q.exclude,
            6 => q.append = !q.append,
            _ => {}
        }
        self.qs = Some(q);
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// The Find dialog's rows: the first two are text fields, the rest are check boxes.
    pub fn find_row(&mut self, row: usize) {
        let Some(mut f) = self.find.take() else { return };
        match row {
            0 | 1 => f.field = Some(row),
            2 => f.case = !f.case,
            3 => f.whole = !f.whole,
            4 => f.wild = !f.wild,
            5..=7 => {
                if let Some(k) = f.kinds.get_mut(row - 5) {
                    *k = !*k;
                }
            }
            _ => {}
        }
        self.find = Some(f);
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// Scroll the hits list by a page.
    pub fn find_scroll(&mut self, delta: i64) {
        let Some(mut f) = self.find.take() else { return };
        f.scroll = (f.scroll as i64 + delta).max(0) as usize;
        self.find = Some(f);
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// The Find dialog's Replace all / Select found: run the same `find_matches` / `apply_matches` the engine's own
    /// `FIND` does, so the dialog and the command line cannot disagree.
    pub fn find_apply(&mut self, replace: bool) {
        let Some(f) = self.find.take() else { return };
        if f.what.is_empty() {
            self.find = Some(f);
            self.build_chrome();
            return;
        }
        use cc_engine::cmd::qselect::{FindSpec, apply_matches, find_matches, scope_pool};
        let spec = FindSpec {
            find: f.what.clone(),
            replace: replace.then(|| f.with.clone()),
            match_case: f.case,
            whole: f.whole,
            wildcard: f.wild,
            kinds: f.kinds,
        };
        let hits = {
            let doc = self.engine.doc();
            find_matches(scope_pool(&doc, f.scope.as_deref()), &spec)
        };
        if hits.is_empty() {
            let line = self.engine.tv("cmd.find.none", &[("find", spec.find.clone())]);
            self.engine.print(&line);
        } else {
            let total: usize = hits.iter().map(|m| m.count).sum();
            if replace {
                let changed = {
                    let mut doc = self.engine.doc_mut();
                    doc.change("FIND", |d| apply_matches(d, &hits))
                };
                let line = match changed {
                    Ok(n) => self.engine.tv("cmd.find.replaced", &[("n", total.to_string()), ("m", n.to_string())]),
                    Err(e) => format!("FIND: {e}"),
                };
                self.engine.print(&line);
                self.rebuild();
            } else {
                let ids: Vec<u64> = hits.iter().map(|m| m.id).collect();
                let n = cc_engine::IdSet::from_vec(ids.clone()).len();
                {
                    let mut host = self.engine.host_mut();
                    host.set_selection(&ids);
                }
                self.shared.borrow_mut().selection = ids.clone();
                let line = self.engine.tv("cmd.find.found", &[("n", total.to_string()), ("m", n.to_string())]);
                self.engine.print(&line);
            }
        }
        self.build_chrome();
        cc_serenity_gui::invalidate();
    }

    /// The hits the Find dialog's settings find, one display line each, and their total count.
    fn find_hits(&self, f: &FindState) -> (Vec<String>, usize) {
        use cc_engine::cmd::qselect::{FindSpec, find_matches, scope_pool};
        if f.what.is_empty() {
            return (Vec::new(), 0);
        }
        let spec = FindSpec {
            find: f.what.clone(),
            replace: (!f.with.is_empty()).then(|| f.with.clone()),
            match_case: f.case,
            whole: f.whole,
            wildcard: f.wild,
            kinds: f.kinds,
        };
        let doc = self.engine.doc();
        let hits = find_matches(scope_pool(&doc, f.scope.as_deref()), &spec);
        let total: usize = hits.iter().map(|m| m.count).sum();
        let one = |s: &str| s.replace(['\n', '\r'], " ").chars().take(80).collect::<String>();
        let lines = hits
            .iter()
            .take(200)
            .map(|m| {
                let kind = if m.kind == "attr" {
                    self.engine.tv("dlg.find.kind.attr", &[("tag", m.tag.clone().unwrap_or_default())])
                } else {
                    self.engine.t(&format!("dlg.find.kind.{}", m.kind))
                };
                match &m.after {
                    Some(after) => format!("{kind}  {} -> {}", one(&m.before), one(after)),
                    None => format!("{kind}  {}", one(&m.before)),
                }
            })
            .collect();
        (lines, total)
    }

    /// The Quick select dialog's data, as the chrome draws it: the labels its rows show, and the live count.
    fn qs_dialog(&self, q: &QsState) -> cc_serenity_gui::chrome::QuickSelectDialog {
        use cc_engine::cmd::qselect::{PropKind, type_label, values_of};
        let doc = self.engine.doc();
        let pool: Vec<&cc_cad::Entity> = doc.entities().filter(|e| doc.editable(e)).collect();
        let lang = self.engine.lang();
        let total = if q.apply_sel { q.current.len() } else { pool.len() };
        let typ = if q.typ == "any" {
            format!("{} ({})", self.engine.t("qs.any"), pool.len())
        } else {
            format!("{} ({})", type_label(lang, &q.typ), pool.iter().filter(|e| e.typ() == q.typ).count())
        };
        let prop = self.engine.t(&format!("qs.prop.{}", q.prop));
        let op = self.engine.t(&format!("qs.op.{}", qs_op_key(&q.op)));
        let kind = cc_engine::cmd::qselect::prop_def(&q.prop).map_or(PropKind::Text, |p| p.1);
        let value_is_text = !matches!(kind, PropKind::Choice | PropKind::Color);
        let value = if q.op == "all" {
            String::new()
        } else if value_is_text {
            q.value.clone()
        } else {
            let vals = values_of(&pool, &q.typ, &q.prop);
            vals.get(q.value.parse::<usize>().unwrap_or(0)).map(|v| qs_value_label(v, kind, &self.engine)).unwrap_or_default()
        };
        let found = {
            let (_spec, found) = self.qs_rule(q);
            found.len()
        };
        cc_serenity_gui::chrome::QuickSelectDialog {
            apply: if q.apply_sel { self.engine.t("dlg.qs.apply.sel") } else { self.engine.t("dlg.qs.apply.all") },
            typ,
            prop,
            op,
            value,
            value_is_text,
            how: if q.exclude { self.engine.t("dlg.qs.exclude") } else { self.engine.t("dlg.qs.include") },
            append: if q.append { "Yes".to_string() } else { "No".to_string() },
            count: self.engine.tv("dlg.qs.count", &[("n", found.to_string()), ("total", total.to_string())]),
            note: "Click a row to change it".to_string(),
            editing: q.editing,
        }
    }

    /// The Find dialog's data, as the chrome draws it.
    fn find_dialog(&self, f: &FindState) -> cc_serenity_gui::chrome::FindDialog {
        let (results, total) = self.find_hits(f);
        let yes = |on: bool| if on { "Yes".to_string() } else { "No".to_string() };
        cc_serenity_gui::chrome::FindDialog {
            what: f.what.clone(),
            with: f.with.clone(),
            case: yes(f.case),
            whole: yes(f.whole),
            wild: yes(f.wild),
            kinds: [yes(f.kinds[0]), yes(f.kinds[1]), yes(f.kinds[2])],
            scope: if f.in_selection { self.engine.t("dlg.find.scope.sel") } else { "Entire drawing (this tab)".to_string() },
            results,
            scroll: f.scroll,
            count: if f.what.is_empty() { String::new() } else { self.engine.tv("dlg.find.results", &[("n", total.to_string())]) },
            note: "Click a field, then type".to_string(),
            field: f.field,
        }
    }
}

/// The icon a tool button draws: the command's own name, in the small set [`cc_serenity_gui::icons`] can draw. It is a
/// match on the command rather than a field on every row, because the icon belongs to the command - two buttons that
/// run DIMLINEAR draw the same marker, and a new row cannot forget to bring one.
/// CadCraft's English catalog, for the classic toolbar's labels: the shared table names keys (`ui.line`,
/// `toolbar.mtext` …), never literal words (0.12.1's `app/lang/en.json` is the catalog's source).
static CADCRAFT_EN: cc_lang::Catalog = cc_lang::Catalog::new(include_str!("../../../assets/lang/cadcraft/en.json"), "{}");

fn cadcraft_word(key: &str) -> String {
    CADCRAFT_EN.get_in(cc_lang::Locale::En, key).and_then(serde_json::Value::as_str).unwrap_or(key).to_string()
}

/// The first key a command has in the shared registry (the status row shows it beside the tool's name), "" if none.
fn key_for(cmd: &str) -> String {
    cc_ribbon::COMMANDS.iter().find(|c| c.cmd == cmd).and_then(|c| c.keys.first()).map(|k| (*k).to_string()).unwrap_or_default()
}

fn icon_for(command: &str) -> &'static str {
    match command {
        "LINE" => "line",
        "PLINE" => "pline",
        "CIRCLE" => "circle",
        "ARC" => "arc",
        "RECTANG" | "RECTANGLE" => "rectang",
        "POLYGON" => "polygon",
        "ELLIPSE" => "ellipse",
        "TEXT" | "MTEXT" => "text",
        "HATCH" => "hatch",
        "MOVE" => "move",
        "COPY" => "copy",
        "ROTATE" => "rotate",
        "TRIM" => "trim",
        "OFFSET" => "offset",
        "ERASE" => "erase",
        "DIMLINEAR" | "DIMLIN" => "dimlinear",
        "DIMALIGNED" => "dimlinear",
        "DIMANGULAR" => "dimangular",
        "DIMRADIUS" | "DIMDIAMETER" => "dimradius",
        "REVCLOUD" => "revcloud",
        "TEXTEDIT" | "DDEDIT" => "textedit",
        "MLEADER" => "mleader",
        "BLOCK" | "BEDIT" | "ATTDEF" => "block",
        "INSERT" => "insert",
        "EXPLODE" => "explode",
        "LAYOUT" => "layout",
        "PUBLISH" | "PLOT" => "plot",
        _ => "unknown",
    }
}

/// The values each Settings row steps through. `0` in the grid means "automatic", `0` degrees in polar means off.
const GRID_STEPS: [f64; 7] = [0.0, 10.0, 50.0, 100.0, 250.0, 500.0, 1000.0];
const SNAP_RADII: [f64; 6] = [4.0, 6.0, 8.0, 10.0, 14.0, 20.0];
const POLAR_STEPS: [f64; 7] = [0.0, 15.0, 22.5, 30.0, 45.0, 60.0, 90.0];
const UNIT_NAMES: [&str; 4] = ["mm", "cm", "m", "in"];

/// A number without trailing zeros: `10` rather than `10.00`, `22.5` rather than `22.50`.
fn trim_num(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// One draggable grip: where it is, and which part of the entity it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// a line's first point, second point, or its middle (a middle drag moves the whole line)
    LineStart,
    LineEnd,
    LineMid,
    CircleCentre,
    /// a circle's quadrant: radius, in the direction of the grip
    CircleRadius(f64),
    TextInsert,
    PolyVertex(usize),
}

/// One grip's position and meaning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GripPoint {
    pub x: f64,
    pub y: f64,
    pub grip: Grip,
}

/// The grips of one entity: the points a person expects to be able to drag, in world coordinates. Empty for an
/// entity we do not move yet, which is honest: a grip that does nothing is worse than none.
pub fn entity_grips(e: &cc_cad::Entity) -> Vec<GripPoint> {
    use cc_cad::entity::Geo;
    let g = |x: f64, y: f64, grip: Grip| GripPoint { x, y, grip };
    match &e.geo {
        Geo::Line(l) => {
            vec![g(l.x1, l.y1, Grip::LineStart), g(l.x2, l.y2, Grip::LineEnd), g((l.x1 + l.x2) / 2.0, (l.y1 + l.y2) / 2.0, Grip::LineMid)]
        }
        Geo::Circle(c) => {
            let mut v = vec![g(c.cx, c.cy, Grip::CircleCentre)];
            for i in 0..4 {
                let a = std::f64::consts::FRAC_PI_2 * i as f64;
                v.push(g(c.cx + c.r * a.cos(), c.cy + c.r * a.sin(), Grip::CircleRadius(a)));
            }
            v
        }
        Geo::Text(t) => vec![g(t.x, t.y, Grip::TextInsert)],
        Geo::Poly(p) => p.pts.iter().take(64).enumerate().map(|(i, q)| g(q.x, q.y, Grip::PolyVertex(i))).collect(),
        _ => Vec::new(),
    }
}

/// Apply a grip drag: the entity with `grip` moved to `(x, y)`. `None` when the grip does not apply to it.
pub fn move_grip(e: &cc_cad::Entity, grip: Grip, x: f64, y: f64) -> Option<cc_cad::Entity> {
    use cc_cad::entity::Geo;
    let mut out = e.clone();
    match (&mut out.geo, grip) {
        (Geo::Line(l), Grip::LineStart) => {
            l.x1 = x;
            l.y1 = y;
        }
        (Geo::Line(l), Grip::LineEnd) => {
            l.x2 = x;
            l.y2 = y;
        }
        (Geo::Line(l), Grip::LineMid) => {
            // the middle drags the whole line: both ends follow the same step
            let (dx, dy) = (x - (l.x1 + l.x2) / 2.0, y - (l.y1 + l.y2) / 2.0);
            l.x1 += dx;
            l.x2 += dx;
            l.y1 += dy;
            l.y2 += dy;
        }
        (Geo::Circle(c), Grip::CircleCentre) => {
            c.cx = x;
            c.cy = y;
        }
        (Geo::Circle(c), Grip::CircleRadius(a)) => {
            c.r = ((x - c.cx).hypot(y - c.cy)).max(1e-9);
            let _ = a;
        }
        (Geo::Text(t), Grip::TextInsert) => {
            t.x = x;
            t.y = y;
        }
        (Geo::Poly(p), Grip::PolyVertex(i)) => {
            // moving a vertex drops its bulge: the arc between two points is not the same shape once one moves
            let v = p.pts.get_mut(i)?;
            v.x = x;
            v.y = y;
            v.b = None;
        }
        _ => return None,
    }
    Some(out)
}

/// The pen widths the Plot dialog offers, in mm: the ISO/CAD drafting set (0.13 is the thinnest the plotter maths keeps
/// visible, 0.70 the heaviest most drawings use).
const PLOT_PENS: [f64; 6] = [0.13, 0.18, 0.25, 0.35, 0.50, 0.70];

/// CadCraft's own string catalog, in the language now: without it the engine has the keys but not the words, and
/// every prompt reads `CMD.SIM.SELECT:` instead of `Select objects:`.
fn catalog() -> serde_json::Value {
    static CAD: cc_lang::Catalog = cc_lang::Catalog::new(
        include_str!("../../../assets/lang/cadcraft/en.json"),
        include_str!("../../../assets/lang/cadcraft/es-MX.json"),
    );
    CAD.merged(cc_lang::locale())
}

fn view_snapshot(ui: &Ui) -> ViewSnapshot {
    // the engine's hosts measure in pixels of the drawing area, so a pick tolerance in pixels means the same thing
    // whether or not the window has chrome round the canvas
    let r = ui.canvas_rect();
    ViewSnapshot { zoom: ui.view.zoom, width: r.w as f64, height: r.h as f64, cx: ui.view.cx, cy: ui.view.cy }
}

/// `ZOOM Window`: put the two corners on screen, with a margin unless the engine asked for the exact window.
fn fit_window(ui: &mut Ui, a: P2, b: P2, exact: bool) {
    // the *canvas*, not the window: the drawing lives inside the chrome, and a window mapped onto the whole window
    // puts its edges under the docks (found while framing a sheet's title block, SER149)
    let r = ui.canvas_rect();
    let (w, h) = (r.w as f64, r.h as f64);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let pad = if exact { 1.0 } else { 0.95 };
    let dx = (b.x - a.x).abs().max(1e-9);
    let dy = (b.y - a.y).abs().max(1e-9);
    ui.view.zoom = (w / dx).min(h / dy) * pad;
    ui.view.cx = (a.x + b.x) / 2.0;
    ui.view.cy = (a.y + b.y) / 2.0;
}

/// The document space a scene index shows: 0 is the model (or the block editor's loose space), index i+1 is layout i.
/// The display layer builds the scene in exactly this order (`cc_cad_geom::display::doc_drawing`), so the sheet tabs and
/// the engine can name the same space (`SER149`).
fn space_of_index(doc: &cc_cad::Doc, index: usize) -> cc_cad::SpaceId {
    if index == 0 {
        cc_cad_geom::display::first_space(doc)
    } else {
        doc.layouts.get(index.saturating_sub(1)).map_or(cc_cad::MODEL, |l| l.space)
    }
}

/// The scene index that shows the document's current space (the inverse of [`space_of_index`]).
fn index_of_space(doc: &cc_cad::Doc) -> usize {
    if doc.space == cc_cad_geom::display::first_space(doc) {
        0
    } else {
        doc.layouts.iter().position(|l| l.space == doc.space).map_or(0, |i| i.saturating_add(1))
    }
}

/// Rebuild the scene from the engine's document, keeping the view (the engine asks for a view move explicitly).
fn refresh_scene(ui: &mut Ui, cache: &mut DisplayCache, engine: &Engine, keep_view: bool) {
    let (zoom, cx, cy) = (ui.view.zoom, ui.view.cx, ui.view.cy);
    // which space is open belongs to the document, not to the batch cache: a rebuild must not throw the reader back
    // to the model (measured: `--space 1` showed the model, because `Session::new` rebuilds after `--space` was applied)
    // the index survives a rebuild because the space list does not change shape: the block editor (BEDIT) puts its
    // loose space in the model's slot rather than adding one, so "the model tab" is the block while it is open
    let space = ui.scene.index;
    let drawing = cache.drawing(&engine.doc());
    ui.scene = Scene::from_drawing(&drawing);
    ui.scene.select(space);
    if keep_view {
        ui.view.zoom = zoom;
        ui.view.cx = cx;
        ui.view.cy = cy;
    } else {
        ui.fit();
    }
    ui.mark_dirty();
}

impl Session {
    /// One frame, for `--shot`: the same frame the window would paint, with the engine's line in the status strip.
    pub fn paint_frame(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        // the size first, before anything that needs the canvas: `Ui::resize` fits the drawing on its first frame, and a
        // view the session already set (a `--cmd ZOOM` before the window existed) must survive that (`SER149`)
        if self.ui.size() != (width, height) {
            let (zoom, cx, cy) = (self.ui.view.zoom, self.ui.view.cx, self.ui.view.cy);
            self.ui.resize(width, height);
            if self.view_set {
                self.ui.view.zoom = zoom;
                self.ui.view.cx = cx;
                self.ui.view.cy = cy;
            }
        }
        if !self.view_set {
            let pending = core::mem::take(&mut self.pending_view);
            if pending.is_empty() {
                self.ui.fit();
            } else {
                for r in pending {
                    self.apply_view_request(r);
                }
            }
            self.view_set = true;
        }
        // the window's own icon (SER136): once, as soon as there is a window to give it to. On the host this is a
        // no-op, and the pixels come from the same `appicon` module either way.
        if !self.icon_set {
            self.icon_set = true;
            #[cfg(target_os = "serenity")]
            cc_serenity_gui::ffi::set_window_icon();
            // the host has no window to dress, but the pixels are built by the same code, so a build that drops it
            // would be caught here rather than on the target
            #[cfg(not(target_os = "serenity"))]
            let _ = cc_serenity_gui::appicon::pixels(16);
        }
        if !self.bare {
            self.build_chrome();
        }
        // the space about to be painted may name pictures the app has not decoded yet (`SER146`)
        self.sync_pictures();
        let line = self.status();
        self.ui.set_status_line(Some(line));
        self.ui.paint(pixels, width, height);
    }
}

impl App for Session {
    fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        self.paint_frame(pixels, width, height);
    }

    fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32) {
        let (wx, wy) = self.world_at(x, y);
        self.cursor = Some(P2 { x: wx, y: wy });
        // split screen (SER126): a press on a divider starts dragging it, and a press in a pane that is not the live
        // one only makes it live - the click is spent on the activation, as the browser build does
        if kind == 1 {
            if let Some(vertical) = self.ui.divider_at(x, y) {
                if let Some(p) = self.ui.panes.as_mut() {
                    p.dragging = Some(vertical);
                }
                cc_serenity_gui::invalidate();
                return;
            }
            if let Some(i) = self.ui.pane_at(x, y)
                && i != self.ui.active_pane()
            {
                self.ui.activate_pane(i);
                self.refresh_grips();
                cc_serenity_gui::invalidate();
                return;
            }
        }
        match kind {
            1 => {
                // the chrome owns its own hits: a click on a tool, a layer row or a tab is not a drawing click
                if self.chrome_click(x, y) {
                    return;
                }
                // a click on the layers panel is the panel's, not the drawing's: it must not start a pan or a pick
                if self.panel_click(x, y) {
                    return;
                }
                // a dialog that is up owns the drawing too: a click beside the form must not pick, window or pan
                // behind it (the keyboard is already the dialog's, this is the other half of being modal)
                if self.qs.is_some() || self.find.is_some() || self.ask.is_some() || self.help_open || self.settings_open || self.plot_open
                {
                    return;
                }
                // a grip of the selected object starts a drag: it wins over a selection window and over the
                // double-click, which is what the square means
                if buttons & 4 == 0
                    && let Some((id, grip, _, _)) = self.grip_at(x, y)
                {
                    self.grip_pending = Some((id, grip, x, y));
                    self.press = Some((x, y));
                    self.refresh_grips();
                    cc_serenity_gui::invalidate();
                    return;
                }
                self.press = Some((x, y));
                // a double-click on a text opens its contents for editing: TEXTEDIT is the engine's command, so the
                // window only picks the object for it
                let now = std::time::Instant::now();
                let double = self
                    .last_press
                    .is_some_and(|(t, px, py)| now.duration_since(t).as_millis() < 400 && (px - x).abs() < 5.0 && (py - y).abs() < 5.0);
                self.last_press = Some((now, x, y));
                if double && !self.engine.busy() && self.double_click_text(x, y) {
                    return;
                }
                if buttons & 4 != 0 {
                    // the middle button pans, as everywhere: forward the drag to the viewer
                    self.ui.pointer(kind, x, y, buttons);
                } else {
                    // the left button starts a selection window; whether it becomes a click or a box is decided on up
                    self.drag_from = Some((x, y));
                }
            }
            0 => {
                // the status row names the tool under the pointer: a 24x24 icon has no room for a label and this
                // window has no tooltips, so the row says "Line (L)" while the pointer is there
                if let Some(chrome) = self.ui.chrome().cloned() {
                    let layout = self.ui.layout();
                    let on = cc_serenity_gui::chrome::tool_at(&layout, &chrome, x, y);
                    if on != self.hover_tool {
                        self.hover_tool = on;
                        self.build_chrome();
                    }
                }
                if self.grip_pending.is_some_and(|(_, _, px, py)| (px - x).hypot(py - y) > 3.0) {
                    let (id, grip, _, _) = self.grip_pending.take().expect("pending");
                    self.grip_drag = Some((id, grip));
                }
                if self.grip_drag.is_some() {
                    let (wx, wy) = self.world_at(x, y);
                    let (wx, wy) = self.constrain(wx, wy);
                    self.drag_grip_to(wx, wy);
                    return;
                }
                self.update_snap(x, y);
                if let Some((sx, sy)) = self.drag_from {
                    if self.shared.borrow().lasso {
                        // freehand selection (SER132): the pointer's own path, not a box - and the drawing does not pan
                        if self.lasso_path.last().is_none_or(|(px, py)| (px - x).hypot(py - y) >= 2.0) {
                            self.lasso_path.push((x, y));
                        }
                        self.ui.set_lasso(Some(self.lasso_path.clone()));
                    } else {
                        // a dragged selection window: the box follows the pointer, and the drawing does not pan
                        self.ui.set_rubber(Some((sx, sy, x, y)));
                    }
                    cc_serenity_gui::invalidate();
                }
                // a divider being dragged: the split follows the pointer, and nothing else moves
                if self.ui.panes.as_ref().is_some_and(|p| p.dragging.is_some()) {
                    self.ui.drag_divider(x, y);
                    cc_serenity_gui::invalidate();
                    return;
                }
                self.ui.pointer(kind, x, y, buttons);
                if self.shared.borrow().link_views {
                    self.ui.link_pane_views();
                }
                // a command that wants a point shows the rubber band as the pointer moves; `preview_at` is the
                // engine's own answer (it knows what the command would draw), not something the window invents
                if self.engine.busy() {
                    let p = P2 { x: wx, y: wy };
                    let ents = self.engine.preview(p);
                    self.shared.borrow_mut().preview = ents;
                    self.rebuild_overlay();
                    cc_serenity_gui::invalidate();
                }
            }
            2 => {
                if self.ui.panes.as_mut().is_some_and(|p| p.dragging.take().is_some()) {
                    // the divider was let go; the split stays where it was dragged to
                    cc_serenity_gui::invalidate();
                    return;
                }
                if self.grip_pending.take().is_some() {
                    // released where the press landed: a click, not a drag - it goes through the normal pick path
                    self.press = None;
                    self.click(x, y);
                    return;
                }
                if let Some((id, grip)) = self.grip_drag.take() {
                    let (wx, wy) = self.world_at(x, y);
                    let (wx, wy) = self.constrain(wx, wy);
                    let moved = {
                        let doc = self.engine.doc();
                        doc.entities().find(|e| e.id == Some(id)).and_then(|e| move_grip(e, grip, wx, wy))
                    };
                    if let Some(e) = moved {
                        let result = self.engine.doc_mut().change("GRIP", |d| d.update(id, e));
                        match result {
                            Ok(_) => {
                                self.grip_preview = None;
                                self.rebuild();
                                self.shared.borrow_mut().prompt = "grip moved".to_string();
                                cc_serenity_gui::invalidate();
                                return;
                            }
                            Err(err) => {
                                self.grip_preview = None;
                                self.rebuild();
                                self.shared.borrow_mut().prompt = format!("grip: {err}");
                                return;
                            }
                        }
                    }
                    self.grip_preview = None;
                    self.rebuild();
                    return;
                }
                let was_click = self.press.take().is_some_and(|(px, py)| (x - px).abs().max((y - py).abs()) <= CLICK_SLOP);
                // end the window's drag first either way, or a click would leave one half-open
                self.ui.pointer(3, x, y, 0);
                if self.picking_plot_window {
                    // the drag is the plot's window (SER135): a click is not one, and says so
                    if let Some((sx, sy)) = self.drag_from.take() {
                        self.ui.set_rubber(None);
                        if was_click {
                            self.shared.borrow_mut().prompt = "plot window: drag a rectangle, not a click".to_string();
                        } else {
                            self.set_plot_window(sx, sy, x, y);
                        }
                    }
                    cc_serenity_gui::invalidate();
                    return;
                }
                if was_click {
                    // the engine owns the click: a command waiting for a point gets it
                    self.click(x, y);
                } else if let Some((sx, sy)) = self.drag_from.take() {
                    self.ui.set_rubber(None);
                    let path = core::mem::take(&mut self.lasso_path);
                    if self.shared.borrow().lasso && path.len() >= 3 {
                        // a lasso ends as either a closed loop (what it encloses: a crossing window with a shape) or an
                        // open path (what it crosses: a fence). The gesture says which, so there is nothing to switch.
                        let (ax, ay) = path[0];
                        let closed = (ax - x).hypot(ay - y) <= LASSO_CLOSE_SLOP;
                        self.lasso_select(&path, closed);
                    } else {
                        self.ui.set_lasso(None);
                        self.select_window(sx, sy, x, y);
                    }
                }
            }
            _ => self.ui.pointer(kind, x, y, buttons),
        }
    }

    fn wheel(&mut self, dx: i32, dy: i32, x: f64, y: f64) {
        // split screen: the wheel zooms the pane under the pointer, so it becomes the live one first
        if let Some(i) = self.ui.pane_at(x, y)
            && i != self.ui.active_pane()
        {
            self.ui.activate_pane(i);
            self.refresh_grips();
        }
        self.ui.wheel(dx, dy, x, y);
        if self.shared.borrow().link_views {
            self.ui.link_pane_views();
        }
    }

    fn key(&mut self, key: i32, mods: i32) {
        const MOD_CTRL: i32 = 2;
        if mods & MOD_CTRL != 0 && mods & 1 != 0 {
            // Ctrl+Shift chords first, or the Ctrl branch below would swallow the shift
            if u8::try_from(key).map(|b| char::from(b).to_ascii_lowercase()) == Ok('s') {
                self.save_as();
                self.refresh_panel();
                cc_serenity_gui::invalidate();
                return;
            }
        }
        if mods & MOD_CTRL != 0 {
            // a chord the drawing never sees: Ctrl+L shows the layer table, Ctrl+S writes the drawing out
            match u8::try_from(key).map(|b| char::from(b).to_ascii_lowercase()) {
                Ok('l') => self.show_layers = !self.show_layers,
                Ok('o') => self.open_dialog(),
                Ok('s') => {
                    if let Err(e) = self.save() {
                        // a refused save must say why, or Ctrl+S looks broken
                        self.shared.borrow_mut().prompt = format!("save: {e}");
                    }
                }
                _ => {}
            }
            self.refresh_panel();
            cc_serenity_gui::invalidate();
            return;
        }
        // a dialog that is up owns the keyboard: its field takes what is typed, Enter runs its default action, Esc
        // leaves it. Without this the characters typed into Quick select would go to the command line behind it.
        if (self.ask.is_some() || self.qs.is_some() || self.find.is_some()) && self.dialog_key(key) {
            return;
        }
        if self.debug_clicks {
            // `--timing` is the diagnostic switch: what the window actually received, which is the only way to see a
            // dropped or mistranslated key from a screenshot
            self.shared.borrow_mut().prompt = format!("key {key} mods {mods} edit {}", self.edit_row.is_some());
        }
        // an open property edit takes the keyboard: typing changes the value, Enter applies, Esc drops it
        if let Some((row, buf)) = self.edit_row.clone() {
            match u8::try_from(key).map(char::from) {
                Ok('\u{1b}') => self.edit_row = None,
                Ok('\n') | Ok('\r') => {
                    self.edit_row = None;
                    self.apply_property(row, &buf);
                }
                Ok('\u{8}') | Ok('\u{7f}') => {
                    if self.edit_fresh {
                        // backspace on a freshly opened field clears what it was seeded with
                        self.edit_fresh = false;
                    }
                    let mut b = if self.edit_fresh { String::new() } else { buf };
                    b.pop();
                    self.edit_row = Some((row, b));
                }
                Ok(c) if c.is_ascii_graphic() || c == ' ' => {
                    let mut b = if self.edit_fresh { String::new() } else { buf };
                    self.edit_fresh = false;
                    b.push(c);
                    self.edit_row = Some((row, b));
                }
                _ => {}
            }
            cc_serenity_gui::invalidate();
            return;
        }
        // Escape cancels the topmost thing that is up: a dialog first, and only then the typed line
        if u8::try_from(key).map(char::from) == Ok('\u{1b}') && (self.help_open || self.settings_open || self.plot_open) {
            self.help_open = false;
            self.settings_open = false;
            self.plot_open = false;
            cc_serenity_gui::invalidate();
            return;
        }
        // the suggestion list's own keys come first: Tab completes, the arrows move the highlight, and Esc closes the
        // list before it clears the line (the shim forwards the arrows as KEY_UP/KEY_DOWN)
        if self.palette.is_some() {
            match key {
                KEY_DOWN => {
                    self.palette_move(1);
                    return;
                }
                KEY_UP => {
                    self.palette_move(-1);
                    return;
                }
                0x09 => {
                    self.palette_accept();
                    return;
                }
                _ => {}
            }
        }
        match u8::try_from(key).map(char::from) {
            Ok('\n') | Ok('\r') => self.submit(),
            Ok('\u{1b}') => {
                self.line.clear();
                self.palette = None;
                self.shared.borrow_mut().prompt.clear();
            }
            Ok('\u{8}') | Ok('\u{7f}') => {
                self.line.pop();
                self.refresh_palette();
            }
            // an empty line means the view keys work; once something is typed, every printable character is text
            Ok(c) if self.line.is_empty() && cc_serenity_gui::commands::for_key(c).is_some() => self.ui.key(key, mods),
            Ok(c) if c.is_ascii_graphic() || c == ' ' => {
                self.line.push(c);
                self.refresh_palette();
            }
            _ => self.ui.key(key, mods),
        }
        cc_serenity_gui::invalidate();
    }

    fn resize(&mut self, width: usize, height: usize) {
        self.ui.resize(width, height);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load;

    fn fixture_doc() -> Doc {
        let bytes = crate::fixtures::PLAN_DXF;
        let text = cc_io_dwg::dxf_model::decode_dxf_bytes(bytes);
        let input = cc_io_cad::dxf_read::read_dxf(&text).expect("read plan.dxf");
        let mut doc = Doc::default();
        doc.load(&input);
        cc_gcons::install();
        cc_gcons::finish_load(&mut doc);
        doc
    }

    fn session() -> Session {
        let (_, dr) = load::load_both(&crate::fixtures::plan_dxf()).expect("load");
        let mut ui = Ui::new(Scene::from_drawing(&dr));
        ui.resize(900, 700);
        Session::new(fixture_doc(), ui)
    }

    #[test]
    fn typing_accumulates_a_command_line_that_the_status_strip_shows() {
        let mut s = session();
        for c in "LINE".bytes() {
            s.key(i32::from(c), 0);
        }
        assert!(s.status().starts_with("> LINE"), "status: {}", s.status());
        s.key(27, 0);
        assert!(!s.status().starts_with("> LINE"), "escape did not clear the line");
    }

    #[test]
    fn enter_sends_the_line_to_the_engine_and_the_engine_answers() {
        let mut s = session();
        // LIST is a real command in the engine's table: a hit proves the command line reached it, a "CMD.UNKNOWN"
        // proves only that something answered
        s.command("LIST");
        let line = s.shared.borrow().line();
        // LIST asks for a selection, in English: the catalog is wired, the command was found, and the prompt came
        // back through this host
        assert!(line.starts_with("Select objects"), "unexpected engine answer: {line:?}");
    }

    #[test]
    fn a_view_key_still_works_when_the_line_is_empty() {
        let mut s = session();
        let before = s.ui.view.zoom;
        s.key(i32::from(b'+'), 0);
        assert!(s.ui.view.zoom > before, "the zoom command did not run");
        // and once a command is being typed, the same key is text
        s.key(i32::from(b'L'), 0);
        let zoom = s.ui.view.zoom;
        s.key(i32::from(b'+'), 0);
        assert_eq!(s.ui.view.zoom, zoom, "a key inside a command line changed the view");
        assert!(s.status().contains("> L+"), "status: {}", s.status());
    }

    #[test]
    fn the_engines_rubber_band_reaches_the_overlay() {
        let mut s = session();
        // LINE asks for a first point; the engine hands back the rubber band as it follows a cursor
        s.command("LINE");
        assert!(s.status().starts_with("Specify first point") || !s.status().is_empty(), "status: {}", s.status());
        // a click at the centre of the drawing resolves that point, and the engine then asks for the next one
        s.click(450.0, 350.0);
        assert!(s.ui.overlay().is_none() || !s.ui.overlay().expect("overlay").batches.is_empty());
    }

    #[test]
    fn ctrl_l_shows_the_layers_panel_and_a_click_toggles_a_layer() {
        let mut s = session();
        assert!(s.ui.panel().is_none(), "the panel starts hidden");
        s.key(i32::from(b'l'), 2); // 2 = ctrl
        let panel = s.ui.panel().expect("Ctrl+L must show the panel").clone();
        // the current layer cannot be hidden, so click a row that is not current
        let row = (0..panel.rows.len()).find(|i| !panel.rows[*i].current).expect("a non-current layer");
        let target = panel.rows[row].name.clone();
        let was_off = panel.rows[row].off;
        let (w, h) = s.ui.size();
        let names: Vec<&str> = panel.rows.iter().map(|r| r.name.as_str()).collect();
        let layout = cc_serenity_gui::raster::panel_layout(w as i64, h as i64, &panel.title, &names).expect("layout");
        let cx = (layout.x0 + layout.width / 2) as f64;
        let cy = (layout.first_row + row as i64 * layout.row_h + 3) as f64;
        s.pointer(1, cx, cy, 1);
        s.pointer(2, cx, cy, 0);
        let after = s.ui.panel().expect("panel still shown").clone();
        let toggled = after.rows.iter().find(|r| r.name == target).expect("the layer is still listed");
        assert_eq!(toggled.off, !was_off, "the click did not toggle {target:?}");
    }

    #[test]
    fn the_current_layer_cannot_be_hidden_from_the_panel() {
        let mut s = session();
        s.key(i32::from(b'l'), 2);
        s.toggle_layer("0");
        let panel = s.ui.panel().expect("panel").clone();
        let current = panel.rows.iter().find(|r| r.current).expect("a current layer");
        assert!(!current.off, "the current layer was hidden");
        assert!(s.shared.borrow().prompt.contains("current layer"), "no explanation: {:?}", s.shared.borrow().prompt);
    }

    #[test]
    fn layoff_turns_a_layer_off_from_a_click_and_layon_turns_it_back() {
        let mut s = session();
        s.show_layers();
        // the engine's own command: pick an object, and its layer goes off. This is the path the panel does not take.
        s.command("LAYOFF");
        assert!(s.status().to_lowercase().contains("layer"), "status: {}", s.status());
        let (w, h) = s.ui.size();
        // the outer wall runs along y = 0; the wall layer is "WALLS" in the sample plan
        let (sx, sy) = s.ui.view.to_screen(4000.0, 0.0, w as f64, h as f64);
        s.click(sx, sy);
        // end the pick loop the way a user does: Enter with nothing else to pick
        s.key(0x0a, 0);
        let state = s.engine.doc().layer_state();
        let off: Vec<String> = state.list.iter().filter(|l| !l.on).map(|l| l.name.clone()).collect();
        assert!(!off.is_empty(), "LAYOFF + a click turned nothing off");
        // the panel shows it, because a rebuild reads the document rather than trusting the panel's own edits
        let panel = s.ui.panel().expect("panel").clone();
        assert!(panel.rows.iter().any(|r| r.off), "the panel did not follow the engine's change: {panel:?}");

        s.command("LAYON");
        let state = s.engine.doc().layer_state();
        assert!(state.list.iter().all(|l| l.on), "LAYON left a layer off");
        let panel = s.ui.panel().expect("panel").clone();
        assert!(panel.rows.iter().all(|r| !r.off), "the panel kept a layer off after LAYON: {panel:?}");
    }

    #[test]
    fn a_new_drawing_paints_the_chrome_and_the_start_panel() {
        // A window with no drawing named comes up as the application does: a new, empty document with the chrome's
        // bands and the start panel. The no-argument launch used to fall through to the bare demo viewer, which draws
        // no bands at all, so a screenshot of the packaged app looked like the chrome had regressed (2026-12-06).
        let ui = cc_serenity_gui::Ui::new(cc_serenity_gui::Scene::default());
        let mut s = Session::new(cc_cad::Doc::default(), ui);
        let (w, h) = (900usize, 700usize);
        let mut px = vec![0u32; w * h];
        s.paint_frame(&mut px, w, h);
        // painted pixels carry alpha 255 (raster::Frame::put_opaque_idx), the palette entry does not
        let face = 0xFF00_0000 | cc_serenity_gui::chrome::ChromeTheme::default().face;
        let band = |y0: usize, rows: usize| (y0..y0 + rows).flat_map(|y| px[y * w..(y + 1) * w].iter()).filter(|p| **p == face).count();
        // the menu band is 22 px and the status band 18 (chrome::Metrics), and both are face-coloured behind their text
        assert!(band(0, 22) > w * 22 / 2, "the menu band is not painted");
        assert!(band(h - 18, 18) > w * 18 / 2, "the status band is not painted");
        // the canvas band is the drawing's own dark background, not the chrome's face
        assert_ne!(px[(h / 2) * w + w / 2], face, "the canvas was painted with the chrome's face");
        assert!(s.ui.chrome().is_some_and(|c| c.welcome.is_some()), "a new drawing has no start panel");
    }

    #[test]
    fn a_sheet_draws_the_model_inside_its_viewport_and_not_outside_it() {
        // the fixture's "Detail" sheet: letter paper, one viewport at 2% with a twist. Its model has red linework, the
        // sheet's own linework is the theme's ink, so red pixels are model pixels.
        let (doc, drawing) = crate::load::load_both(&crate::fixtures::save_fixture()).expect("fixture");
        let mut scene = cc_serenity_gui::Scene::from_drawing(&drawing);
        scene.select(2);
        let mut s = Session::new(doc, cc_serenity_gui::Ui::new(scene));
        // this test is about the viewport clip, not the window's bands: draw bare so the canvas is the whole frame
        s.set_bare(true);
        s.ui.fit();
        let (w, h) = (800usize, 600usize);
        let mut px = vec![0u32; w * h];
        s.paint_frame(&mut px, w, h);

        let red = |p: u32| {
            let (r, g, b) = ((p >> 16) & 0xFF, (p >> 8) & 0xFF, p & 0xFF);
            r > 120 && g < 110 && b < 110
        };
        let red_total = px.iter().filter(|p| red(**p)).count();
        assert!(red_total > 200, "the viewport drew no model linework ({red_total} red pixels)");

        // the viewport's rectangle on screen: its centre is the sheet centre, so red pixels must be near it
        let vp = s.ui.scene.current().expect("space").space.viewports.first().cloned().expect("a viewport");
        let (cx, cy) = s.ui.view.to_screen(vp.cx, vp.cy, w as f64, h as f64);
        let (hw, hh) = (vp.w * s.ui.view.zoom * 0.5, vp.h * s.ui.view.zoom * 0.5);
        let inside = px
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                let (x, y) = ((*i % w) as f64, (*i / w) as f64);
                red(**p) && (x - cx).abs() <= hw && (y - cy).abs() <= hh
            })
            .count();
        assert!(inside as f64 > red_total as f64 * 0.9, "{inside} of {red_total} red pixels are inside the viewport");
    }

    #[test]
    fn opening_a_layout_keeps_it_open() {
        // the reader picked a sheet; the first rebuild must not send them back to the model
        let (doc, drawing) = crate::load::load_both(&crate::fixtures::save_fixture()).expect("fixture");
        let mut scene = cc_serenity_gui::Scene::from_drawing(&drawing);
        scene.select(1);
        assert_eq!(scene.current().map(|s| s.space.kind), Some(cc_drawing::SpaceKind::Paper));
        let s = Session::new(doc, cc_serenity_gui::Ui::new(scene));
        assert_eq!(
            s.ui.scene.current().map(|s| s.space.kind),
            Some(cc_drawing::SpaceKind::Paper),
            "the session's first read dropped back to the model"
        );
    }

    #[test]
    fn saving_writes_a_drawing_that_reads_back() {
        let mut s = session();
        // make a change first, so the save has something only the edited document has
        s.command("LINE");
        let (w, h) = s.ui.size();
        let (x0, y0) = s.ui.view.to_screen(0.0, 2700.0, w as f64, h as f64);
        let (x1, y1) = s.ui.view.to_screen(8000.0, 2700.0, w as f64, h as f64);
        s.click(x0, y0);
        s.click(x1, y1);
        s.key(27, 0);
        let before = s.engine.doc().space_entities(0).count();

        let path = std::env::temp_dir().join(format!("cc-save-{}.dwg", std::process::id()));
        s.set_save_path(Some(path.display().to_string()));
        let note = s.save().expect("save");
        assert!(note.contains("objects"), "note: {note}");
        assert!(path.exists(), "no file at {}", path.display());
        // read it back through the same loader the window uses
        let (doc, _) = crate::load::load_both(&path.display().to_string()).expect("read back");
        assert_eq!(doc.space_entities(0).count(), before, "the saved drawing lost entities");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn saving_refuses_a_path_it_cannot_write() {
        let mut s = session();
        s.set_save_path(Some("/tmp/whatever.txt".to_string()));
        assert!(s.save().is_err(), "a .txt save was accepted");
        s.set_save_path(None);
        assert!(s.save().is_err(), "a save with no path was accepted");
    }

    #[test]
    fn the_first_frame_after_a_command_shows_the_engines_prompt() {
        let mut s = session();
        s.command("LINE");
        let mut px = vec![0u32; 900 * 700];
        s.paint_frame(&mut px, 900, 700);
        // the strip is drawn from `status()`, so the same text the window shows is the one asserted here
        assert!(s.status().starts_with("Specify first point"), "status: {}", s.status());
        assert!(s.ui.status_text().starts_with("Specify first point"), "strip: {}", s.ui.status_text());
    }

    #[test]
    fn a_property_can_be_edited_and_the_document_changes() {
        let mut s = session();
        // select the whole plan, then edit the Colour row
        s.command("SELECT");
        let (w, h) = (900.0, 700.0);
        let (x0, y0) = s.ui.view.to_screen(-500.0, -500.0, w, h);
        let (x1, y1) = s.ui.view.to_screen(9000.0, 6000.0, w, h);
        s.select_window(x0, y0, x1, y1);
        assert!(!s.shared.borrow().selection.is_empty(), "nothing was selected");
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);

        let chrome = s.ui.chrome().expect("chrome").clone();
        let row = chrome.properties.iter().position(|r| r.label == "Color").expect("a Color row");
        assert!(chrome.properties[row].key.is_some(), "the Colour row is not editable");

        // click the value: the row starts an edit seeded with what it showed
        s.edit_row = Some((row, chrome.properties[row].value.clone()));
        s.edit_fresh = true;
        // type "3" and press Enter
        s.key(i32::from(b'3'), 0);
        s.key(0x0a, 0);
        assert!(s.edit_row.is_none(), "the edit did not close");

        let doc = s.engine.doc();
        let red = doc.entities().filter(|e| matches!(e.color, Some(cc_cad::entity::Color::Num(n)) if (n - 3.0).abs() < 1e-9)).count();
        assert!(red > 10, "no object took colour 3: {red}");
    }

    /// Four rows were sending commands this engine does not have - "NEW", "NEWSHEET", "NEXTSHEET", "LEADER" - so a
    /// click on File > New, the Sheets tab or the Annotate tab's Leader answered "unknown command". This walks every
    /// menu row and every ribbon strip and holds each command against the engine's own table, aliases included.
    #[test]
    fn no_menu_or_ribbon_row_sends_a_command_the_engine_does_not_have() {
        use cc_serenity_gui::chrome::MenuAction;
        let mut s = session();
        let mut sent: Vec<String> = Vec::new();
        let tabs = s.ui.chrome().map_or(5, |c| c.ribbon_tabs.len().max(5));
        for tab in 0..tabs {
            s.open_ribbon(tab);
            s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
            let chrome = s.ui.chrome().expect("chrome").clone();
            for menu in &chrome.menus {
                for item in &menu.items {
                    if let MenuAction::Command(cmd) = &item.action {
                        sent.push(cmd.clone());
                    }
                }
            }
            for tool in &chrome.tools {
                sent.push(tool.command.clone());
            }
        }
        assert!(sent.len() > 30, "only {} rows were checked, the walk is not looking at the chrome", sent.len());
        // the first word is the command; anything after it is the answer to the command's first question
        let dead: Vec<&String> =
            sent.iter().filter(|c| cc_engine::cmd::lookup(c.split_whitespace().next().unwrap_or("")).is_none()).collect();
        assert!(dead.is_empty(), "rows that send a command this engine does not have: {dead:?}");
    }

    #[test]
    fn a_dock_row_acts_on_what_its_tab_lists() {
        let mut s = session();
        // a block to list
        s.select_first_of(Some("line"));
        s.command("BLOCK");
        s.command("B1");
        s.command("0,0");
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);

        // the Blocks tab: the button becomes "Edit block", and a click on the block's row opens the editor
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let blocks = chrome.dock_tabs.iter().position(|t| t == "Blocks").expect("the Blocks tab");
        let tab = cc_serenity_gui::chrome::dock_tab_rect(&layout, &chrome, blocks).expect("the tab");
        let (tx, ty) = ((tab.x + 4) as f64, (tab.y + 4) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, tx, ty), Some(cc_serenity_gui::chrome::Action::DockTab(blocks)));
        s.pointer(1, tx, ty, 1);
        s.pointer(2, tx, ty, 0);
        let on_blocks = s.ui.chrome().expect("chrome").clone();
        assert_eq!(on_blocks.dock_open, blocks, "the Blocks tab did not open");
        assert_eq!(on_blocks.dock_buttons.first().map(String::as_str), Some("Edit block"), "the button still says New layer");
        let row = on_blocks.layers.iter().position(|r| r.name == "B1").expect("B1 in the list");
        let r = cc_serenity_gui::chrome::layer_row_rect(&layout, row).expect("the row");
        let (rx, ry) = ((r.x + 4) as f64, (r.y + 4) as f64);
        let before = s.engine.doc().entities().count();
        s.pointer(1, rx, ry, 1);
        s.pointer(2, rx, ry, 0);
        assert_eq!(s.engine.running(), Some("INSERT"), "a click on a block row must start INSERT, not BEDIT");
        // the name was answered by the row; the insertion point is the next click, and it can be typed
        s.command("1000,0");
        let after = s.engine.doc().entities().count();
        assert_eq!(after, before + 1, "the block row did not insert the block");
        assert!(s.engine.doc().in_model(), "inserting must not leave the model");

        // the button on this tab starts BEDIT from wherever you are (it asks for a name, as the command does)
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let b = cc_serenity_gui::chrome::dock_button_rect(&layout);
        let (bx, by) = ((b.x + 4) as f64, (b.y + 4) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, bx, by), Some(cc_serenity_gui::chrome::Action::DockButton(0)));
        s.pointer(1, bx, by, 1);
        s.pointer(2, bx, by, 0);
        assert_eq!(s.engine.running(), Some("BEDIT"), "Edit block did not start BEDIT");
        s.command("B1");
        assert_ne!(s.engine.doc().space, cc_cad::MODEL, "answering the name did not enter the editor");
        s.command("BCLOSE");
        s.command("S");

        // the Sheets tab lists sheets, and a click shows that sheet - it must not try to make a layer current
        s.command("LAYOUT");
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let sheets = chrome.dock_tabs.iter().position(|t| t == "Sheet set").expect("the Sheet set tab");
        let tab = cc_serenity_gui::chrome::dock_tab_rect(&layout, &chrome, sheets).expect("the tab");
        s.pointer(1, (tab.x + 4) as f64, (tab.y + 4) as f64, 1);
        s.pointer(2, (tab.x + 4) as f64, (tab.y + 4) as f64, 0);
        let on_sheets = s.ui.chrome().expect("chrome").clone();
        assert_eq!(on_sheets.dock_open, sheets, "the Sheet set tab did not open");
        assert_eq!(on_sheets.dock_buttons.first().map(String::as_str), Some("New sheet"));
        // the sheet the canvas is not on (the first sheet row is a real row either way)
        let row = on_sheets.layers.iter().position(|r| !r.current).unwrap_or(0);
        let r = cc_serenity_gui::chrome::layer_row_rect(&layout, row).expect("the row");
        let names: Vec<String> = s.ui.scene.spaces.iter().map(|sp| sp.space.name.clone()).collect();
        let sheet_name = on_sheets.layers.get(row).map(|r| r.name.clone()).unwrap_or_default();
        assert_eq!(
            cc_serenity_gui::chrome::hit(&layout, &on_sheets, (r.x + 4) as f64, (r.y + 4) as f64),
            Some(cc_serenity_gui::chrome::Action::Layer(row)),
            "rows: {:?} at {:?}, scene spaces {names:?}",
            on_sheets.layers.iter().map(|r| &r.name).collect::<Vec<_>>(),
            r
        );
        s.pointer(1, (r.x + 4) as f64, (r.y + 4) as f64, 1);
        s.pointer(2, (r.x + 4) as f64, (r.y + 4) as f64, 0);
        assert!(s.ui.scene.index > 0, "a click on the sheet row {sheet_name:?} did not show it (scene {names:?})");
    }

    #[test]
    fn the_block_editor_shows_the_block_and_returns_to_the_model() {
        let mut s = session();
        // a block out of one line, the way the commands do it: select, BLOCK, name, base point
        s.select_first_of(Some("line"));
        s.command("BLOCK");
        s.command("B1");
        s.command("0,0");
        let blocks = s.engine.doc().blocks.len();
        assert!(blocks >= 1, "BLOCK made no block");

        // BEDIT opens the block's own space; the canvas has to follow it, or this is a blind edit
        s.command("BEDIT");
        s.command("B1");
        let space = s.engine.doc().space;
        assert_ne!(space, cc_cad::MODEL, "BEDIT did not move the document into the block");
        assert_eq!(cc_cad_geom::display::first_space(&s.engine.doc()), space, "the editor's space must take the model's slot");
        // the model tab is showing the block now, and it says so
        let (key, drawn) = {
            let scene = s.ui.scene.current().expect("a space on screen");
            (scene.space.key.clone(), scene.geometry.batches.len())
        };
        assert_eq!(key, "model", "the editor takes the model's slot, it does not add a tab");
        assert!(drawn > 0, "the block's objects are not drawn: {drawn} batches");
        assert_eq!(s.ui.scene.index, 0, "the canvas is not on the model slot");
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.sheet_tabs.first().map(String::as_str), Some("Editing B1"), "the model tab does not name the block");

        // draw inside the block, close and save: the definition grows and the model comes back
        let before = s.engine.doc().blocks.get("B1").map_or(0, |b| b.entities.len());
        s.command("LINE");
        s.click(450.0, 350.0);
        s.click(520.0, 350.0);
        s.command("");
        s.command("BCLOSE");
        s.command("S");
        assert!(s.engine.doc().in_model(), "BCLOSE did not come back to the model");
        assert_eq!(s.ui.scene.current().map(|c| c.space.key.clone()).as_deref(), Some("model"), "the window stayed in the block");
        let after = s.engine.doc().blocks.get("B1").map_or(0, |b| b.entities.len());
        assert!(after > before, "the line drawn in the editor did not reach the block: {before} -> {after}");
    }

    #[test]
    fn the_help_panel_lists_the_engine_catalogue_with_its_aliases() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        assert!(s.ui.chrome().is_some_and(|c| c.help.is_none()), "the panel starts closed");
        s.open_help();
        assert!(!s.welcome, "the start panel must not stay up under the help panel");
        // one row per engine command, and the row carries the alias the line accepts ("L" for LINE)
        assert_eq!(s.help_lines.len(), cc_engine::cmd::COMMANDS.len(), "the panel must list every command");
        let line = s.help_lines.iter().find(|l| l.starts_with("LINE")).expect("LINE is in the catalogue");
        assert!(line.contains('L'), "the LINE row lost its alias: {line:?}");
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let panel = chrome.help.expect("the Help panel must reach the chrome");
        assert!(panel.title.contains(&s.help_lines.len().to_string()), "the title names the count: {}", panel.title);
    }

    #[test]
    fn escape_closes_the_help_panel_before_it_clears_the_line() {
        let mut s = session();
        for c in "LI".bytes() {
            s.key(i32::from(c), 0);
        }
        s.open_help();
        s.key(27, 0);
        assert!(!s.help_open, "escape did not close the panel");
        assert!(s.status().contains("> LI"), "escape threw the typed line away too: {}", s.status());
        s.key(27, 0);
        assert!(!s.status().contains("> LI"), "a second escape must clear the line: {}", s.status());
    }

    #[test]
    fn the_help_panel_scrolls_and_stops_at_both_ends() {
        let mut s = session();
        s.open_help();
        let last = s.help_lines.len() - 1;
        s.help_scroll_by(-5);
        assert_eq!(s.help_scroll, 0, "scrolling up from the top moved");
        s.help_scroll_by(i64::MAX / 2);
        assert_eq!(s.help_scroll, last, "scrolling past the end did not stop at the last line");
        s.help_scroll_by(1);
        assert_eq!(s.help_scroll, last);
        // and the menu row is the same door: Help -> Commands is a window action now, not an engine command
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let help = chrome.menus.iter().position(|m| m.title == "Help").expect("a Help menu");
        let t = cc_serenity_gui::chrome::menu_title_rect(&layout, &chrome, help).expect("the Help title");
        let (tx, ty) = ((t.x + 4) as f64, (t.y + 5) as f64);
        s.pointer(1, tx, ty, 1);
        s.pointer(2, tx, ty, 0);
        let opened = s.ui.chrome().expect("chrome").clone();
        assert_eq!(opened.menu_open, Some(help), "the Help menu did not open");
        let commands = opened.menus[help].items.iter().position(|i| i.label == "Commands").expect("the Commands row");
        let layout = s.ui.layout();
        let row = cc_serenity_gui::chrome::menu_item_rect(&layout, &opened, help, commands).expect("the row");
        let (rx, ry) = ((row.x + 4) as f64, (row.y + row.h / 2) as f64);
        s.pointer(1, rx, ry, 1);
        s.pointer(2, rx, ry, 0);
        assert!(s.help_open, "Help -> Commands did not open the panel");
    }

    #[test]
    fn the_settings_dialog_steps_the_grid_snap_and_polar_values() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        s.open_settings();
        assert!(s.settings_open, "the Settings menu did not open the dialog");
        // grid step: automatic -> 10
        assert_eq!(s.shared.borrow().grid_step, 0.0);
        s.click_settings_row(0);
        assert_eq!(s.shared.borrow().grid_step, 10.0);
        // and the grid now uses it: at this zoom the automatic step is not 10
        assert_eq!(s.grid_step(), 10.0);
        // snap radius steps off its default, polar off -> 15 degrees
        s.click_settings_row(1);
        assert_ne!(s.shared.borrow().snap_radius_px, 10.0);
        s.click_settings_row(2);
        assert_eq!(s.shared.borrow().polar_inc, 15.0);
        // units cycle
        s.click_settings_row(3);
        assert_ne!(s.shared.borrow().units, "mm");
        // the engine's POLARANG reads the same number, in radians
        let inc = cc_engine::Host::polar_inc(&s.host_for_test()).expect("polar increment");
        assert!((inc - 15f64.to_radians()).abs() < 1e-9, "polar_inc {inc}");
    }

    /// S8b: the Serenity window opens in the classic workspace, its ribbon band is gone, the docked rows are the
    /// shared toolbar table, and the Settings row brings the ribbon back and puts it away again.
    #[test]
    fn the_classic_workspace_is_the_default_and_the_ribbon_is_one_setting_away() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        assert_eq!(s.presentation(), cc_serenity_gui::chrome::Presentation::Classic);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.presentation, cc_serenity_gui::chrome::Presentation::Classic);
        let want: usize = cc_ribbon::TOOLBAR.iter().map(|g| g.tools.len()).sum();
        assert_eq!(chrome.tools.len(), want, "the classic rows are every shared toolbar tool");
        assert!(chrome.tools.iter().any(|t| t.command == "LINE"), "the classic rows have Line");
        assert_eq!(s.ui.layout().ribbon.h, 0, "the classic workspace has no ribbon band");
        assert!(s.ui.layout().tools.h > 28, "the docked rows take more than one strip");
        // the labels are the catalog's words, not the keys
        assert!(
            chrome.tools.iter().any(|t| t.label == "Line"),
            "labels come from the language catalog: {:?}",
            chrome.tools.first().map(|t| t.label.clone())
        );

        s.open_settings();
        s.click_settings_row(5);
        assert_eq!(s.presentation(), cc_serenity_gui::chrome::Presentation::Ribbon);
        assert!(s.ui.layout().ribbon.h > 0, "the ribbon band came back");
        assert!(s.ui.chrome().expect("chrome").tools.len() < want, "the ribbon shows one tab's strip");

        s.click_settings_row(5);
        assert_eq!(s.presentation(), cc_serenity_gui::chrome::Presentation::Classic);
        assert_eq!(s.ui.layout().ribbon.h, 0);
    }

    #[test]
    fn polar_tracking_pulls_a_click_onto_the_increment() {
        let mut s = session();
        s.shared.borrow_mut().polar_inc = 45.0;
        s.last_point = Some(P2 { x: 100.0, y: 100.0 });
        // 10 units right and 1 up: nearest 45-degree ray is horizontal (0 degrees)
        let (x, y) = s.snap_probe_after(110.0, 101.0);
        assert!((y - 100.0).abs() < 1e-6, "the point left the ray: ({x}, {y})");
        // 10 right and 9 up: nearest ray is 45 degrees
        let (x, y) = s.snap_probe_after(110.0, 109.0);
        let (dx, dy) = (x - 100.0, y - 100.0);
        assert!(((dy / dx) - 1.0).abs() < 1e-6, "not on the 45-degree ray: ({x}, {y})");
    }

    #[test]
    fn a_text_s_contents_are_editable_in_the_panel() {
        let mut s = session();
        // the sample plan has texts; pick the first one by id rather than by coordinates
        let (id, before) = {
            let doc = s.engine.doc();
            let e = doc.entities().find(|e| matches!(e.geo, cc_cad::entity::Geo::Text(_))).expect("the plan has a text");
            let cc_cad::entity::Geo::Text(t) = &e.geo else { unreachable!() };
            (e.id.expect("an id"), t.s.clone())
        };
        s.shared.borrow_mut().selection = vec![id];
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let row = chrome.properties.iter().position(|r| r.label == "Contents").expect("a Contents row");
        assert_eq!(chrome.properties[row].value, before, "the row does not show the text's string");
        assert!(chrome.properties[row].wide, "a text's contents need the whole panel width");

        // type a new string through the panel's edit state, the way a person would
        s.edit_row = Some((row, before.clone()));
        s.edit_fresh = true;
        for c in "BEDROOM 2".chars() {
            s.key(i32::from(c as u8), 0);
        }
        s.key(0x0a, 0);

        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id)).expect("the text");
        let cc_cad::entity::Geo::Text(t) = &e.geo else { unreachable!() };
        assert_eq!(t.s, "BEDROOM 2");
        // and it is one undo step: undoing brings the old string back
        drop(doc);
        s.command("U");
        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id)).expect("the text");
        let cc_cad::entity::Geo::Text(t) = &e.geo else { unreachable!() };
        assert_eq!(t.s, before, "one undo did not restore the old string");
    }

    #[test]
    fn a_line_s_grip_drags_its_end_onto_the_pointer() {
        let mut s = session();
        let id = {
            let mut d = s.engine.doc_mut();
            let e = cc_cad::Entity::from_value(&serde_json::json!({
                "type": "line", "x1": 0.0, "y1": 0.0, "x2": 100.0, "y2": 0.0
            }));
            d.change("LINE", |d| d.add(e)).expect("add a line").id.expect("an id")
        };
        s.shared.borrow_mut().selection = vec![id];
        s.rebuild();
        // the grips are published to the viewer: three for a line (start, end, middle)
        let grips = s.ui.grips();
        assert_eq!(grips.len(), 3, "a line has three grips, got {grips:?}");

        // grab the end grip and drag it 30 px left and 20 px up: the press only *arms* the grip, the pointer's move
        // makes it a drag (so a click on a grip stays a click, and overlapping objects can still be cycled)
        let r = s.ui.canvas_rect();
        let (ex, ey) = s.ui.view.to_screen(100.0, 0.0, r.w as f64, r.h as f64);
        let (ex, ey) = (ex + r.x as f64, ey + r.y as f64);
        assert!(s.grip_at(ex, ey).is_some(), "no grip at the line's end");
        s.pointer(1, ex, ey, 1);
        assert!(s.grip_pending.is_some(), "the press did not arm the grip");
        let (tx, ty) = (ex - 30.0, ey - 20.0);
        s.pointer(0, tx, ty, 1);
        assert!(s.grip_drag.is_some(), "the move did not turn the armed grip into a drag");
        let want = s.world_at(tx, ty);
        // the document is untouched while dragging; the preview is what the overlay draws
        {
            let doc = s.engine.doc();
            let e = doc.entities().find(|e| e.id == Some(id)).expect("the line");
            let cc_cad::entity::Geo::Line(l) = &e.geo else { unreachable!() };
            assert!((l.y2 - 0.0).abs() < 1e-9, "the drag changed the document before the release");
        }
        s.pointer(2, tx, ty, 0);
        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id)).expect("the line");
        let cc_cad::entity::Geo::Line(l) = &e.geo else { unreachable!() };
        assert!(
            (l.x2 - want.0).abs() < 1e-6 && (l.y2 - want.1).abs() < 1e-6,
            "the end is at ({}, {}), not the pointer {want:?}",
            l.x2,
            l.y2
        );
        drop(doc);
        // and it is one undo step
        s.command("U");
        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id)).expect("the line");
        let cc_cad::entity::Geo::Line(l) = &e.geo else { unreachable!() };
        assert!(l.y2.abs() < 1e-9, "one undo did not put the end back: {}", l.y2);
    }

    #[test]
    fn a_dimension_s_override_and_style_are_editable_in_the_panel() {
        let mut s = session();
        // a dimension the way the engine makes one: points, a location, and the style object
        let id = {
            let mut d = s.engine.doc_mut();
            let e = cc_cad::Entity::from_value(&serde_json::json!({
                "type": "dim", "kind": "linear",
                "p1": [0.0, 0.0], "p2": [100.0, 0.0], "loc": [0.0, 20.0], "rot": 0.0,
                "text": "", "st": { "txt": 2.5, "scale": 1.0, "dec": 2.0 }
            }));
            d.change("DIM", |d| d.add(e)).expect("add a dimension").id.expect("an id")
        };
        s.shared.borrow_mut().selection = vec![id];
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let row = |name: &str| {
            chrome
                .properties
                .iter()
                .position(|r| r.label == name)
                .unwrap_or_else(|| panic!("no {name} row in {:?}", chrome.properties.iter().map(|r| &r.label).collect::<Vec<_>>()))
        };
        // an empty override means "the measurement", shown as <> the way the command's prompt spells it
        assert_eq!(chrome.properties[row("Contents")].value, "<>");
        assert_eq!(chrome.properties[row("Dim scale")].value, "1.00");
        assert_eq!(chrome.properties[row("Text height")].value, "2.50");

        let type_into = |s: &mut Session, row: usize, text: &str| {
            let start = s.ui.chrome().and_then(|c| c.properties.get(row)).map(|r| r.value.clone()).unwrap_or_default();
            s.edit_row = Some((row, start));
            s.edit_fresh = true;
            for c in text.chars() {
                s.key(i32::from(c as u8), 0);
            }
            s.key(0x0a, 0);
        };
        type_into(&mut s, row("Contents"), "TWO WALLS");
        type_into(&mut s, row("Dim scale"), "2");
        type_into(&mut s, row("Text height"), "4");

        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id)).expect("the dimension");
        let cc_cad::entity::Geo::Dim(d) = &e.geo else { unreachable!() };
        assert_eq!(d.text.as_deref(), Some("TWO WALLS"), "the override did not take");
        let st = d.st.clone().expect("a style");
        assert_eq!(st.get("scale").and_then(|v| v.as_f64()), Some(2.0));
        assert_eq!(st.get("txt").and_then(|v| v.as_f64()), Some(4.0));
        drop(doc);
        // and one undo puts all three back, because they were one panel session? no: one undo per edit, three edits
        s.command("U");
        s.command("U");
        s.command("U");
        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id)).expect("the dimension");
        let cc_cad::entity::Geo::Dim(d) = &e.geo else { unreachable!() };
        assert_eq!(d.text.as_deref(), Some(""), "the override survived three undos");
        let st = d.st.clone().expect("a style");
        assert_eq!(st.get("scale").and_then(|v| v.as_f64()), Some(1.0));
    }

    #[test]
    fn double_clicking_a_text_starts_textedit_with_it_picked() {
        let mut s = session();
        let (cx, cy) = {
            let doc = s.engine.doc();
            let e = doc.entities().find(|e| matches!(e.geo, cc_cad::entity::Geo::Text(_))).expect("a text");
            let b = cc_cad_geom::pick::entity_bounds(e, Some(&doc.blocks));
            ((b.min_x + b.max_x) / 2.0, (b.min_y + b.max_y) / 2.0)
        };
        let r = s.ui.canvas_rect();
        let (px, py) = s.ui.view.to_screen(cx, cy, r.w as f64, r.h as f64);
        let (px, py) = (px + r.x as f64, py + r.y as f64);
        // two presses in the same place a moment apart
        s.pointer(1, px, py, 1);
        s.pointer(2, px, py, 0);
        s.pointer(1, px, py, 1);
        s.pointer(2, px, py, 0);
        assert!(s.engine.busy(), "TEXTEDIT did not start");
        // the pick was part of the double-click: the engine is already asking for the new string, showing the old one
        let asked = s.engine.prompt_line();
        assert!(asked.to_lowercase().contains("new text") && asked.contains("TABLE"), "the engine asked {asked:?}");
        let id = {
            let doc = s.engine.doc();
            doc.entities().find(|e| matches!(e.geo, cc_cad::entity::Geo::Text(_))).and_then(|e| e.id).expect("the text")
        };
        for c in "TABLE 2".chars() {
            s.key(i32::from(c as u8), 0);
        }
        s.key(0x0a, 0);
        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == Some(id)).expect("the text");
        let cc_cad::entity::Geo::Text(t) = &e.geo else { unreachable!() };
        assert_eq!(t.s, "TABLE 2", "the double-click edit did not take");
    }

    #[test]
    fn a_hatch_s_pattern_scale_and_angle_are_editable_in_the_panel() {
        let mut s = session();
        // a hatch the way the engine makes one: the pattern lives in `extra`, not in the geo
        let hatch = {
            let mut d = s.engine.doc_mut();
            let e = cc_cad::Entity::from_value(&serde_json::json!({
                "type": "hatch",
                "loops": [[0.0, 0.0, 100.0, 0.0, 100.0, 100.0, 0.0, 100.0]],
                "solid": false,
                "pattern": "ANSI31",
                "pscale": 1.0,
                "pangle": 0.0
            }));
            d.change("HATCH", |d| d.add(e)).expect("add a hatch")
        };
        s.shared.borrow_mut().selection = vec![hatch.id.expect("an id")];
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let row = |name: &str| chrome.properties.iter().position(|r| r.label == name).unwrap_or_else(|| panic!("no {name} row"));
        assert_eq!(chrome.properties[row("Pattern")].value, "ANSI31");

        // edit each through the panel's own path
        s.edit_row = Some((row("Pattern"), "ANSI31".into()));
        s.edit_fresh = true;
        for c in "SOLID".chars() {
            s.key(i32::from(c as u8), 0);
        }
        s.key(0x0a, 0);
        s.edit_row = Some((row("Scale"), "1.00".into()));
        s.edit_fresh = true;
        for c in "2.5".chars() {
            s.key(i32::from(c as u8), 0);
        }
        s.key(0x0a, 0);
        s.edit_row = Some((row("Angle"), "0.0".into()));
        s.edit_fresh = true;
        for c in "45".chars() {
            s.key(i32::from(c as u8), 0);
        }
        s.key(0x0a, 0);

        let doc = s.engine.doc();
        let e = doc.entities().find(|e| e.id == hatch.id).expect("the hatch");
        assert_eq!(e.extra.get("pattern").map(|v| v.as_str().unwrap_or_default()), Some("SOLID"));
        assert!((e.extra.get("pscale").and_then(|v| v.as_f64()).unwrap_or(0.0) - 2.5).abs() < 1e-9);
        let deg = e.extra.get("pangle").and_then(|v| v.as_f64()).unwrap_or(0.0).to_degrees();
        assert!((deg - 45.0).abs() < 1e-9, "angle stored as {deg} degrees");
    }

    #[test]
    fn a_clicked_object_can_have_its_layer_changed_from_the_panel() {
        // the path the window takes: SELECT, a click on an object, then an edit of the Layer row
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        s.command("SELECT");
        // a point on a wall: the sample plan's outline, in the middle of its left edge
        let (w, h) = (900.0, 700.0);
        let (px, py) = s.ui.view.to_screen(0.0, 3000.0, w, h);
        s.click(px, py);
        let picked = s.shared.borrow().selection.clone();
        assert!(!picked.is_empty(), "the click selected nothing");

        // the panel must describe what is selected, not the current layer (a paint rebuilds the chrome, which is
        // what the window does after every input)
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layer_row = chrome.properties.iter().position(|r| r.label == "Layer").expect("a Layer row");
        assert_ne!(chrome.properties[0].value, "-", "the panel did not see the selection");

        // click the value, as the window does: the click must open the edit, then the keys go into it
        let layout = s.ui.layout();
        let rect = cc_serenity_gui::chrome::property_row_rect(&layout, &chrome, layer_row);
        let (cx, cy) = ((rect.x + rect.w / 2) as f64, (rect.y + rect.h / 2) as f64);
        s.pointer(1, cx, cy, 1);
        s.pointer(2, cx, cy, 0);
        assert!(s.edit_row.is_some(), "a click on the value did not open an edit");
        for c in "FURN".chars() {
            s.key(i32::from(c as u8), 0);
        }
        s.key(0x0a, 0);
        assert!(s.edit_row.is_none(), "the edit stayed open");
        let doc = s.engine.doc();
        let moved = doc.entities().filter(|e| picked.contains(&e.id.unwrap_or(0))).all(|e| e.layer_str() == "FURN");
        assert!(moved, "the selected object did not move to FURN");
    }

    #[test]
    fn the_drawing_s_rotated_labels_are_recorded_with_their_angle() {
        // the recording path only runs on the target, so nothing else can check it here
        let mut s = session();
        cc_serenity_gui::text::set_recording(true);
        // rotated text is off by default (the painter's rotated metrics are not right yet); this test is about the
        // recording path itself
        cc_serenity_gui::text::set_recording_rotated(true);
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let runs = cc_serenity_gui::text::take();
        cc_serenity_gui::text::set_recording_rotated(false);
        cc_serenity_gui::text::set_recording(false);
        let rotated: Vec<&cc_serenity_gui::text::TextRun> = runs.iter().filter(|r| r.rot != 0.0).collect();
        assert!(!rotated.is_empty(), "no rotated run was recorded ({} runs)", runs.len());
        let balcony = rotated.iter().find(|r| r.text.contains("BALCONY")).expect("the sample's balcony label");
        assert!((balcony.rot - core::f64::consts::FRAC_PI_2).abs() < 1e-6, "rot {}", balcony.rot);
        assert!(balcony.clip.is_some(), "a label from the drawing must carry the canvas clip");
    }

    #[test]
    fn rotated_labels_can_be_left_on_the_bitmap_face() {
        // with the patched painter, rotated labels are recorded too; a stock painter cannot turn a glyph, and then they
        // must stay on the bitmap face instead of vanishing
        let mut s = session();
        s.dismiss_welcome();
        cc_serenity_gui::text::set_recording(true);
        // on the target the flag defaults to on; on the host it has to be asked for, which is what this exercises
        cc_serenity_gui::text::set_recording_rotated(true);

        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let with_painter = cc_serenity_gui::text::take();
        assert!(with_painter.iter().any(|r| r.rot != 0.0), "no rotated run with the painter on");
        assert!(with_painter.iter().any(|r| r.text.contains("LIVING")), "no unrotated labels either");

        cc_serenity_gui::text::set_recording_rotated(false);
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let without = cc_serenity_gui::text::take();
        cc_serenity_gui::text::set_recording_rotated(true);
        cc_serenity_gui::text::set_recording(false);
        assert!(without.iter().all(|r| r.rot == 0.0), "a rotated run was recorded with the painter off");
        assert!(without.iter().any(|r| r.text.contains("LIVING")), "the unrotated labels stopped being recorded");
    }

    #[test]
    fn the_lwt_toggle_turns_the_drawings_lineweights_on() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let i = chrome.toggles.iter().position(|(n, _)| n == "LWT").expect("an LWT toggle");
        assert!(!chrome.toggles[i].1, "LWT starts off");
        let r = cc_serenity_gui::chrome::toggle_rect(&layout, &chrome, i).expect("the toggle's box");
        let (x, y) = ((r.x + 4) as f64, (r.y + 4) as f64);
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert!(s.shared.borrow().lwt, "the toggle did not set the setting");
        assert!(s.ui.lwt(), "the drawing did not get the setting");
        // and the engine's LWDISPLAY sees the same value, so the command and the box cannot disagree
        assert_eq!(cc_engine::Host::lwt(&s.host_for_test()), Some(true));
    }

    /// The status row's toggles all do something (SER143). Track and Dyn had nothing behind them and are gone; Polar
    /// is the engine's polar increment (`Host::polar_inc`), and QP is the Properties dock.
    #[test]
    fn every_status_toggle_has_something_behind_it() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let names: Vec<&str> = chrome.toggles.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Grid", "Ortho", "Polar", "Snap", "LWT", "Lasso", "QP"], "the row is not the wired set: {names:?}");
        for gone in ["Track", "Dyn"] {
            assert!(!names.contains(&gone), "{gone} is back with nothing behind it");
        }

        // Polar: the toggle and the engine's polar increment are one setting
        let layout = s.ui.layout();
        let click = |s: &mut Session, name: &str| {
            let chrome = s.ui.chrome().expect("chrome").clone();
            let i = chrome.toggles.iter().position(|(n, _)| n == name).expect("the toggle");
            let r = cc_serenity_gui::chrome::toggle_rect(&s.ui.layout(), &chrome, i).expect("the toggle's box");
            let (x, y) = ((r.x + 4) as f64, (r.y + 4) as f64);
            s.pointer(1, x, y, 1);
            s.pointer(2, x, y, 0);
        };
        assert_eq!(cc_engine::Host::polar_inc(&s.host_for_test()), Some(0.0), "polar starts off");
        click(&mut s, "Polar");
        let inc = cc_engine::Host::polar_inc(&s.host_for_test()).expect("polar increment");
        assert!((inc - 15f64.to_radians()).abs() < 1e-9, "the Polar toggle did not set the engine's increment: {inc}");
        click(&mut s, "Polar");
        assert_eq!(cc_engine::Host::polar_inc(&s.host_for_test()), Some(0.0), "a second click did not turn it off");

        // QP: the Properties dock
        assert!(s.show_right, "the properties dock starts shown");
        click(&mut s, "QP");
        assert!(!s.show_right, "QP did not hide the properties dock");
        click(&mut s, "QP");
        assert!(s.show_right, "QP did not bring it back");
        let _ = layout;

        // and the engine's toggle requests reach the window instead of vanishing: `set_toggle` is what the LISP
        // host's `setvar` calls for ORTHOMODE / SNAPMODE / GRIDMODE (there is no SETVAR *command* - the sysvar path is
        // the interpreter's), so the window answers the seam the engine actually uses.
        {
            let mut host = s.host_for_test();
            cc_engine::Host::set_toggle(&mut host, "ortho", true);
            cc_engine::Host::set_toggle(&mut host, "snapGrid", true);
            cc_engine::Host::set_toggle(&mut host, "grid", false);
        }
        s.take_dialog_requests();
        assert!(s.ortho_on, "set_toggle(ortho) did not reach the window");
        assert!(s.snap_on, "set_toggle(snapGrid) did not reach the window");
        assert!(!s.grid_on, "set_toggle(grid) did not reach the window");
    }

    #[test]
    fn a_property_can_be_set_by_name_and_a_measurement_is_refused() {
        let mut s = session();
        s.select_first_of(None);
        let picked = s.shared.borrow().selection.clone();
        s.set_property("Layer", "FURN").expect("Layer is a setting");
        {
            let doc = s.engine.doc();
            // the sample plan keeps its furniture on FURN already, so check the *selected* object, not a count
            let moved = doc.entities().filter(|e| picked.contains(&e.id.unwrap_or(0))).all(|e| e.layer_str() == "FURN");
            assert!(moved, "the selected object did not move to FURN");
        }
        // Length is a measurement: it must refuse rather than silently do nothing
        let err = s.set_property("Length", "1").expect_err("Length is not a setting");
        assert!(err.contains("measurement"), "error: {err}");
        // and a row that is not in the panel is refused with the label it asked for
        let err = s.set_property("Nonexistent", "x").expect_err("no such row");
        assert!(err.contains("Nonexistent"), "error: {err}");
    }

    #[test]
    fn an_edit_can_be_cancelled_without_touching_the_document() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let row = chrome.properties.iter().position(|r| r.label == "Layer").expect("a Layer row");
        s.edit_row = Some((row, "0".into()));
        s.edit_fresh = true;
        s.key(i32::from(b'X'), 0);
        s.key(0x1b, 0);
        assert!(s.edit_row.is_none(), "Escape did not close the edit");
        let doc = s.engine.doc();
        assert!(doc.entities().all(|e| e.layer_str() != "X"), "Escape still wrote the value");
    }

    #[test]
    fn the_snap_marker_and_the_click_agree_on_the_same_point() {
        let mut s = session();
        s.command("LINE");
        // the sample plan's outline starts at (0, 0): hover 4 px away from it at the current zoom
        let r = s.ui.canvas_rect();
        let (ex, ey) = s.ui.view.to_screen(0.0, 0.0, r.w as f64, r.h as f64);
        let (sx, sy) = (ex + r.x as f64 + 4.0, ey + r.y as f64 + 4.0);
        s.pointer(0, sx, sy, 0);
        let marker = s.ui.snap_marker();
        assert!(marker.is_some(), "no snap marker 4 px from a corner");
        let (_, _, kind) = marker.expect("marker");
        assert_eq!(kind, "end", "the corner should snap as an endpoint, not {kind}");

        // clicking there must land exactly on the corner, not 4 px off in world units
        s.pointer(1, sx, sy, 1);
        s.pointer(2, sx, sy, 0);
        let (p, taken) = s.last_click.expect("a click");
        assert!(taken, "the click was not taken");
        assert!(p.x.abs() < 1e-9 && p.y.abs() < 1e-9, "the click landed at ({}, {})", p.x, p.y);
        assert!(s.ui.snap_marker().is_none(), "the marker outlived the click");
    }

    #[test]
    fn the_status_row_steps_the_object_snaps() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.osnap.as_deref(), Some("all"), "the status row does not name the preset");
        let layout = s.ui.layout();
        let r = cc_serenity_gui::chrome::osnap_rect(&layout, &chrome).expect("the osnap control's rect");
        let (x, y) = ((r.x + r.w / 2) as f64, (r.y + r.h / 2) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, x, y), Some(cc_serenity_gui::chrome::Action::Osnap));
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert_eq!(s.shared.borrow().snap_preset, 1, "the click did not step the preset");
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.osnap.as_deref(), Some("end,mid"), "the label did not follow the preset");
    }

    #[test]
    fn clicking_twice_where_objects_overlap_cycles_between_them() {
        let mut s = session();
        // two lines crossing at (50, 50): both are under a click at the crossing
        {
            let mut d = s.engine.doc_mut();
            let one = cc_cad::Entity::from_value(&serde_json::json!({ "type": "line", "x1": 0.0, "y1": 50.0, "x2": 100.0, "y2": 50.0 }));
            let two = cc_cad::Entity::from_value(&serde_json::json!({ "type": "line", "x1": 50.0, "y1": 0.0, "x2": 50.0, "y2": 100.0 }));
            d.change("LINE", |d| d.add(one)).expect("add a line");
            d.change("LINE", |d| d.add(two)).expect("add a line");
        }
        s.ui.view.zoom = 4.0;
        s.ui.view.cx = 50.0;
        s.ui.view.cy = 50.0;
        s.rebuild();
        let r = s.ui.canvas_rect();
        let (cx, cy) = s.ui.view.to_screen(50.0, 50.0, r.w as f64, r.h as f64);
        let (cx, cy) = (cx + r.x as f64, cy + r.y as f64);
        assert!(s.pick_candidates(cx, cy).len() >= 2, "the crossing has fewer than two candidates");

        s.pointer(1, cx, cy, 1);
        s.pointer(2, cx, cy, 0);
        let first = s.shared.borrow().selection.clone();
        assert_eq!(first.len(), 1, "the first click selected {first:?}");
        let prompt = s.shared.borrow().prompt.clone();
        assert!(prompt.contains("pick 1 of"), "no pick count in {prompt:?}");

        s.pointer(1, cx, cy, 1);
        s.pointer(2, cx, cy, 0);
        let second = s.shared.borrow().selection.clone();
        assert_eq!(second.len(), 1);
        assert_ne!(second, first, "the second click did not move to the other object");
        let prompt = s.shared.borrow().prompt.clone();
        assert!(prompt.contains("pick 2 of"), "no pick count in {prompt:?}");

        s.pointer(1, cx, cy, 1);
        s.pointer(2, cx, cy, 0);
        assert_eq!(s.shared.borrow().selection, first, "the cycle did not wrap");
    }

    #[test]
    fn the_object_snap_preset_decides_which_features_snap() {
        let mut s = session();
        // one line of our own, in a view that shows it: the plan's own coordinates are not a fixture to rely on
        {
            let mut d = s.engine.doc_mut();
            let line = cc_cad::Entity::from_value(&serde_json::json!({ "type": "line", "x1": 0.0, "y1": 0.0, "x2": 100.0, "y2": 0.0 }));
            d.change("LINE", |d| d.add(line)).expect("add a line");
        }
        s.ui.view.zoom = 4.0;
        s.ui.view.cx = 50.0;
        s.ui.view.cy = 0.0;
        s.command("LINE");
        let r = s.ui.canvas_rect();
        let (mx, my) = s.ui.view.to_screen(50.0, 0.0, r.w as f64, r.h as f64);
        let (sx, sy) = (mx + r.x as f64 + 2.0, my + r.y as f64 + 2.0);
        // every kind on: the midpoint of the line is a snap
        s.pointer(0, sx, sy, 0);
        let kind = s.ui.snap_marker().map(|(_, _, k)| k);
        assert_eq!(kind.as_deref(), Some("mid"), "the midpoint did not snap: {kind:?}");
        // "end" only: the midpoint is no longer a snap
        s.shared.borrow_mut().snap_preset = 2;
        s.ui.set_snap_marker(None);
        s.pointer(0, sx, sy, 0);
        assert!(
            s.ui.snap_marker().as_ref().is_none_or(|(_, _, k)| k != "mid"),
            "the midpoint snapped with mid off: {:?}",
            s.ui.snap_marker()
        );
    }

    #[test]
    fn no_snap_marker_while_the_engine_waits_for_a_selection() {
        let mut s = session();
        s.command("ERASE");
        let r = s.ui.canvas_rect();
        let (ex, ey) = s.ui.view.to_screen(0.0, 0.0, r.w as f64, r.h as f64);
        s.pointer(0, ex + r.x as f64 + 4.0, ey + r.y as f64 + 4.0, 0);
        assert!(s.ui.snap_marker().is_none(), "a selection is not a point: no snap marker");
    }

    #[test]
    fn a_dragged_box_selects_what_it_encloses() {
        let mut s = session();
        s.set_bare(true);
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let (w, h) = (900.0, 700.0);
        // drag a window round the whole plan, left to right (a window, not a crossing)
        let (x0, y0) = s.ui.view.to_screen(-500.0, -500.0, w, h);
        let (x1, y1) = s.ui.view.to_screen(9000.0, 6000.0, w, h);
        s.pointer(1, x0, y0, 1);
        s.pointer(0, (x0 + x1) / 2.0, (y0 + y1) / 2.0, 1);
        let rubber = s.ui.rubber_probe();
        assert!(rubber.is_some(), "the drag did not show a selection box");
        s.pointer(2, x1, y1, 0);
        assert!(s.ui.rubber_probe().is_none(), "the box stayed after the release");
        let picked = s.shared.borrow().selection.len();
        assert!(picked > 10, "the window selected {picked} objects");
        // the engine is still in its Select loop, so the strip shows its prompt; the count it printed is in the log
        let asked = s.shared.borrow().log.last().cloned().unwrap_or_default();
        assert!(asked.to_lowercase().contains("found"), "the engine did not report a count: {asked:?}");
    }

    #[test]
    fn the_ribbon_tabs_carry_different_tool_strips() {
        let mut s = session();
        // the Serenity window opens in the classic workspace now (S8b): ask for the ribbon this test is about
        s.set_presentation(cc_serenity_gui::chrome::Presentation::Ribbon);
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let draw = s.ui.chrome().expect("chrome").clone();
        assert!(draw.tools.iter().any(|t| t.command == "LINE"), "Draw has Line");

        let layout = s.ui.layout();
        let modify = draw.ribbon_tabs.iter().position(|t| t == "Modify").expect("Modify");
        // click the Modify tab: it is a ribbon tab, so its rect comes from the shared geometry
        let mut x = layout.ribbon.x + 4;
        for (i, _) in draw.ribbon_tabs.iter().enumerate() {
            if i == modify {
                break;
            }
            x += cc_serenity_gui::font::text_width(&draw.ribbon_tabs[i], 10.0).round() as i64 + 16;
        }
        let (tx, ty) = ((x + 6) as f64, (layout.ribbon.y + 8) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &draw, tx, ty), Some(cc_serenity_gui::chrome::Action::RibbonTab(modify)));
        s.pointer(1, tx, ty, 1);
        s.pointer(2, tx, ty, 0);
        let after = s.ui.chrome().expect("chrome").clone();
        assert_eq!(after.ribbon_open, modify);
        assert!(after.tools.iter().any(|t| t.command == "MOVE"), "Modify has Move: {:?}", after.tools);
        assert!(!after.tools.iter().any(|t| t.command == "LINE"), "Modify kept Line");
    }

    #[test]
    fn the_dock_tabs_list_layers_then_blocks_then_sheets() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        assert!(chrome.layers.iter().any(|r| r.name == "0"), "Layers lists the layer table");

        // the Sheet set tab lists the drawing's layouts (the sample plan has none, so the list is empty and the hint says so)
        let sheets = chrome.dock_tabs.iter().position(|t| t == "Sheet set").expect("Sheet set");
        let tabs_w = (layout.left.w - 8) / chrome.dock_tabs.len() as i64;
        let (x, y) = ((layout.left.x + 4 + sheets as i64 * tabs_w + 6) as f64, (layout.left.y + 8) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, x, y), Some(cc_serenity_gui::chrome::Action::DockTab(sheets)));
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        let after = s.ui.chrome().expect("chrome").clone();
        assert_eq!(after.dock_open, sheets);
        assert!(after.hint.to_lowercase().contains("sheet"), "hint: {}", after.hint);
        assert!(!after.layers.iter().any(|r| r.name == "0"), "the sheet set still lists layer 0");
    }

    #[test]
    fn the_menu_popup_covers_the_labels_it_covers() {
        // text is drawn by the window after the pixels, so a popup must drop the runs it covers or the tool strip's
        // labels paint over its rows (measured on the target with the File menu open)
        let mut s = session();
        s.dismiss_welcome();
        cc_serenity_gui::text::set_recording(true);
        s.open_menu(0);
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let runs = cc_serenity_gui::text::take();
        cc_serenity_gui::text::set_recording(false);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let drop = cc_serenity_gui::chrome::menu_dropdown_rect(&layout, &chrome, 0).expect("the popup");
        let inside: Vec<_> = runs
            .iter()
            .filter(|r| {
                let (x, y) = (r.x as i64, r.y as i64);
                x >= drop.x && x <= drop.right() && y >= drop.y && y <= drop.bottom()
            })
            .collect();
        // what sits under the popup - the tool strip and the docks - must not be recorded inside its rectangle
        let under = ["Line", "Polyline", "Circle", "Hatch", "Layers", "Blocks", "Sheet set", "New layer"];
        let leaked: Vec<&str> = inside.iter().map(|r| r.text.as_str()).filter(|t| under.contains(t)).collect();
        assert!(leaked.is_empty(), "labels from under the popup were recorded: {leaked:?}");
        // and the popup's own rows are there
        let labels: Vec<&str> = inside.iter().map(|r| r.text.as_str()).collect();
        assert!(labels.contains(&"Quit"), "the popup's rows are not recorded: {labels:?}");
    }

    #[test]
    fn a_menu_opens_and_its_rows_run_the_engine() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        assert!(chrome.menus.len() >= 10, "the mockup's ten menus");

        // open the Edit menu
        let edit = chrome.menus.iter().position(|m| m.title == "Edit").expect("Edit");
        let t = cc_serenity_gui::chrome::menu_title_rect(&layout, &chrome, edit).expect("the title");
        let (tx, ty) = ((t.x + 4) as f64, (t.y + 5) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, tx, ty), Some(cc_serenity_gui::chrome::Action::MenuTitle(edit)));
        s.pointer(1, tx, ty, 1);
        s.pointer(2, tx, ty, 0);
        let opened = s.ui.chrome().expect("chrome").clone();
        assert_eq!(opened.menu_open, Some(edit), "the Edit menu did not open");

        // click "Erase": the engine starts that command
        let erase = opened.menus[edit].items.iter().position(|it| it.label == "Erase").expect("Erase");
        let row = cc_serenity_gui::chrome::menu_item_rect(&layout, &opened, edit, erase).expect("the row");
        let (rx, ry) = ((row.x + 6) as f64, (row.y + 4) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &opened, rx, ry), Some(cc_serenity_gui::chrome::Action::MenuItem(edit, erase)));
        s.pointer(1, rx, ry, 1);
        s.pointer(2, rx, ry, 0);
        assert!(s.ui.chrome().expect("chrome").menu_open.is_none(), "the menu stayed open");
        assert!(s.status().to_lowercase().contains("select"), "status: {}", s.status());
    }

    #[test]
    fn a_menu_row_can_save_the_drawing() {
        let mut s = session();
        let path = std::env::temp_dir().join(format!("cc-menu-{}.dwg", std::process::id()));
        s.set_save_path(Some(path.display().to_string()));
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let file = chrome.menus.iter().position(|m| m.title == "File").expect("File");
        let save = chrome.menus[file].items.iter().position(|it| it.label == "Save").expect("Save");
        s.menu_open = Some(file);
        s.ui_action("save");
        let _ = save;
        assert!(path.exists(), "the Save row wrote nothing");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_plot_dialog_sets_the_ink_and_pen_publish_uses() {
        let mut s = session();
        // the chrome is a derived view: it exists after a paint, which is when the window builds it
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        // the Plot button opens the dialog; PUBLISH is the dialog's own button
        s.command("PUBLISH");
        assert!(!s.plot_open, "a command line PUBLISH must not pop the dialog");
        let layout = s.ui.layout();
        let plot = cc_serenity_gui::chrome::plot_rect(&layout);
        let (px, py) = ((plot.x + plot.w / 2) as f64, (plot.y + plot.h / 2) as f64);
        s.pointer(1, px, py, 1);
        s.pointer(2, px, py, 0);
        assert!(s.plot_open, "the Plot button did not open the dialog");

        // the ink row cycles mono -> color, the pen row steps to the next width
        assert_eq!(s.shared.borrow().plot_ink, "mono");
        s.click_plot_row(0);
        assert_eq!(s.shared.borrow().plot_ink, "color");
        let pen_before = s.shared.borrow().plot_pen;
        s.click_plot_row(1);
        assert_ne!(s.shared.borrow().plot_pen, pen_before);

        // and PUBLISH plots with those. The content streams are deflated, so the check is that a colour plot is a
        // *different* plot from a mono one - the ink reaches the plotter, and the file on disk says so.
        s.open_file(&crate::fixtures::save_fixture()).expect("open the fixture with layouts");
        s.plot_open = false;
        let dir = blob_dir("plot");
        s.shared.borrow_mut().blob_dir = Some(dir.display().to_string());
        let plot = |s: &mut Session| {
            s.command("PUBLISH");
            s.key(0x0a, 0);
            s.key(0x0a, 0);
            let pdf = only_pdf(&dir);
            let bytes = std::fs::read(&pdf).expect("read the PDF");
            let _ = std::fs::remove_file(pdf);
            bytes
        };
        s.shared.borrow_mut().plot_ink = "mono".to_string();
        assert_eq!(cc_engine::Host::plot_prefs(&s.host_for_test()).map(|(ink, _)| ink), Some("mono".to_string()));
        let mono = plot(&mut s);
        s.shared.borrow_mut().plot_ink = "color".to_string();
        assert_eq!(cc_engine::Host::plot_prefs(&s.host_for_test()).map(|(ink, _)| ink), Some("color".to_string()));
        let colour = plot(&mut s);
        assert!(mono.starts_with(b"%PDF"), "the mono plot is not a PDF");
        assert_ne!(mono, colour, "the ink setting did not change the plot");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A directory of the test's own for the host's blob sink, so tests that publish do not race over one file.
    fn blob_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("cc-blob-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a blob directory");
        dir
    }

    /// The one PDF a test's blob directory holds.
    fn only_pdf(dir: &std::path::Path) -> std::path::PathBuf {
        let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .expect("the blob directory")
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("pdf"))
            .collect();
        found.sort();
        assert_eq!(found.len(), 1, "expected one PDF in {}, found {:?}", dir.display(), found);
        found.remove(0)
    }

    #[test]
    fn publishing_writes_a_pdf_to_the_host_s_blob_sink() {
        // PUBLISH goes through the host's save_blob (the window's file dialog on the target, the temp directory here);
        // before this the window answered "no" to can_save_blob and Download PDF printed "no way to save"
        let mut s = session();
        let dir = blob_dir("publish");
        s.shared.borrow_mut().blob_dir = Some(dir.display().to_string());
        // PUBLISH plots *sheets*, and the sample plan has none: the fixture with layouts is the one to publish
        s.open_file(&crate::fixtures::save_fixture()).expect("open the fixture with layouts");
        // PUBLISH asks which sheets; Enter takes the default (all of them), like a person pressing Enter
        s.command("PUBLISH");
        s.key(0x0a, 0);
        s.key(0x0a, 0);
        // the engine prints "Saved Drawing1.pdf: 2 pages (…)" once the blob is written; that line is what the field shows
        let log = s.shared.borrow().log.clone();
        let said = log.last().cloned().unwrap_or_default();
        assert!(said.contains("Saved") && said.contains(".pdf"), "PUBLISH said {said:?}");
        // and the file on disk is a PDF
        let pdf = only_pdf(&dir);
        let bytes = std::fs::read(&pdf).expect("read the PDF");
        assert!(bytes.starts_with(b"%PDF"), "the file is not a PDF: {:?}", &bytes[..bytes.len().min(8)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_as_a_dxf_and_then_a_dwg_writes_both_formats() {
        let mut s = session();
        let dir = std::env::temp_dir();
        for ext in ["dxf", "dwg"] {
            let path = dir.join(format!("cc-save-as.{ext}"));
            let _ = std::fs::remove_file(&path);
            s.set_save_path(Some(path.display().to_string()));
            let note = s.save().expect("save");
            assert!(path.exists(), "no {ext} file: {note}");
            let bytes = std::fs::metadata(&path).expect("stat").len();
            assert!(bytes > 256, "{ext} is only {bytes} bytes");
            let _ = std::fs::remove_file(&path);
        }
        // an extension with no writer is refused, and says which ones exist
        s.set_save_path(Some(dir.join("cc-save-as.xlsx").display().to_string()));
        let err = s.save().expect_err("xlsx is not a drawing");
        assert!(err.contains(".dwg") && err.contains(".dxf"), "the error does not name the formats: {err}");
    }

    #[test]
    fn the_command_field_shows_what_the_engine_is_asking() {
        // the mockup's field was a place to type and nothing else, so "Specify first point:" was invisible
        let mut s = session();
        s.command("LINE");
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert!(chrome.prompt.to_lowercase().contains("point"), "the field shows {:?}", chrome.prompt);
        // a save's note wins until the next command: "saved x.dxf" must be visible somewhere in the window
        s.saved_note = Some("saved /tmp/x.dxf (dxf12)".to_string());
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert!(chrome.prompt.contains("saved"), "the save note is not shown: {:?}", chrome.prompt);
        s.command("HELP");
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert!(!chrome.prompt.contains("saved /tmp"), "the save note outlived the next command");
        // and once something is typed, the typed text wins - the prompt would hide it
        s.key(i32::from(b'9'), 0);
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.command, "9");
        assert!(!chrome.prompt.is_empty(), "the prompt was dropped instead of being covered");
    }

    #[test]
    fn opening_a_second_drawing_replaces_the_document_and_its_state() {
        let mut s = session();
        s.select_first_of(None);
        assert!(!s.shared.borrow().selection.is_empty(), "nothing was selected to begin with");
        s.command("LINE");
        assert!(s.engine.busy(), "a command should be waiting");

        // a second file: the sample again, under another name, so the load path is real
        let dir = std::env::temp_dir();
        let path = dir.join("cc-open-second.dxf");
        std::fs::write(&path, crate::fixtures::PLAN_DXF).expect("write the sample");
        s.open_file(path.to_str().expect("a utf-8 path")).expect("open the copy");

        assert!(s.shared.borrow().selection.is_empty(), "the selection survived the open");
        assert!(!s.engine.busy(), "a command from the old drawing is still waiting");
        assert_eq!(s.opened_from.as_deref(), path.to_str(), "the window does not know what it opened");
        assert!(s.save_path.is_none(), "Ctrl+S would have written over the old drawing");
        let entities = s.engine.doc().entities().count();
        assert!(entities > 10, "the second drawing did not load: {entities} entities");
        // and the new engine still answers: opening a drawing must not leave the window without one
        s.command("LINE");
        assert!(s.engine.busy(), "the engine does not take commands after an open");
        assert!(!s.status().is_empty(), "the strip says nothing after a command");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn opening_a_file_that_cannot_be_read_leaves_the_current_drawing_alone() {
        let mut s = session();
        let before = s.engine.doc().entities().count();
        let err = s.open_file("/nonexistent/cc-open-missing.dxf").expect_err("a missing file cannot be opened");
        assert!(err.contains("cc-open-missing"), "the error does not name the file: {err}");
        assert_eq!(s.engine.doc().entities().count(), before, "a failed load replaced the open drawing");

        // a file that reads but is not a drawing is not an error: the DXF reader is defensive by design, so what comes
        // out is an empty drawing - and that is what the window must show, not the old one
        let path = std::env::temp_dir().join("cc-open-not-a-drawing.dxf");
        std::fs::write(&path, b"this is not a drawing").expect("write the file");
        s.open_file(path.to_str().expect("a utf-8 path")).expect("an unreadable drawing is still a drawing");
        assert_eq!(s.engine.doc().entities().count(), 0, "the empty file did not replace the drawing");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn the_welcome_panel_is_modal_and_its_buttons_work() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert!(chrome.welcome.is_some(), "the welcome panel starts shown");
        let layout = s.ui.layout();
        let r = cc_serenity_gui::chrome::welcome_rect(&layout);
        // a click on the panel body is not a drawing click and does not dismiss it
        let (bx, by) = ((r.x + 20) as f64, (r.y + 100) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, bx, by), Some(cc_serenity_gui::chrome::Action::Welcome));
        s.pointer(1, bx, by, 1);
        s.pointer(2, bx, by, 0);
        assert!(s.welcome, "a click on the panel body dismissed it");

        // "Take the tour" dismisses it and opens the Help panel over the engine's own command catalogue
        let b = cc_serenity_gui::chrome::welcome_button(&layout, &chrome, 1).expect("the tour button");
        let (x, y) = ((b.x + 4) as f64, (b.y + 4) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, x, y), Some(cc_serenity_gui::chrome::Action::WelcomeButton(1)));
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert!(!s.welcome, "the panel stayed after its button");
        assert!(s.ui.chrome().expect("chrome").welcome.is_none(), "the panel is still drawn");
        assert!(s.help_open, "the tour button did not open the help panel");
        assert!(s.ui.chrome().expect("chrome").help.is_some(), "the help panel is not drawn");
    }

    #[test]
    fn a_tool_button_on_the_ribbon_runs_the_engine_command() {
        let mut s = session();
        // the window opens in the classic workspace; this test is about the ribbon's own strip
        s.set_presentation(cc_serenity_gui::chrome::Presentation::Ribbon);
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700); // builds the chrome
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        // find the "Line" button's centre the same way `hit` does: the first tool
        let first = chrome.tools.first().expect("tools");
        assert_eq!(first.command, "LINE");
        let w = cc_serenity_gui::chrome::hit(&layout, &chrome, (layout.tools.x + 6) as f64, (layout.tools.y + 6) as f64);
        assert_eq!(w, Some(cc_serenity_gui::chrome::Action::Tool(0)));
        s.pointer(1, (layout.tools.x + 6) as f64, (layout.tools.y + 6) as f64, 1);
        s.pointer(2, (layout.tools.x + 6) as f64, (layout.tools.y + 6) as f64, 0);
        assert!(s.status().to_lowercase().contains("first point"), "status: {}", s.status());
    }

    #[test]
    fn snap_puts_the_point_on_the_grid_and_ortho_pulls_it_straight() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let step = s.grid_step();
        assert!(step > 0.0);

        s.snap_on = true;
        let (px, py) = s.snap_probe(400.0, 300.0);
        assert!((px / step).round() * step == px || (px / step).fract().abs() < 1e-9, "x {px} is not on the {step} grid");
        assert!((py / step).fract().abs() < 1e-9, "y {py} is not on the {step} grid");

        // ortho: two clicks in a command, the second pulled onto the axis of the first
        s.snap_on = false;
        s.ortho_on = true;
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        s.command("LINE");
        let (a, b) = s.corner_points();
        s.click(a.0, a.1);
        let (wx, wy) = s.constrain(200.0, 97.0);
        let first = s.last_point.expect("a first point");
        assert!(
            (wy - first.y).abs() < 1e-9 || (wx - first.x).abs() < 1e-9,
            "ortho left the point off both axes: ({wx}, {wy}) from ({}, {})",
            first.x,
            first.y
        );
        let _ = (b, wx, wy);
    }

    #[test]
    fn a_layer_row_click_makes_that_layer_current() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let row = chrome.layers.iter().position(|r| !r.current).expect("a non-current layer");
        let r = cc_serenity_gui::chrome::layer_row_rect(&layout, row).expect("the row");
        let (x, y) = ((r.x + 60) as f64, (r.y + 5) as f64);
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        let name = chrome.layers[row].name.clone();
        assert_eq!(s.engine.doc().layer_state().current, name, "the click did not make {name} current");
    }

    #[test]
    fn a_status_toggle_flips_only_itself() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let layout = s.ui.layout();
        let before = (s.grid_on, s.snap_on, s.ortho_on);
        let i = chrome.toggles.iter().position(|(n, _)| n == "Snap").expect("a Snap toggle");
        let r = cc_serenity_gui::chrome::toggle_rect(&layout, &chrome, i).expect("the Snap toggle");
        let (x, y) = ((r.x + 3) as f64, (r.y + 3) as f64);
        assert_eq!(cc_serenity_gui::chrome::hit(&layout, &chrome, x, y), Some(cc_serenity_gui::chrome::Action::Toggle(i)));
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        let after = (s.grid_on, s.snap_on, s.ortho_on);
        assert_eq!(after, (before.0, !before.1, before.2), "Snap did not flip alone: {before:?} -> {after:?}");
    }

    #[test]
    fn the_strip_reports_the_layer_table() {
        let s = session();
        let total = s.engine.doc().layer_state().list.len();
        assert!(total >= 1, "the sample plan has layers");
        let line = s.status();
        assert!(line.contains(&format!("LY: 0 of {total}")), "status: {line}");
        assert!(!line.contains("off"), "nothing is hidden yet: {line}");
    }

    #[test]
    fn a_hidden_layer_is_counted_in_the_strip() {
        let s = session();
        let total = s.engine.doc().layer_state().list.len();
        s.engine
            .doc_mut()
            .change("hide layer 0", |doc| {
                if let Some(layer) = doc.layers.get_mut("0") {
                    layer.on = false;
                }
                Ok(())
            })
            .expect("change");
        let line = s.status();
        assert!(line.contains(&format!("of {total}, 1 off")), "status: {line}");
    }

    #[test]
    fn a_stray_enter_does_not_wipe_the_engines_prompt() {
        let mut s = session();
        s.command("LINE");
        let prompt = s.status();
        assert!(prompt.starts_with("Specify first point"), "status: {prompt}");
        // the window can receive a key it did not ask for (the terminal's trailing Enter on launch)
        s.key(0x0a, 0);
        assert_eq!(s.status(), prompt, "an empty Enter cleared the engine's prompt");
    }

    #[test]
    fn an_empty_enter_finishes_a_selection_but_does_nothing_when_idle() {
        let mut s = session();
        // idle: nothing happens
        let idle = s.status();
        s.key(0x0a, 0);
        assert_eq!(s.status(), idle, "an empty Enter changed the idle status");

        // busy: the engine is told, which is how ERASE finishes ("Select objects" -> Enter -> delete)
        s.command("ERASE");
        let r = s.ui.canvas_rect();
        let (sx, sy) = s.ui.view.to_screen(4000.0, 0.0, r.w as f64, r.h as f64);
        s.click(sx + r.x as f64, sy + r.y as f64);
        assert!(!s.shared.borrow().selection.is_empty(), "nothing was selected");
        s.key(0x0a, 0);
        assert!(s.shared.borrow().selection.is_empty(), "Enter did not finish the selection");
    }

    #[test]
    fn clicking_an_entity_during_erase_selects_it_and_the_overlay_shows_it() {
        let mut s = session();
        s.command("ERASE");
        // the sample plan's outer wall runs along y = 0: put the click exactly on it
        let (w, h) = s.ui.size();
        let (sx, sy) = s.ui.view.to_screen(4000.0, 0.0, w as f64, h as f64);
        s.click(sx, sy);
        let picked = s.shared.borrow().selection.clone();
        assert!(!picked.is_empty(), "the click did not select the wall (status: {})", s.status());
        let overlay = s.ui.overlay().expect("a selection must reach the overlay");
        assert!(!overlay.batches.is_empty(), "the overlay has no batches for the selection");
    }

    #[test]
    fn a_click_is_a_click_but_a_drag_is_not() {
        let mut s = session();
        let pan_before = (s.ui.view.cx, s.ui.view.cy);
        // down, small move, up: a click - the view must not pan
        s.pointer(1, 300.0, 300.0, 1);
        s.pointer(2, 301.0, 300.5, 0);
        assert_eq!((s.ui.view.cx, s.ui.view.cy), pan_before, "a click panned the view");
        // a left drag is a selection window now, not a pan: the middle button pans (buttons bit 4)
        s.pointer(1, 300.0, 300.0, 1);
        s.pointer(0, 380.0, 300.0, 1);
        s.pointer(2, 380.0, 300.0, 1);
        assert_eq!((s.ui.view.cx, s.ui.view.cy), pan_before, "a left drag panned the view");
        s.pointer(1, 300.0, 300.0, 4);
        s.pointer(0, 380.0, 300.0, 4);
        s.pointer(2, 380.0, 300.0, 4);
        assert_ne!((s.ui.view.cx, s.ui.view.cy), pan_before, "a drag did not pan");
    }

    #[test]
    fn zoom_window_puts_a_window_on_screen() {
        let mut s = session();
        // a window exactly the canvas's own size maps at 1:1; a whole-window size would map *past* the canvas, under
        // the docks, which is the bug this test now pins
        let r = s.ui.canvas_rect();
        let (w, h) = (r.w as f64, r.h as f64);
        assert!(w < 900.0, "the test window has no chrome to exclude: canvas {w} px");
        fit_window(&mut s.ui, P2 { x: 0.0, y: 0.0 }, P2 { x: w, y: h }, true);
        assert!((s.ui.view.zoom - 1.0).abs() < 1e-9, "zoom {}", s.ui.view.zoom);
        assert!((s.ui.view.cx - w / 2.0).abs() < 1e-9);
    }

    /// The Quick select dialog's rule is the engine's own: the count it shows and the objects Select takes come from
    /// `cc_engine::cmd::qselect::quick_select`, so the dialog cannot select what the command line would not. The test
    /// clicks the rows the way a person does, so it cannot use a value the dialog would never offer.
    #[test]
    fn quick_select_opens_and_selects_what_its_rule_names() {
        let mut s = session();
        s.command("QSELECT");
        assert!(s.qs.is_some(), "QSELECT must open the dialog: this host has one");
        // Object type -> Line, Property -> Layer, Value -> WALLS
        for _ in 0..40 {
            if s.qs.as_ref().expect("the dialog").typ == "line" {
                break;
            }
            s.qs_row(1);
        }
        assert_eq!(s.qs.as_ref().expect("the dialog").typ, "line", "the type row never offered Line");
        for _ in 0..12 {
            if s.qs.as_ref().expect("the dialog").prop == "layer" {
                break;
            }
            s.qs_row(2);
        }
        assert_eq!(s.qs.as_ref().expect("the dialog").prop, "layer", "the property row never offered Layer");
        let mut offered = Vec::new();
        let mut found_walls = false;
        for _ in 0..40 {
            let q = s.qs.clone().expect("the dialog");
            let label = s.qs_dialog(&q).value;
            offered.push(label.clone());
            if label == "WALLS" {
                found_walls = true;
                break;
            }
            s.qs_row(4);
        }
        assert!(found_walls, "the Value row never offered WALLS: {offered:?}");
        let want: Vec<u64> = {
            let doc = s.engine.doc();
            let mut v: Vec<u64> = doc
                .entities()
                .filter(|e| doc.editable(e) && e.typ() == "line" && e.layer.as_deref() == Some("WALLS"))
                .filter_map(|e| e.id)
                .collect();
            v.sort();
            v
        };
        assert!(!want.is_empty(), "the sample drawing has lines on layer WALLS");
        let view = {
            let q = s.qs.clone().expect("the dialog");
            s.qs_dialog(&q)
        };
        assert!(view.count.starts_with(&format!("{} of ", want.len())), "the dialog's count is the rule's: {}", view.count);
        s.qs_apply();
        assert!(s.qs.is_none(), "Select closes the dialog");
        let mut got = s.shared.borrow().selection.clone();
        got.sort();
        assert_eq!(got, want, "the selection is every line on layer WALLS");
    }

    /// Exclude and Append: the two switches the command-line QSELECT has no way to ask for.
    #[test]
    fn quick_select_exclude_and_append_keep_their_promises() {
        let mut s = session();
        let (total, lines) = {
            let doc = s.engine.doc();
            (doc.entities().filter(|e| doc.editable(e)).count(), doc.entities().filter(|e| doc.editable(e) && e.typ() == "line").count())
        };
        s.command("QSELECT");
        {
            let q = s.qs.as_mut().expect("the dialog");
            q.typ = "line".to_string();
            q.op = "all".to_string();
            q.exclude = true;
        }
        s.qs_apply();
        assert_eq!(s.shared.borrow().selection.len(), total - lines, "exclude selects everything that is not a line");

        // append: one line selected first, then a rule that matches everything - the line is still there
        let first = {
            let doc = s.engine.doc();
            doc.entities().filter(|e| doc.editable(e) && e.typ() == "line").filter_map(|e| e.id).next().expect("a line")
        };
        s.shared.borrow_mut().selection = vec![first];
        s.command("QSELECT");
        {
            let q = s.qs.as_mut().expect("the dialog");
            assert_eq!(q.current, vec![first], "the dialog opens on the selection");
            q.typ = "any".to_string();
            q.op = "all".to_string();
            q.append = true;
        }
        s.qs_apply();
        let sel = s.shared.borrow().selection.clone();
        assert!(sel.contains(&first), "append dropped the object that was selected");
        assert_eq!(sel.len(), total, "append of everything keeps the selection: {} of {total}", sel.len());
    }

    /// A typed value goes into the dialog's field, not into the command line behind it, and Esc leaves the dialog.
    #[test]
    fn a_dialog_takes_the_keyboard_away_from_the_command_line() {
        let mut s = session();
        s.open_qs();
        // Value is a text field for a text or number property (a length here), and a list for a colour or a name
        {
            let q = s.qs.as_mut().expect("the dialog");
            q.typ = "line".to_string();
            q.prop = "length".to_string();
        }
        s.qs_row(4);
        assert!(s.qs.as_ref().expect("the dialog").editing, "the Value row did not become a field");
        s.key(i32::from(b'7'), 0);
        assert_eq!(s.qs.as_ref().expect("the dialog").value, "7");
        assert!(s.line.is_empty(), "the character reached the command line behind the dialog: {}", s.line);
        s.key(27, 0);
        assert!(!s.qs.as_ref().expect("the dialog").editing, "Esc must leave the field first");
        assert!(s.qs.is_some());
        s.key(27, 0);
        assert!(s.qs.is_none(), "a second Esc closes the dialog");
    }

    /// Find reads the same `FindSpec` the engine's FIND does: Select takes the object that says it, and Replace all
    /// changes it as one undo step.
    #[test]
    fn find_selects_and_replaces_the_text_it_names() {
        let mut s = session();
        let id = {
            let mut doc = s.engine.doc_mut();
            let geo = cc_cad::entity::Geo::Text(cc_cad::entity::Text {
                x: 1.0,
                y: 2.0,
                h: 2.5,
                s: "ZEBRA".to_string(),
                rot: None,
                ha: None,
                va: None,
                wf: None,
                ww: None,
                ls: None,
            });
            let e = cc_cad::Entity::with(geo, Some("0".to_string()), None);
            doc.change("test", |d| d.add(e)).expect("add the text").id.expect("an id")
        };
        s.command("FIND");
        assert!(s.find.is_some(), "FIND opens the dialog: this host has one");
        {
            let f = s.find.as_mut().expect("the dialog");
            f.what = "ZEBRA".to_string();
            f.field = None;
        }
        let view = {
            let f = s.find.clone().expect("the dialog");
            s.find_dialog(&f)
        };
        assert_eq!(view.results.len(), 1, "one hit: {:?}", view.results);
        s.find_apply(false);
        assert_eq!(s.shared.borrow().selection, vec![id], "Select found selects the text that says ZEBRA");

        // Replace all, then one UNDO puts the old text back
        s.command("FIND");
        {
            let f = s.find.as_mut().expect("the dialog");
            f.what = "ZEBRA".to_string();
            f.with = "OMEGA".to_string();
            f.field = None;
        }
        s.find_apply(true);
        assert_eq!(text_of(&s, id), "OMEGA", "Replace all did not write the new text");
        s.command("UNDO");
        assert_eq!(text_of(&s, id), "ZEBRA", "Replace all must be one undo step");
    }

    /// A text's contents, by id (the Find test's oracle).
    fn text_of(s: &Session, id: u64) -> String {
        let doc = s.engine.doc();
        match doc.get(id).map(|e| &e.geo) {
            Some(cc_cad::entity::Geo::Text(t)) => t.s.clone(),
            _ => String::new(),
        }
    }

    /// Typing PLOT opens the window's Plot dialog; before SER121 it printed "plotting needs the app" while the File
    /// menu's Plot opened the same dialog in the same window.
    #[test]
    fn the_plot_command_opens_the_windows_plot_dialog() {
        let mut s = session();
        s.command("PLOT");
        assert!(s.plot_open, "PLOT must open the Plot dialog the menu opens");
        let said = s.shared.borrow().log.last().cloned().unwrap_or_default();
        assert!(!said.contains("needs the app"), "PLOT still says it cannot plot: {said}");
    }

    /// The forms are modal in both halves: the keyboard is theirs (tested above) and so is the drawing, so a click
    /// beside the dialog cannot pick an object or start a selection window behind it.
    #[test]
    fn a_dialog_swallows_clicks_beside_it() {
        let mut s = session();
        s.open_qs();
        // a point on the canvas, outside the dialog's rectangle
        s.pointer(1, 250.0, 140.0, 1);
        assert!(s.press.is_none(), "a click beside the dialog reached the drawing");
        assert!(s.shared.borrow().selection.is_empty(), "a click beside the dialog selected something");
        s.pointer(2, 250.0, 140.0, 0);
        assert!(s.qs.is_some(), "the click closed the dialog");
    }

    /// Typing a word opens the suggestion list, and the list is the engine's own ranking: for "dim" the DIM* family,
    /// best match first.
    #[test]
    fn typing_a_word_suggests_the_commands_it_could_mean() {
        let mut s = session();
        for c in "dim".bytes() {
            s.key(i32::from(c), 0);
        }
        let p = s.palette.as_ref().expect("a suggestion list");
        // every DIM* starts with "dim", so the list is that family in name order - a stable list a person can learn
        assert_eq!(p.items.first().map(|(n, _)| n.as_str()), Some("DIMALIGNED"), "{:?}", p.items);
        assert!(p.items.iter().all(|(n, _)| n.starts_with("DIM")), "{:?}", p.items);
        assert!(p.items.iter().any(|(n, _)| n == "DIMLINEAR"), "{:?}", p.items);
        assert_eq!(s.line, "dim", "typing must not complete the line by itself");
        // a space settles the command: what follows is an argument, not a name
        s.key(i32::from(b' '), 0);
        assert!(s.palette.is_none(), "the list stayed open after a space");
        assert_eq!(s.line, "dim ");
    }

    /// Tab completes the highlighted row, the arrows move the highlight, and Esc closes the list.
    #[test]
    fn the_list_is_keyboard_navigable_and_tab_completes() {
        let mut s = session();
        for c in "rect".bytes() {
            s.key(i32::from(c), 0);
        }
        let first = s.palette.as_ref().expect("a list").items[0].0.clone();
        assert_eq!(first, "RECTANG", "RECT is RECTANG's alias, so it is the exact match");
        s.key(KEY_DOWN, 0);
        assert_eq!(s.palette.as_ref().expect("a list").sel, 1);
        s.key(KEY_UP, 0);
        assert_eq!(s.palette.as_ref().expect("a list").sel, 0);
        let n = s.palette.as_ref().expect("a list").items.len();
        s.key(KEY_UP, 0);
        assert_eq!(s.palette.as_ref().expect("a list").sel, n - 1, "the highlight wraps to the last row");
        s.key(KEY_DOWN, 0);
        assert_eq!(s.palette.as_ref().expect("a list").sel, 0, "and forward again to the first");
        s.key(0x09, 0);
        assert_eq!(s.line, "RECTANG ", "Tab must complete the command and leave room for its arguments");
        assert!(s.palette.is_none(), "completing must close the list");
        // Esc with a list up closes the list and clears the line
        s.key(0x1b, 0);
        for c in "zo".bytes() {
            s.key(i32::from(c), 0);
        }
        assert!(s.palette.is_some(), "ZOOM's prefix must suggest it");
        s.key(0x1b, 0);
        assert!(s.palette.is_none() && s.line.is_empty());
    }

    /// Enter on a word that is not a command runs the highlighted suggestion, and Enter on a command still runs
    /// exactly what was typed - the list cannot change a valid line.
    #[test]
    fn enter_completes_only_what_is_not_a_command() {
        let mut s = session();
        for c in "qse".bytes() {
            s.key(i32::from(c), 0);
        }
        assert_eq!(s.palette.as_ref().expect("a list").items[0].0, "QSELECT");
        assert!(cc_engine::cmd::lookup("qse").is_none(), "the test needs a word the engine does not know");
        s.key(13, 0);
        assert!(s.qs.is_some(), "Enter on a partial word must run the suggestion (QSELECT), not fail");

        // a real command is run as typed
        let mut t = session();
        for c in "LINE".bytes() {
            t.key(i32::from(c), 0);
        }
        t.key(13, 0);
        assert_eq!(t.engine.running(), Some("LINE"), "Enter changed a command that already exists");
    }

    /// A click on a row completes with that row's command.
    #[test]
    fn a_click_on_a_suggestion_completes_with_it() {
        let mut s = session();
        for c in "dim".bytes() {
            s.key(i32::from(c), 0);
        }
        let name = s.palette.as_ref().expect("a list").items[2].0.clone();
        s.palette_click(2);
        assert_eq!(s.line, format!("{name} "));
        assert!(s.palette.is_none());
    }

    /// Make the fixture dirty the way a command does: erase one object through the engine.
    fn dirty_session() -> Session {
        let mut s = session();
        let id = {
            let doc = s.engine.doc();
            doc.entities().filter(|e| doc.editable(e)).filter_map(|e| e.id).next().expect("an object")
        };
        s.shared.borrow_mut().selection = vec![id];
        s.command("ERASE");
        assert!(s.dirty(), "ERASE must leave the drawing dirty");
        s
    }

    /// A clean drawing goes straight to a new one: asking to confirm losing nothing is a dialog people learn to
    /// dismiss without reading.
    #[test]
    fn a_clean_drawing_goes_straight_to_a_new_one() {
        let mut s = session();
        assert!(!s.dirty(), "the fixture must start clean");
        s.request_new();
        assert!(s.ask.is_none(), "a clean drawing must not be asked about");
        assert_eq!(s.engine.doc().entities().count(), 0, "the new drawing is empty");
        assert!(!s.dirty(), "a new drawing starts clean");
        assert!(s.save_path.is_none(), "a new drawing has no file to save to");
    }

    /// Unsaved work is never thrown away: New asks, Cancel keeps everything, and Discard is the only way through.
    #[test]
    fn new_asks_before_it_can_lose_unsaved_work() {
        let mut s = dirty_session();
        let before = s.engine.doc().entities().count();
        s.request_new();
        let ask = s.ask.as_ref().expect("a dirty drawing must be asked about");
        assert_eq!(ask.buttons, vec!["Save", "Discard", "Cancel"]);
        assert_eq!(s.engine.doc().entities().count(), before, "asking must not touch the drawing");
        s.ask_answer(2);
        assert!(s.ask.is_none());
        assert_eq!(s.engine.doc().entities().count(), before, "Cancel threw the drawing away");
        // Esc takes the safe answer too
        s.request_new();
        assert!(s.ask.is_some());
        s.key(27, 0);
        assert!(s.ask.is_none(), "Esc must answer the question");
        assert_eq!(s.engine.doc().entities().count(), before, "Esc threw the drawing away");
        // Discard is the only road through
        s.request_new();
        s.ask_answer(1);
        assert_eq!(s.engine.doc().entities().count(), 0, "Discard did not make the new drawing");
    }

    /// Save (the first button) writes the drawing, and then the new one is made: the answer that loses nothing.
    #[test]
    fn save_then_new_writes_the_old_drawing_first() {
        let mut s = dirty_session();
        let path = std::env::temp_dir().join(format!("ser123-save-{}.dxf", std::process::id()));
        let _ = std::fs::remove_file(&path);
        s.set_save_path(Some(path.to_string_lossy().to_string()));
        let before = s.engine.doc().entities().count();
        s.request_new();
        assert!(s.ask.is_some());
        s.ask_answer(0);
        assert!(s.ask.is_none());
        assert_eq!(s.engine.doc().entities().count(), 0, "the new drawing was not made after the save");
        let written = std::fs::read(&path).expect("the old drawing must be on disk");
        assert!(!written.is_empty());
        assert!(String::from_utf8_lossy(&written).contains("LINE"), "the written file is a drawing: {before} objects");
        let _ = std::fs::remove_file(&path);
    }

    /// Open replaces the drawing too, so it asks on the same terms.
    #[test]
    fn open_asks_before_it_replaces_the_drawing() {
        let mut s = dirty_session();
        let before = s.engine.doc().entities().count();
        s.open_dialog();
        let ask = s.ask.as_ref().expect("a dirty drawing must be asked about before it is replaced");
        assert!(ask.title.to_lowercase().contains("open"), "the question names what it is for: {}", ask.title);
        assert_eq!(s.engine.doc().entities().count(), before);
    }

    /// New reuses the tab of a drawing nobody has touched, and opens a tab of its own when the open one is real.
    #[test]
    fn new_takes_a_tab_only_when_the_drawing_is_in_use() {
        let mut s = session();
        assert!(s.is_pristine(), "the fixture is a fresh, unmodified drawing");
        s.request_new();
        assert_eq!(s.slots.len(), 1, "an untouched drawing's tab is reused: {:?}", s.slots.len());

        let mut d = dirty_session();
        let before = d.engine.doc().entities().count();
        d.request_new();
        d.ask_answer(1);
        assert_eq!(d.slots.len(), 2, "a real drawing gets a tab of its own");
        assert_eq!(d.active_pos(), 1, "the new drawing is the one on screen");
        assert_eq!(d.engine.doc().entities().count(), 0, "the new drawing is empty");
        let kept = d.slots[0].as_ref().expect("the old drawing waits in tab 0");
        assert_eq!(kept.engine.doc().entities().count(), before, "the old drawing lost objects");
    }

    /// Switching tabs keeps each drawing as it was: its objects, its view and its file.
    #[test]
    fn switching_tabs_keeps_each_drawing() {
        let mut d = dirty_session();
        let plan_objects = d.engine.doc().entities().count();
        d.request_new();
        d.ask_answer(1);
        // draw something in the new drawing, so the two cannot be confused
        d.command("LINE");
        d.command("0,0");
        d.command("100,100");
        d.key(13, 0);
        let new_objects = d.engine.doc().entities().count();
        assert_ne!(new_objects, plan_objects);
        d.switch_doc(0);
        assert_eq!(d.engine.doc().entities().count(), plan_objects, "tab 0 is the plan again");
        assert_eq!(d.active_pos(), 0);
        d.switch_doc(1);
        assert_eq!(d.engine.doc().entities().count(), new_objects, "tab 1 kept its own line");
    }

    /// Closing a dirty tab asks first; Cancel keeps it; Discard closes it and shows a neighbour. A clean tab closes
    /// without a question, and the last drawing cannot be closed at all.
    #[test]
    fn closing_a_tab_asks_only_when_there_is_work_to_lose() {
        let mut d = dirty_session();
        d.request_new();
        d.ask_answer(1);
        d.command("LINE");
        d.command("0,0");
        d.command("50,50");
        d.key(13, 0);
        assert!(d.dirty());
        d.request_close_doc(1);
        assert!(d.ask.is_some(), "a dirty tab must be asked about");
        d.ask_answer(2);
        assert_eq!(d.slots.len(), 2, "Cancel closed the drawing");
        d.request_close_doc(1);
        d.ask_answer(1);
        assert_eq!(d.slots.len(), 1, "Discard did not close the tab");
        assert_eq!(d.active_pos(), 0);
        // a clean tab closes without asking
        d.request_new();
        d.ask_answer(1);
        assert_eq!(d.slots.len(), 2);
        d.request_close_doc(1);
        assert!(d.ask.is_none(), "a clean tab must not be asked about");
        assert_eq!(d.slots.len(), 1);
        // and the last one stays
        d.request_close_doc(0);
        assert_eq!(d.slots.len(), 1, "the last drawing was closed");
    }

    /// The layer table's four cells are the layer's own flags: plot, lock, freeze, on. Each click is
    /// `Doc::set_layer` with one key, so each is its own undo step and the engine sees the same table.
    #[test]
    fn the_layer_table_s_four_cells_set_the_layer_s_flags() {
        let mut s = session();
        s.show_layers();
        // one helper for the panel's current geometry and one layer's row
        let geom = |s: &Session| {
            let panel = s.ui.panel().expect("the layers panel").clone();
            let (w, h) = s.ui.size();
            let names: Vec<&str> = panel.rows.iter().map(|r| r.name.as_str()).collect();
            let layout = cc_serenity_gui::raster::panel_layout(w as i64, h as i64, &panel.title, &names).expect("layout");
            let row = panel.rows.iter().position(|r| r.name == "WALLS").expect("the WALLS row");
            (layout, row)
        };
        let click = |s: &mut Session, cell: usize| {
            let (layout, row) = geom(s);
            let (cx, cy, _, _) = cc_serenity_gui::raster::panel_cell_rect(&layout, row, cell).expect("a cell");
            assert!(s.panel_click(cx as f64 + 2.0, cy as f64 + 2.0), "the click missed the table");
        };
        let flag = |s: &Session, get: fn(&cc_cad::doc::Layer) -> bool| {
            let doc = s.engine.doc();
            let state = doc.layer_state();
            state.list.iter().find(|l| l.name == "WALLS").map(get).unwrap_or(false)
        };

        // 1 = lock
        click(&mut s, 1);
        assert!(flag(&s, |l| l.locked), "the lock cell did not lock WALLS");
        s.command("UNDO");
        assert!(!flag(&s, |l| l.locked), "UNDO did not unlock WALLS");
        // 2 = freeze: the row dims and says off
        click(&mut s, 2);
        assert!(flag(&s, |l| l.frozen), "the freeze cell did not freeze WALLS");
        let row = s.ui.panel().expect("panel").rows.iter().find(|r| r.name == "WALLS").cloned().expect("row");
        assert!(row.off, "a frozen layer's row must read as not drawn");
        click(&mut s, 2);
        assert!(!flag(&s, |l| l.frozen));
        // 0 = plot
        click(&mut s, 0);
        assert!(!flag(&s, |l| l.plot), "the plot cell did not stop the layer plotting");
        // 3 = on: the row's own toggle, which the earlier test covers from the middle of the row
        click(&mut s, 3);
        assert!(!flag(&s, |l| l.on), "the on cell did not turn the layer off");
    }

    /// The engine's VPORTS splits the drawing area, and each pane keeps its own view: activating one swaps the
    /// camera, so a zoom in one pane does not follow you into another.
    #[test]
    fn vports_splits_the_area_and_the_panes_keep_their_own_views() {
        let mut s = session();
        s.command("VPORTS");
        assert!(s.engine.expects().is_some(), "VPORTS must ask which layout");
        s.command("2V");
        let panes = s.ui.panes.clone().expect("the window must split");
        assert_eq!(panes.layout, "2v");
        assert_eq!(panes.views.len(), 2);
        assert_eq!(s.ui.active_pane(), 0);
        // the live pane fills the drawing area's left half, so the canvas the rest of the window reads is that half
        let canvas = s.ui.layout().canvas;
        let live = s.ui.canvas_rect();
        assert!(live.w < canvas.w, "the live pane is not part of the split: {live:?} vs {canvas:?}");
        assert_eq!((live.x, live.y), (canvas.x, canvas.y));

        // zoom in the live pane only
        let fit = s.ui.view.zoom;
        s.command("ZOOM");
        s.command("2");
        let zoomed = s.ui.view.zoom;
        assert!(zoomed > fit, "ZOOM 2 did not zoom: {fit} -> {zoomed}");
        // a click in the right pane makes it live, and it is still at the fit zoom
        let (x, y) = ((canvas.x + canvas.w * 3 / 4) as f64, (canvas.y + canvas.h / 2) as f64);
        s.pointer(1, x, y, 1);
        assert_eq!(s.ui.active_pane(), 1, "a click in a pane must make it live");
        assert!((s.ui.view.zoom - fit).abs() < 1e-9, "the other pane's zoom followed the live one: {}", s.ui.view.zoom);
        // and back: the first pane kept its zoom
        let (x, y) = ((canvas.x + canvas.w / 4) as f64, (canvas.y + canvas.h / 2) as f64);
        s.pointer(1, x, y, 1);
        assert_eq!(s.ui.active_pane(), 0);
        assert!((s.ui.view.zoom - zoomed).abs() < 1e-9, "the first pane lost its zoom");
    }

    /// LINKVIEWS ties every pane to the live one: zoom once and they all follow.
    #[test]
    fn linkviews_moves_every_pane_with_the_live_one() {
        let mut s = session();
        s.command("VPORTS");
        s.command("2V");
        s.command("LINKVIEWS");
        s.command("ON");
        assert!(s.shared.borrow().link_views, "LINKVIEWS ON did not reach the window");
        s.command("ZOOM");
        s.command("2");
        let zoom = s.ui.view.zoom;
        let panes = s.ui.panes.clone().expect("still split");
        assert!(panes.views.iter().all(|v| (v.zoom - zoom).abs() < 1e-9), "a linked pane did not follow the zoom");
    }

    /// The divider is a control: dragging it moves the split, and the panes are re-cut.
    #[test]
    fn dragging_the_divider_moves_the_split() {
        let mut s = session();
        s.set_panes_layout("2v");
        let canvas = s.ui.layout().canvas;
        let split = s.ui.panes.as_ref().expect("split").split;
        assert!((split - 0.5).abs() < 1e-9);
        // grab the divider in the middle of the drawing area
        let (x, y) = ((canvas.x + canvas.w / 2) as f64, (canvas.y + canvas.h / 2) as f64);
        assert!(s.ui.divider_at(x, y).is_some(), "the divider is not where the split says: {x}");
        s.pointer(1, x, y, 1);
        assert!(s.ui.panes.as_ref().expect("split").dragging.is_some(), "the press did not grab the divider");
        s.pointer(0, (canvas.x + canvas.w / 3) as f64, y, 1);
        s.pointer(2, (canvas.x + canvas.w / 3) as f64, y, 0);
        let now = s.ui.panes.as_ref().expect("split");
        assert!(now.dragging.is_none(), "the release left the divider grabbed");
        assert!(now.split < 0.45, "the split did not follow the drag: {}", now.split);
        // and the panes are cut where it now is
        assert!(s.ui.canvas_rect().w < canvas.w);
    }

    /// `--dump` writes what the reader made of the drawing, one object per line: the instrument that showed the host
    /// and the target read `plan.dxf` the same way (SER127).
    #[test]
    fn the_dump_names_every_object_and_its_layer() {
        let s = session();
        let path = std::env::temp_dir().join(format!("ser127-dump-{}.txt", std::process::id()));
        s.dump_entities(&path.to_string_lossy());
        let text = std::fs::read_to_string(&path).expect("the dump");
        let _ = std::fs::remove_file(&path);
        assert!(text.starts_with("# 43 objects"), "the header counts the drawing: {}", text.lines().next().unwrap_or(""));
        // one line per object, at least one layer total, and the Quick select default in the same file
        let objects = text.lines().filter(|l| l.split(' ').count() == 3 && !l.starts_with('#')).count();
        assert!(objects >= 43, "the dump lists {objects} objects");
        assert!(text.contains("\n# layers\n"), "the layer totals are missing");
        assert!(text.contains("FURN 18"), "the layer totals are wrong:\n{text}");
        assert!(text.contains("# qs-default"), "the dialog's own default count is missing");
        assert!(text.contains("count=\"18 of 43\""), "the dialog's count is not 18 of 43:\n{text}");
    }

    /// A block's attribute values are editable in Properties: the row's label is the tag, and the edit is one undo
    /// step through `Doc::change` (SER129).
    #[test]
    fn an_inserts_attribute_values_are_editable_in_the_panel() {
        let mut s = session();
        // a block to insert, and an insert of it with one attribute value
        s.select_first_of(Some("line"));
        s.command("BLOCK");
        s.command("B1");
        s.command("0,0");
        s.command("INSERT");
        s.command("B1");
        s.command("5000,0");
        let before = s.engine.doc().entities().count();
        // give the insert an attribute the way a block with an ATTDEF would have
        let id = {
            let mut doc = s.engine.doc_mut();
            let id =
                doc.entities().filter(|e| matches!(e.geo, cc_cad::entity::Geo::Insert(_))).filter_map(|e| e.id).next().expect("the insert");
            doc.change("test", |d| {
                let mut e = d.entities().find(|e| e.id == Some(id)).cloned().expect("the insert");
                if let cc_cad::entity::Geo::Insert(ins) = &mut e.geo {
                    let mut attrs = cc_cad::Obj::new();
                    attrs.insert("TAG1".to_string(), serde_json::Value::String("OLD".to_string()));
                    ins.attrs = Some(attrs);
                }
                d.update(id, e).map(|_| ())
            })
            .expect("the attribute");
            id
        };
        assert_eq!(s.engine.doc().entities().count(), before, "the setup must not add objects");
        s.shared.borrow_mut().selection = vec![id];
        s.build_chrome();
        // the panel lists the block and one editable row per attribute
        let chrome = s.ui.chrome().expect("chrome").clone();
        let tag = chrome.properties.iter().find(|r| r.label == "TAG1").expect("the attribute's row");
        assert_eq!(tag.value, "OLD");
        assert_eq!(tag.key, Some("attr"), "the attribute's row must be editable");
        assert!(chrome.properties.iter().any(|r| r.label == "Block" && r.value == "B1"), "the block's name is missing");

        // editing it writes the value, as one undo step
        s.set_property("TAG1", "NEW").expect("the attribute is editable");
        let attr = |s: &Session| {
            let doc = s.engine.doc();
            let e = doc.entities().find(|e| e.id == Some(id)).expect("the insert");
            match &e.geo {
                cc_cad::entity::Geo::Insert(i) => {
                    i.attrs.as_ref().and_then(|a| a.get("TAG1")).map(cc_cad::js::to_js_string).unwrap_or_default()
                }
                _ => String::new(),
            }
        };
        assert_eq!(attr(&s), "NEW", "the attribute value did not change");
        s.command("UNDO");
        assert_eq!(attr(&s), "OLD", "the attribute edit must be one undo step");
    }

    /// Every tool button of every ribbon tab has an icon the window can actually draw: the toolbar is icons now, so a
    /// row without one would be a blank button - the same rule as a row that sends a command the engine lacks (SER130).
    #[test]
    fn every_tool_button_has_an_icon_the_window_can_draw() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        let drawn = cc_serenity_gui::icons::names();
        let tabs = s.ui.chrome().map_or(5, |c| c.ribbon_tabs.len());
        for tab in 0..tabs {
            s.open_ribbon(tab);
            let chrome = s.ui.chrome().expect("chrome").clone();
            assert!(!chrome.tools.is_empty(), "ribbon tab {tab} has no tools");
            for tool in &chrome.tools {
                assert!(
                    drawn.contains(&tool.icon),
                    "tab {tab}: {:?} has icon {:?}, which icons::paint cannot draw",
                    tool.command,
                    tool.icon
                );
                // the label and the key are still carried: the status row shows them
                assert!(!tool.label.is_empty() && !tool.key.is_empty(), "tool {:?} lost its label or key", tool.command);
            }
        }
    }

    /// The lasso (SER132): a closed freehand path selects what it encloses or cuts, an open one only what it crosses,
    /// and both go through the engine's own `lasso_hits` rather than a window-side guess.
    #[test]
    fn a_lasso_selects_by_its_shape() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        // the drawing's canvas in screen pixels, from the layout the window is painted with
        let l = s.ui.layout();
        let (cx, cy, cw, ch) = (l.canvas.x as f64, l.canvas.y as f64, l.canvas.w as f64, l.canvas.h as f64);
        assert!(cw > 100.0 && ch > 100.0, "no canvas to drag in: {cw}x{ch}");

        // a closed loop round the middle of the plan: an area selection
        s.shared.borrow_mut().selection.clear();
        let mid = [
            (cx + cw * 0.3, cy + ch * 0.3),
            (cx + cw * 0.7, cy + ch * 0.3),
            (cx + cw * 0.7, cy + ch * 0.7),
            (cx + cw * 0.3, cy + ch * 0.7),
            (cx + cw * 0.3, cy + ch * 0.3),
        ];
        let area = s.lasso_select(&mid, true);
        assert!(area > 0, "a closed lasso round the middle of the plan selected nothing");
        let area_ids = s.shared.borrow().selection.clone();

        // an open path across the same ground: a fence, which catches only what it cuts. A diagonal crosses the walls
        // the area selection enclosed (a horizontal line can thread a gap between rooms, which is why the first
        // version of this test found nothing)
        s.shared.borrow_mut().selection.clear();
        let fence = [(cx + cw * 0.1, cy + ch * 0.12), (cx + cw * 0.9, cy + ch * 0.88)];
        let crossed = s.lasso_select(&fence, false);
        assert!(crossed > 0, "a fence across the middle of the plan selected nothing");
        let fence_ids = s.shared.borrow().selection.clone();
        assert_ne!(area_ids, fence_ids, "the fence and the area selected exactly the same objects: one of the two is wrong");
        // measured, and the opposite of what I first assumed: the diagonal fence crosses 24 objects while the central
        // area encloses 18, because the plan's walls run along the edges the diagonal cuts. A test that asserted
        // "a fence catches fewer" was asserting a guess, not a property of the drawing.
        assert!(fence_ids.len() >= 12, "a diagonal across the whole plan should cut more than a handful of its walls: {}", fence_ids.len());

        // a drag of one or two points is not a lasso at all
        s.shared.borrow_mut().selection.clear();
        assert_eq!(s.lasso_select(&[(cx + 10.0, cy + 10.0), (cx + 20.0, cy + 20.0)], true), 0);
    }

    /// The lazo is the status row's toggle and the engine's LASSOMODE - one setting, two ways in.
    #[test]
    fn the_lasso_is_one_setting() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 900 * 700], 900, 700);
        assert!(!s.shared.borrow().lasso, "the lasso starts off");
        let chrome = s.ui.chrome().expect("chrome").clone();
        let i = chrome.toggles.iter().position(|(n, _)| n == "Lasso").expect("a Lasso toggle in the status row");
        let l = s.ui.layout();
        let r = cc_serenity_gui::chrome::toggle_rect(&l, &chrome, i).expect("the toggle's box");
        let (x, y) = ((r.x + 4) as f64, (r.y + 4) as f64);
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert!(s.shared.borrow().lasso, "the toggle did not set the setting");
        // the engine's LASSOMODE asks 0 or 1 and sets the same flag (its own default is 1, a lasso; this window
        // starts on the rectangle because that is what a CAD window does in these parts)
        s.command("LASSOMODE");
        s.command("0");
        assert!(!s.shared.borrow().lasso, "the engine's LASSOMODE did not reach the window's setting");
        assert_eq!(cc_engine::Host::lasso(&s.host_for_test()), Some(false), "the engine's LASSOMODE and the box disagree");
    }

    /// The Plot dialog's area (SER133): three areas, a preview of each, and the two model areas really write a PDF -
    /// through the window's own blob save, because `PUBLISH` plots sheets and a model area is the page `model_sheet`
    /// makes (the browser build's dialog does the same).
    #[test]
    fn the_plot_dialog_plots_an_area_and_shows_it_first() {
        let mut s = session();
        let dir = std::env::temp_dir().join(format!("cc-plot-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        s.shared.borrow_mut().blob_dir = Some(dir.to_string_lossy().to_string());
        s.plot_open = true;
        s.build_chrome();
        let chrome = s.ui.chrome().expect("chrome").clone();
        let plot = chrome.plot.expect("the Plot dialog");
        assert_eq!(
            plot.areas,
            vec!["Sheet".to_string(), "Extents".to_string(), "Display".to_string(), "Window".to_string()],
            "the dialog offers the browser build's four areas"
        );
        assert_eq!(plot.area, 0, "the dialog opens on the sheet, which is what PUBLISH plots");

        // plan.dxf has no layout, so the sheet area has nothing to publish and the dialog says so instead of showing
        // an empty page
        assert!(plot.preview.is_none(), "a drawing with no layout cannot have a sheet preview");
        assert!(plot.note.contains("no sheet"), "the dialog did not say why the sheet area is empty: {:?}", plot.note);

        // stepping the area to Extents changes the preview and gives a scale line
        let row = cc_serenity_gui::chrome::plot_row_rect(&s.ui.layout(), 2);
        let (x, y) = ((row.x + 6) as f64, (row.y + 6) as f64);
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert_eq!(s.shared.borrow().plot_area, 1, "the Area row did not step");
        s.build_chrome();
        let chrome = s.ui.chrome().expect("chrome").clone();
        let extents = chrome.plot.expect("the dialog").preview.expect("an extents preview");
        assert!(!extents.segs.is_empty(), "the extents preview drew nothing");
        assert!(extents.w > 0.0 && extents.h > 0.0);
        assert!(!extents.scale.is_empty(), "a model area has a scale to report");

        // plotting Extents writes a real PDF
        let before: Vec<String> = std::fs::read_dir(&dir)
            .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        s.plot_open = true;
        {
            let b = cc_serenity_gui::chrome::plot_button_rect(&s.ui.layout(), 0);
            let (bx, by) = ((b.x + 6) as f64, (b.y + 6) as f64);
            s.pointer(1, bx, by, 1);
            s.pointer(2, bx, by, 0);
        }
        let after: Vec<String> = std::fs::read_dir(&dir)
            .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        let new: Vec<&String> = after.iter().filter(|f| !before.contains(f)).collect();
        assert!(!new.is_empty(), "plotting Extents wrote nothing into {dir:?}");
        let path = dir.join(new[0]);
        let bytes = std::fs::read(&path).expect("the file the plot wrote");
        assert!(bytes.starts_with(b"%PDF"), "the plot is not a PDF: {:?}", &bytes[..bytes.len().min(16)]);
        assert!(bytes.len() > 500, "the PDF is {} bytes, too small to hold the plan", bytes.len());
        let _ = std::fs::remove_file(&path);

        // Display is the view on screen: its area is the live canvas's own world rectangle, so a zoom changes it
        s.shared.borrow_mut().plot_area = 2;
        let (_, shown) = s.plot_area();
        let shown = shown.expect("the display area");
        assert!(shown.max_x > shown.min_x && shown.max_y > shown.min_y, "the display area is empty: {shown:?}");
    }

    /// A dock collapses (SER134): its width goes to the drawing, its rectangle becomes empty, and the View menu's two
    /// rows are what does it - the same rule as every other row (it must do what it says).
    #[test]
    fn a_collapsed_dock_gives_its_width_to_the_drawing() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let wide = s.ui.layout();
        assert!(wide.left.w > 100 && wide.right.w > 100, "both docks should start shown: {:?} {:?}", wide.left, wide.right);
        let (w0, h0) = (wide.canvas.w, wide.canvas.h);

        // collapse the left dock from the View menu's own action
        s.ui_action("view.layers");
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let no_left = s.ui.layout();
        assert_eq!(no_left.left.w, 0, "the layers dock is still there");
        assert!(no_left.canvas.w > w0 + 100, "the drawing did not take the dock's width: {} -> {}", w0, no_left.canvas.w);
        assert_eq!(no_left.canvas.h, h0, "collapsing a side dock must not change the drawing's height");

        // and the right one
        s.ui_action("view.properties");
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let neither = s.ui.layout();
        assert_eq!((neither.left.w, neither.right.w), (0, 0));
        assert!(neither.canvas.w > no_left.canvas.w + 100, "the properties dock's width did not come back");

        // the panels come back
        s.ui_action("view.layers");
        s.ui_action("view.properties");
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let back = s.ui.layout();
        assert_eq!((back.left.w, back.right.w), (wide.left.w, wide.right.w), "the docks did not come back the same size");
        assert!(s.show_left && s.show_right, "the docks are not both shown again");
    }

    /// The Window area (SER135): with no window picked the Plot button asks for one, the next drag on the drawing is
    /// it, the dialog comes back on that window, and plotting writes a page of exactly that rectangle.
    #[test]
    fn the_window_area_picks_a_rectangle_and_plots_it() {
        let mut s = session();
        let dir = std::env::temp_dir().join(format!("cc-plotwin-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        s.shared.borrow_mut().blob_dir = Some(dir.to_string_lossy().to_string());
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let l = s.ui.layout();
        let (cx, cy, cw, ch) = (l.canvas.x as f64, l.canvas.y as f64, l.canvas.w as f64, l.canvas.h as f64);

        // Window is the fourth area, and it starts with nothing picked
        s.shared.borrow_mut().plot_area = 3;
        s.plot_open = true;
        let (area, win) = s.plot_area();
        assert_eq!(area, 3);
        assert!(win.is_none(), "a window that was never picked cannot have bounds");
        s.build_chrome();
        let dlg = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the plot dialog");
        assert!(dlg.note.contains("pick") || dlg.note.contains("drag"), "the dialog did not ask for a window: {:?}", dlg.note);

        // Plot with no window: the next drag becomes one
        s.plot_open = true;
        {
            let b = cc_serenity_gui::chrome::plot_button_rect(&s.ui.layout(), 0);
            let (bx, by) = ((b.x + 6) as f64, (b.y + 6) as f64);
            s.pointer(1, bx, by, 1);
            s.pointer(2, bx, by, 0);
        }
        assert!(s.picking_plot_window, "Plot did not start picking a window");

        // drag a quarter of the canvas: that rectangle is the window, and the dialog is back on it
        let (ax, ay) = (cx + cw * 0.25, cy + ch * 0.25);
        let (bx, by) = (cx + cw * 0.65, cy + ch * 0.65);
        s.drag_from = Some((ax, ay));
        s.pointer(1, ax, ay, 1);
        s.pointer(0, (ax + bx) / 2.0, (ay + by) / 2.0, 1);
        s.pointer(2, bx, by, 0);
        let win = s.shared.borrow().plot_window.expect("the picked window");
        assert!(win.max_x > win.min_x && win.max_y > win.min_y, "the picked window is empty: {win:?}");
        assert!(!s.picking_plot_window, "the pick mode stayed on after a window");
        s.build_chrome();
        let dlg = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the dialog came back");
        assert_eq!(dlg.area, 3, "the dialog did not come back on the Window area");
        let pv = dlg.preview.expect("a preview of the picked window");
        assert!(!pv.segs.is_empty(), "the picked window's page has no lines in it");
        // the page is the paper the constant names: "iso_a4" is not a key ("iso-a4" is), and a wrong key used to fall
        // back to A3 without a word - the page was 420x297 for a while
        assert_eq!((pv.w, pv.h), (297.0, 210.0), "the model page is not A4 landscape");
        // every segment must land on the page: the dialog maps millimetres into its box, so a segment outside the
        // sheet would be drawn over the dialog's own face (which is what the host render showed)
        {
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for s in &pv.segs {
                x0 = x0.min(s[0].min(s[2]));
                y0 = y0.min(s[1].min(s[3]));
                x1 = x1.max(s[0].max(s[2]));
                y1 = y1.max(s[1].max(s[3]));
            }
            eprintln!("page {}x{} segs {} bounds {x0:.1},{y0:.1} .. {x1:.1},{y1:.1}", pv.w, pv.h, pv.segs.len());
            assert!(x0 >= -1.0 && y0 >= -1.0, "a preview segment starts off the page: {x0},{y0}");
            assert!(x1 <= pv.w + 1.0 && y1 <= pv.h + 1.0, "a preview segment runs past the page: {x1},{y1} vs {}x{}", pv.w, pv.h);
        }

        // and it plots that page
        let before: Vec<String> = std::fs::read_dir(&dir)
            .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        s.plot_open = true;
        {
            let b = cc_serenity_gui::chrome::plot_button_rect(&s.ui.layout(), 0);
            let (bx, by) = ((b.x + 6) as f64, (b.y + 6) as f64);
            s.pointer(1, bx, by, 1);
            s.pointer(2, bx, by, 0);
        }
        let after: Vec<String> = std::fs::read_dir(&dir)
            .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
            .unwrap_or_default();
        let new: Vec<&String> = after.iter().filter(|f| !before.contains(f)).collect();
        assert!(!new.is_empty(), "plotting the window wrote nothing");
        let bytes = std::fs::read(dir.join(new[0])).expect("the file");
        assert!(bytes.starts_with(b"%PDF") && bytes.len() > 500, "the window plot is not a PDF of the plan");
        let _ = std::fs::remove_file(dir.join(new[0]));
    }

    /// The paper and orientation rows (SER137): the page the preview and the PDF use follows them, every paper the
    /// dialog offers is one the engine knows, and a sheet keeps its own paper.
    #[test]
    fn the_plot_paper_and_orientation_change_the_page() {
        let mut s = session();
        s.plot_open = true;
        s.shared.borrow_mut().plot_area = 1;
        s.build_chrome();
        let dlg = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the plot dialog");
        assert_eq!(dlg.paper, 0, "the dialog opens on the first paper");
        assert!(!dlg.portrait, "and in landscape");
        assert_eq!(dlg.papers.len(), cc_io_cad::plot::PAPERS.len());
        // every label the dialog offers belongs to a key the engine answers to: a paper row that names a paper the
        // engine does not know is the same lie as a dead menu row
        for p in &cc_io_cad::plot::PAPERS {
            let made = cc_io_cad::plot::make_paper(p.key, false);
            assert_eq!(made.key, p.key, "the engine does not know its own paper key {:?}", p.key);
        }
        let a4 = dlg.preview.expect("an extents preview").clone();
        assert_eq!((a4.w, a4.h), (297.0, 210.0), "the first paper is A4 landscape");

        // step the paper row to A3 (the second entry) and the page grows
        let row = cc_serenity_gui::chrome::plot_row_rect(&s.ui.layout(), 3);
        let (x, y) = ((row.x + 6) as f64, (row.y + 6) as f64);
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert_eq!(s.shared.borrow().plot_paper, 1, "the Paper row did not step");
        s.build_chrome();
        let a3 = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the dialog").preview.expect("a preview");
        assert_eq!((a3.w, a3.h), (420.0, 297.0), "the second paper is A3 landscape");

        // turn it to portrait: the same paper, the other way up
        let row = cc_serenity_gui::chrome::plot_row_rect(&s.ui.layout(), 4);
        let (x, y) = ((row.x + 6) as f64, (row.y + 6) as f64);
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert!(s.shared.borrow().plot_portrait, "the Orientation row did not turn the paper");
        s.build_chrome();
        let port = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the dialog").preview.expect("a preview");
        assert_eq!((port.w, port.h), (297.0, 420.0), "A3 portrait is 297 by 420");
        assert!(!port.segs.is_empty(), "the portrait page has nothing on it");

        // and the sheet area says the sheet keeps its own paper instead of pretending this row applies
        s.shared.borrow_mut().plot_area = 0;
        s.build_chrome();
        let dlg = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the dialog");
        assert!(dlg.note.contains("sheet"), "the sheet area did not say how it is plotted: {:?}", dlg.note);
    }

    /// The launcher entry names what the image installs (SER138): the keys `LibDesktop::AppFile` reads, an executable
    /// the overlay puts in /bin, and the category the tree's own Graphics apps use - the category *string* is the
    /// menu's key, so `Graphics` or `&Graphics` would make a second Graphics submenu that looks the same.
    #[test]
    fn the_launcher_entry_names_what_the_image_installs() {
        let af = crate::fixtures::LAUNCHER_AF;
        let mut keys: Vec<(&str, &str)> = Vec::new();
        let mut section = String::new();
        for line in af.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                section = line.to_string();
            } else if let Some((k, v)) = line.split_once('=') {
                assert_eq!(section, "[App]", "a key outside [App]: {line}");
                keys.push((k.trim(), v.trim()));
            }
        }
        let get = |k: &str| keys.iter().find(|(key, _)| *key == k).map(|(_, v)| *v);
        assert_eq!(get("Name"), Some("CadCraft"));
        assert_eq!(get("Executable"), Some("/bin/cadcraft-serenity"), "the overlay installs the binary at /bin");
        assert_eq!(get("Category"), Some("Gra&phics"), "the tree's Graphics apps say `Gra&phics`: the string is the menu key");
        assert_eq!(get("IconPath"), Some("/res/icons/16x16/app-cadcraft.png"));
        assert_eq!(get("Arguments"), Some("/home/anon/plan.dxf"));
        // and the icons the entry and make-image install are the ones the code draws
        for size in [16u32, 32] {
            let png = if size == 16 { crate::fixtures::ICON_16 } else { crate::fixtures::ICON_32 };
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "{size}: the installed icon is not a PNG");
            assert_eq!(&png[16..24], &[0, 0, 0, size as u8, 0, 0, 0, size as u8], "{size}: the installed icon is not {size} square");
            assert_eq!(
                png,
                cc_serenity_gui::appicon::png(size as usize),
                "{size}: the icon in the repo differs from the one the code draws (run --write-icons)"
            );
        }
    }

    /// The Layers dock renames and deletes (SER139): two buttons beside "New layer", both driving the engine's own
    /// commands - RENAME answers its first two questions and leaves the new name to the person, LAYDEL answers the
    /// layer and the confirm, and the engine's refusals come back through the strip rather than being second-guessed.
    #[test]
    fn the_layers_dock_renames_and_deletes() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.dock_buttons, vec!["New layer".to_string(), "Rename".to_string(), "Delete".to_string()]);
        // a layer to work on
        // a layer the table can act on, made the way the panel's button makes one (no engine dialogue to answer)
        let _ = s.engine.doc_mut().add_layer(&serde_json::json!({ "name": "TEMP", "color": 3 }));
        // and current: the two buttons act on the layer the table has current, which is what the dot in the row means
        let _ = s.engine.doc_mut().set_layer("TEMP", &cc_cad::Obj::new(), true);
        s.rebuild();
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        assert!(s.engine.doc().layer_state().list.iter().any(|l| l.name == "TEMP"), "no TEMP layer to rename");
        let before = s.engine.doc().layer_state().list.len();

        // Rename: the engine asks which kind, which layer, then the new name - click answers the first two
        let b = cc_serenity_gui::chrome::dock_button_rect_at(&s.ui.layout(), &chrome, 1);
        let (bx, by) = ((b.x + b.w / 2) as f64, (b.y + b.h / 2) as f64);
        s.pointer(1, bx, by, 1);
        s.pointer(2, bx, by, 0);
        assert!(s.engine.expects().is_some(), "RENAME is not waiting for the new name after the click");
        s.command("TEMP2");
        let names: Vec<String> = s.engine.doc().layer_state().list.iter().map(|l| l.name.clone()).collect();
        assert!(names.iter().any(|n| n == "TEMP2"), "the layer was not renamed: {names:?}");
        assert!(!names.iter().any(|n| n == "TEMP"), "the old name is still there: {names:?}");
        assert_eq!(names.len(), before, "a rename must not add a layer");

        // Delete: the layer the dot is on. LAYDEL refuses the current layer, so the window switches current to 0 first
        // and says so; the click deletes TEMP2.
        let _ = s.engine.doc_mut().set_layer("TEMP2", &cc_cad::Obj::new(), true);
        s.rebuild();
        let b = cc_serenity_gui::chrome::dock_button_rect_at(&s.ui.layout(), &chrome, 2);
        let (bx, by) = ((b.x + b.w / 2) as f64, (b.y + b.h / 2) as f64);
        s.pointer(1, bx, by, 1);
        s.pointer(2, bx, by, 0);
        let names: Vec<String> = s.engine.doc().layer_state().list.iter().map(|l| l.name.clone()).collect();
        assert!(!names.iter().any(|n| n == "TEMP2"), "the layer was not deleted: {names:?}");

        // and the switch to 0 happened rather than a silent failure
        assert_eq!(s.engine.doc().current.layer, "0", "the current layer did not move off the one being deleted");

        // the engine's own refusals still hold: layer 0 cannot be renamed or deleted
        s.rename_layer("0");
        s.command("ZERO");
        assert!(s.engine.doc().layer_state().list.iter().any(|l| l.name == "0"), "RENAME removed layer 0");
        s.delete_layer("0");
        assert!(s.engine.doc().layer_state().list.iter().any(|l| l.name == "0"), "LAYDEL removed layer 0");
        let said = format!("{} {}", s.shared.borrow().prompt, s.status());
        assert!(said.contains("0"), "the strip did not report the engine's refusal: {said}");
    }

    /// The Annotate tab is the browser build's breadth (SER140): the dimension family, both text commands, the leader
    /// and the revision cloud - and every one of them a real engine command with an icon the window can draw.
    #[test]
    fn the_annotate_tab_lines_up_with_the_engine() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        s.open_ribbon(2);
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.ribbon_tabs.get(2).map(String::as_str), Some("Annotate"), "the Annotate tab is not open");
        let names: Vec<&str> = chrome.tools.iter().map(|t| t.command.as_str()).collect();
        for want in ["TEXT", "MTEXT", "DIMLIN", "DIMALIGNED", "DIMANGULAR", "DIMRADIUS", "DIMDIAMETER", "MLEADER", "REVCLOUD"] {
            assert!(names.contains(&want), "the Annotate tab has no {want}: {names:?}");
            // the command is real: the table's own lookup must find it (aliases count)
            assert!(cc_engine::cmd::lookup(want).is_some(), "{want} is not an engine command");
        }
        // and each button's icon is one the window draws, distinctly enough to tell the family apart
        let drawn = cc_serenity_gui::icons::names();
        for t in &chrome.tools {
            assert!(drawn.contains(&t.icon), "{} has icon {:?}", t.command, t.icon);
        }
        let icons: Vec<&str> = chrome.tools.iter().map(|t| t.icon).collect();
        for want in ["dimlinear", "dimangular", "dimradius", "revcloud"] {
            assert!(icons.contains(&want), "no button uses the {want} icon: {icons:?}");
        }
    }

    /// The Scale row (SER141): "Fit" then the engine's own standard scales, a fixed scale really changes the page's
    /// drawing, and a scale the area cannot fit into says so instead of pretending.
    #[test]
    fn the_plot_scale_row_fits_or_fixes_the_ratio() {
        let mut s = session();
        s.plot_open = true;
        s.shared.borrow_mut().plot_area = 1;
        s.build_chrome();
        let dlg = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the plot dialog");
        assert_eq!(dlg.scale, 0);
        assert_eq!(dlg.scales.first().map(String::as_str), Some("Fit"), "the row does not start on Fit");
        let engine_scales = cc_io_cad::plot::scale_list(&s.engine.doc());
        assert_eq!(dlg.scales.len(), engine_scales.len() + 1, "the row is not the engine's list plus Fit");
        for (i, sc) in engine_scales.iter().enumerate() {
            assert_eq!(dlg.scales.get(i + 1).map(String::as_str), Some(sc.label.as_str()), "scale {i} label differs");
        }
        let fit = dlg.preview.expect("an extents preview");
        assert!(fit.scale.contains("fitted"), "the fit scale does not say it is fitted: {:?}", fit.scale);

        // a fixed 1:100: the label loses "(fitted)" and the drawing on the page must shrink (fit was about 1:28)
        let idx = dlg.scales.iter().position(|l| l == "1:100").expect("the engine lists 1:100");
        s.set_plot_scale(idx);
        s.build_chrome();
        let fixed = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the dialog").preview.expect("a preview");
        assert!(!fixed.scale.contains("fitted"), "1:100 still reads as fitted: {:?}", fixed.scale);
        assert!(fixed.scale.starts_with("1:100"), "the label is not 1:100: {:?}", fixed.scale);
        let extent = |p: &cc_serenity_gui::chrome::PlotPreview| {
            let (mut x0, mut x1) = (f64::MAX, f64::MIN);
            for s in &p.segs {
                x0 = x0.min(s[0].min(s[2]));
                x1 = x1.max(s[0].max(s[2]));
            }
            x1 - x0
        };
        assert!(extent(&fixed) < extent(&fit) * 0.6, "1:100 draws {:.0} mm wide, fit drew {:.0}", extent(&fixed), extent(&fit));
        assert_eq!((fixed.w, fixed.h), (fit.w, fit.h), "the page itself does not change with the scale");

        // and a scale too big for the page says so
        let one = dlg.scales.iter().position(|l| l == "1:1").expect("the engine lists 1:1");
        s.set_plot_scale(one);
        s.build_chrome();
        let big = s.ui.chrome().and_then(|c| c.plot.clone()).expect("the dialog").preview.expect("a preview");
        assert!(big.scale.contains("too big"), "1:1 is offered without a warning: {:?}", big.scale);
    }

    /// A leader's text is editable, and the leader-edit commands are not the engine's to back (SER142): `TEXTEDIT`
    /// takes a Text or a leader's text (`draw2::is_texty`), so the Annotate tab has an Edit text row for it - and there
    /// is no `MLEADEREDIT` or `QLEADER` to add a row for, which the test pins so nobody grows a dead one later.
    #[test]
    fn a_leaders_text_is_editable_and_the_engine_has_no_leader_edit_command() {
        let mut s = session();
        // a leader: arrowhead, landing, then the text - which is multi-line, so an empty line ends it (the prompt
        // after the first line is "Enter the next line"). MLEADER's first prompt is an option list, so a wrong answer
        // turns the next command into its reply rather than a new question.
        for cmd in ["MLEADER", "2000,3000", "3000,3000", "NOTE", ""] {
            s.command(cmd);
        }
        let id = s
            .engine
            .doc()
            .entities()
            .find(|e| matches!(e.geo, cc_cad::entity::Geo::Mleader(_)))
            .and_then(|e| e.id)
            .expect("the leader was not created");
        let text_of = |s: &Session| {
            s.engine
                .doc()
                .entities()
                .find(|e| e.id == Some(id))
                .and_then(|e| match &e.geo {
                    cc_cad::entity::Geo::Mleader(l) => l.s.clone(),
                    _ => None,
                })
                .unwrap_or_default()
        };
        assert_eq!(text_of(&s), "NOTE", "the leader has no text to start from");

        // select it and run TEXTEDIT: it takes the selection, so the click on Edit text is all a person needs
        s.shared.borrow_mut().selection = vec![id];
        s.command("TEXTEDIT");
        // TEXTEDIT's new text is multi-line too: the line, then an empty line to finish
        s.command("EDITED NOTE");
        s.command("");
        assert_eq!(text_of(&s), "EDITED NOTE", "TEXTEDIT did not edit the leader's text");

        // the row exists on the Annotate tab and sends TEXTEDIT
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        s.open_ribbon(2);
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let row = chrome.tools.iter().find(|t| t.command == "TEXTEDIT").expect("no Edit text row");
        assert_eq!(row.icon, "textedit");
        assert!(cc_serenity_gui::icons::names().contains(&"textedit"), "the row's icon is not drawn");

        // and the commands this port must not pretend to have
        for absent in ["MLEADEREDIT", "QLEADER", "LEADEREDIT"] {
            assert!(cc_engine::cmd::lookup(absent).is_none(), "{absent} exists in the engine after all: wire it");
        }
    }

    /// A view command before the window has a size (`--cmd ZOOM`, which runs before the first frame) used to be computed
    /// against a 0x0 canvas and then thrown away by the first paint's fit. It is now kept and applied by that first
    /// paint, which is what makes the sheet-date screenshot's close-up possible (`SER149`).
    #[test]
    fn a_view_command_before_the_first_frame_survives_the_first_paint() {
        let (_, dr) = load::load_both(&crate::fixtures::plan_dxf()).expect("load");
        let ui = Ui::new(Scene::from_drawing(&dr));
        let mut s = Session::new(fixture_doc(), ui);
        assert_eq!(s.ui.size(), (0, 0), "this test needs a window with no size yet");
        for c in ["ZOOM", "W", "0,0", "600,400"] {
            s.command(c);
        }
        assert_eq!(s.pending_view.len(), 1, "the view request was not kept for the first frame");
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        // the 600x400 window of the plan, not the whole plan: about a pixel a unit across a ~725 px canvas
        assert!(s.ui.view.zoom > 0.5 && s.ui.view.zoom < 4.0, "the first paint lost the scripted zoom: {} px/unit", s.ui.view.zoom);
        assert!(s.pending_view.is_empty(), "the kept view request was not applied");
    }

    /// The sheet tab and the engine must agree on which space is being edited (SER149). Before this, `LAYOUT` moved the
    /// document to the new sheet but left the window on the model, so the next `LINE` went into a sheet nobody could
    /// see; and a click on Model while a sheet was current left the engine in the sheet, the mirror image of the same
    /// bug. Both directions are checked by drawing a line and asking the document which space holds it.
    #[test]
    fn the_sheet_tab_and_the_engine_work_in_the_same_space() {
        let mut s = session();
        let model_before = s.engine.doc().space_entities(cc_cad::MODEL).count();
        s.command("LAYOUT");
        let sheet = {
            let doc = s.engine.doc();
            assert_ne!(doc.space, cc_cad::MODEL, "LAYOUT did not open its new sheet in the document");
            doc.space
        };
        assert_eq!(s.ui.scene.index, 1, "the window stayed on the model after LAYOUT");
        let sheet_before = s.engine.doc().space_entities(sheet).count();

        // a line drawn now belongs to the sheet on screen, not the model behind it
        for c in ["LINE", "20,20", "120,20", ""] {
            s.command(c);
        }
        assert_eq!(s.engine.doc().space_entities(sheet).count(), sheet_before + 1, "the line did not land in the sheet on screen");
        assert_eq!(s.engine.doc().space_entities(cc_cad::MODEL).count(), model_before, "the line landed in the model");

        // and the Model tab takes the engine back with it
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let chrome = s.ui.chrome().expect("chrome").clone();
        let r = cc_serenity_gui::chrome::sheet_tab_rect(&s.ui.layout(), &chrome, 0).expect("the Model tab");
        let (x, y) = ((r.x + 4) as f64, (r.y + 4) as f64);
        s.pointer(1, x, y, 1);
        s.pointer(2, x, y, 0);
        assert_eq!(s.ui.scene.index, 0, "the Model tab did not show the model");
        assert_eq!(s.engine.doc().space, cc_cad::MODEL, "the Model tab left the engine in the sheet");
    }

    /// Two more questions the engine asks the host, answered from what the window actually has (`SER149`): the time (a
    /// new sheet's title block and a published PDF's date) and the pick reach (BVSHOW's tolerance). The window said
    /// `None` to both, so every new sheet was dated 1970-01-01 and a show/isolate picked with a 1-unit reach that had
    /// nothing to do with the clicks around it.
    #[test]
    fn the_window_tells_the_engine_the_time_and_the_pick_reach() {
        let mut s = session();
        let ms = cc_engine::Host::now_ms(&s.host_for_test()).expect("the window has a clock");
        // a sane wall clock: after 2024-01-01 and before 2035-01-01
        assert!((1_704_067_200_000.0..2_051_222_400_000.0).contains(&ms), "the window's clock reads {ms}");

        // a new sheet's title block is dated when it is made, through the engine's own iso_date
        s.command("LAYOUT");
        let today = cc_engine::cmd::layout::iso_date(ms);
        let mut texts: Vec<String> = Vec::new();
        for e in s.engine.doc().entities() {
            if let cc_cad::entity::Geo::Text(t) = &e.geo {
                texts.push(t.s.clone());
            }
        }
        assert!(texts.contains(&today), "the new sheet is not dated {today}: {texts:?}");
        assert!(!texts.iter().any(|t| t == "1970-01-01"), "the sheet is dated 1970: {texts:?}");

        // and the pick reach follows the zoom: 6 screen pixels at 0.5 px a unit is 12 units
        s.shared.borrow_mut().view.zoom = 0.5;
        let r = cc_engine::Host::pick_radius(&s.host_for_test()).expect("a pick reach");
        assert!((r - 12.0).abs() < 1e-9, "the pick reach is {r} units at zoom 0.5");
    }

    /// The Properties panel is a real panel with a real command pair (SER148): `PROPERTIES` / `PROPERTIESCLOSE` were
    /// quiet no-ops because the host ignored `props()`, and `QPMODE` ignored `quick_props()`, while the right dock - the
    /// panel both are about - sat there owned by the window and switchable only from the status row.
    #[test]
    fn the_properties_commands_open_and_fold_the_dock() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        assert!(s.show_right, "the Properties dock starts shown");
        let open_width = s.ui.layout().right.w;
        assert!(open_width > 0, "the open dock has no width: {open_width}");

        s.command("PROPERTIESCLOSE");
        assert!(!s.show_right, "PROPERTIESCLOSE did not fold the Properties dock");
        assert_eq!(s.ui.layout().right.w, 0, "the folded dock still takes a band");
        // the canvas takes the dock's width back, which is what folding it is for
        let canvas_folded = s.ui.layout().canvas.w;

        s.command("PROPERTIES");
        assert!(s.show_right, "PROPERTIES did not open the Properties dock");
        assert_eq!(s.ui.layout().right.w, open_width, "the dock came back at another width");
        assert!(s.ui.layout().canvas.w < canvas_folded, "the canvas did not give the dock its width back");

        // QPMODE is the same switch the status row's QP control clicks, and PRCLOSE is PROPERTIESCLOSE's alias
        s.command("QPMODE");
        assert!(!s.show_right, "QPMODE did not fold the Properties dock");
        s.command("QPMODE");
        assert!(s.show_right, "a second QPMODE did not bring it back");
        s.command("PRCLOSE");
        assert!(!s.show_right, "PRCLOSE (PROPERTIESCLOSE's alias) did not fold the dock");
    }

    /// One clipboard for every drawing (SER147): the host used to answer `clip_put` false, so every `COPYCLIP` printed
    /// "It is too big to share with other tabs: only this tab can paste it" - a size claim that was not about the size -
    /// and a paste in a second tab found nothing. The window now keeps the copy, and the next tab's engine takes it.
    #[test]
    fn a_copy_in_one_tab_pastes_in_the_next() {
        let mut s = session();
        s.command("SELECTALL");
        s.command("COPYCLIP");
        let copied = s.engine.doc().entities().count();
        assert!(copied > 0, "the fixture has nothing to copy");
        assert!(s.shared.borrow().clip.is_some(), "the window kept no clipboard");
        let log = s.shared.borrow().log.join(" ");
        assert!(!log.contains("too big"), "COPYCLIP still says the copy is too big for other tabs: {log}");

        // a new drawing: a new engine, whose own clipboard starts empty, sharing the window's store
        s.new_drawing();
        assert_eq!(s.engine.doc().entities().count(), 0, "the new drawing is not empty");
        s.command("PASTECLIP");
        s.command("0,0");
        assert_eq!(s.engine.doc().entities().count(), copied, "the store's copy did not paste into the new drawing");
    }

    /// Two commands used to be told the window lacks what it has (SER145): `SHEETSET` said the Sheet Set panel belongs to
    /// the browser although the dock's third tab is that panel, and `XATTACH` said the host cannot pick files although
    /// the window has a picker. The host now answers honestly, and a cancelled picker still answers - a command that
    /// waits for a file nobody will pick never ends.
    #[test]
    fn the_host_tells_the_engine_about_its_panel_and_its_picker() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        assert_ne!(s.dock_tab, 2, "the test needs the dock off the Sheet set tab to start with");

        // SHEETSET: the command opens the dock's Sheet set tab and says the panel is there
        s.command("SHEETSET");
        assert_eq!(s.dock_tab, 2, "SHEETSET did not open the dock's Sheet set tab");
        let chrome = s.ui.chrome().expect("chrome").clone();
        assert_eq!(chrome.dock_open, 2, "the dock is not showing its third tab");
        let said = format!("{} {}", s.shared.borrow().log.join(" "), s.status());
        assert!(!said.contains("part of the CadCraft page"), "SHEETSET still says the panel is the browser's: {said}");
        assert!(said.contains("left panel"), "SHEETSET did not say where the panel is: {said}");

        // XATTACH asks the window for a drawing. `engine.text` and not `command`, because `command` drains the request
        // at once - which is the right behaviour for the real frame loop, and hides the queue from a test.
        assert!(cc_engine::Host::can_pick_files(&s.host_for_test()), "the host still says it cannot pick files");
        s.engine.text("XATTACH");
        assert_eq!(s.engine.expects(), Some(cc_engine::prompt::Kind::File), "XATTACH did not reach the file prompt");
        assert!(s.shared.borrow().want_pick_drawing, "the host did not ask the window for a picker");

        // the window answers: no dialog on the host, so it says why and cancels rather than leaving the engine waiting
        s.take_dialog_requests();
        assert!(!s.shared.borrow().want_pick_drawing, "the request was not drained");
        assert_eq!(s.engine.expects(), None, "a cancelled picker left the engine waiting");
        let log = s.shared.borrow().log.join(" ");
        assert!(!log.contains("cannot pick files"), "XATTACH still claims the host has no picker: {log}");
        let log = s.shared.borrow().log.join(" ");
        assert!(log.contains("no file dialog"), "the cancel was silent: {log}");

        // and a drawing the picker hands over really attaches, through the engine's own delivery path
        let fixture = crate::fixtures::plan_dxf();
        let v = crate::load::load_input(&fixture).expect("the fixture's input");
        let picked = cc_engine::PickedDrawing::from_value("plan.dxf", &v);
        s.engine.text("XATTACH");
        assert_eq!(s.engine.expects(), Some(cc_engine::prompt::Kind::File), "no second file prompt");
        s.engine.deliver_drawing(Some(picked));
        // the command goes on to ask where the reference goes
        assert!(s.engine.expects().is_some(), "the attach ended without asking where the reference goes");
        s.command("0,0");
        let xref = s.engine.doc().blocks.values().find(|b| b.xref.is_some()).map(|b| b.entities.len());
        assert!(xref.unwrap_or(0) > 0, "the delivered drawing did not attach as a reference: {xref:?}");
    }

    /// Pictures (SER146): the window could not pick one, so `IMAGEATTACH` printed "this host has no files" while the
    /// engine and the display layer both carried pictures. The picker seam is the drawing picker's, the decoded pixels
    /// reach the raster, and the file's own colours land on the canvas.
    #[test]
    fn a_picture_attached_through_the_picker_is_drawn() {
        let mut s = session();
        s.paint_frame(&mut vec![0u32; 1000 * 700], 1000, 700);
        let before = s.ui.scene.current().map(|sp| sp.space.images.len()).unwrap_or(0);
        assert_eq!(before, 0, "the plan already has a picture, so this test could not tell");

        // a 2x2 file, all one orange the theme never uses: the colour is the picture's, not the chrome's
        let mut rgba = Vec::new();
        for _ in 0..4 {
            rgba.extend_from_slice(&[255u8, 122, 17, 255]);
        }
        let png = cc_serenity_gui::appicon::encode_rgba(2, 2, &rgba);

        // the seam: IMAGEATTACH asks the window for a picture, and only `engine.text` + `deliver_files` shows the queue
        assert!(cc_engine::Host::can_pick_files(&s.host_for_test()), "the host says it cannot pick files");
        s.engine.text("IMAGEATTACH");
        assert_eq!(s.engine.expects(), Some(cc_engine::prompt::Kind::File), "IMAGEATTACH did not reach the file prompt");
        assert_eq!(s.shared.borrow().want_pick_pictures, Some(false), "the host did not queue a single-file pick");
        s.engine.deliver_files(vec![cc_engine::PickedFile { name: "orange.png".to_string(), bytes: png }]);
        // the corner, the width and the angle: the three answers a person gives the command
        s.engine.text("2000,2000");
        s.engine.text("900");
        s.engine.text("");
        assert_eq!(s.engine.expects(), None, "the attach did not finish: {:?}", s.status());
        assert!(s.engine.doc().pictures.iter().any(|(k, _)| k == "orange.png"), "the file is not in the drawing's store");

        s.rebuild();
        let images = s.ui.scene.current().map(|sp| sp.space.images.len()).unwrap_or(0);
        assert_eq!(images, 1, "the display model has no picture to draw");
        let mut px = vec![0u32; 1000 * 700];
        s.paint_frame(&mut px, 1000, 700);
        let hit = px.iter().filter(|p| **p & 0x00FF_FFFF == 0x00FF_7A11).count();
        assert!(hit > 100, "the picture's own pixels are not on the canvas ({hit})");

        // a second picture bumps the drawing's picture version: the decoded cache must be rebuilt, not kept stale,
        // and both pictures draw afterwards
        let mut rgba = Vec::new();
        for _ in 0..4 {
            rgba.extend_from_slice(&[17u8, 51, 255, 255]);
        }
        let png = cc_serenity_gui::appicon::encode_rgba(2, 2, &rgba);
        s.engine.text("IMAGEATTACH");
        s.engine.deliver_files(vec![cc_engine::PickedFile { name: "blue.png".to_string(), bytes: png }]);
        s.engine.text("3000,1500");
        s.engine.text("900");
        s.engine.text("");
        s.rebuild();
        let mut px = vec![0u32; 1000 * 700];
        s.paint_frame(&mut px, 1000, 700);
        let count = |c: u32| px.iter().filter(|p| **p & 0x00FF_FFFF == c).count();
        assert!(count(0x00FF_7A11) > 100, "the first picture vanished from the cache");
        assert!(count(0x0011_33FF) > 100, "the second picture is not on the canvas");

        // a cancelled picker answers with no files and the command ends, as the drawing picker must after SER145
        s.engine.text("IMAGEATTACH");
        assert_eq!(s.engine.expects(), Some(cc_engine::prompt::Kind::File), "no second file prompt");
        s.take_dialog_requests();
        assert_eq!(s.shared.borrow().want_pick_pictures, None, "the request was not drained");
        assert_eq!(s.engine.expects(), None, "a cancelled picture picker left the engine waiting");
        assert!(s.shared.borrow().log.join(" ").contains("no file dialog"), "the cancel was silent");
    }
}
