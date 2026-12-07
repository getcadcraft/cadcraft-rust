//! The engine's `Host`, backed by the window.
//!
//! The engine is a command interpreter that talks to its frontend through `cc_engine::Host`: it prints, it prompts,
//! it asks where the cursor is, which objects are selected, what is under a point, and it asks for the view to move.
//! Rung 4 left the window with its own little command table; this is the other half — the real engine behind it, so
//! typing `LINE` reaches the same code the CLI and the browser build run.
//!
//! Two channels out of the host, because the app needs the state without owning the trait object:
//!
//! * `Shared` — prompt, log, cursor and selection, so the status strip can show what the engine is asking for.
//! * `Rc<RefCell<Ui>>` — the view itself, because `ZOOM` moves it.

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;

/// The words the engine prints: 0.5's English catalog (the frozen file) with the 0.12.1 additions this port grew laid
/// over it. The window is English-only (no language switch), and an empty catalog would print the key names.
/// The catalogue the engine resolves labels against, assembled the way the app does it (0.5's `en.json` plus the
/// 0.12.1 overlay). Only the host's tests build an engine by hand; the window asks `catalog()` in the session, so a
/// non-test build has no reader.
#[cfg_attr(not(test), allow(dead_code))]
fn serenity_lang() -> serde_json::Value {
    let mut map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("../../../assets/lang/cadcraft/en.json")).unwrap_or_default();
    if let Ok(extra) =
        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(include_str!("../../../assets/lang/cadcraft/0.12.1/en.json"))
    {
        for (k, v) in extra {
            map.insert(k, v);
        }
    }
    serde_json::Value::Object(map)
}
use cc_cad::entity::Entity;
use cc_cad_geom::geom::Bounds;
use cc_engine::Host;
use cc_geom::P2;

/// How close a click must be to an entity to select it, in screen pixels.
const PICK_PIXELS: f64 = 6.0;

/// The pick tolerance in drawing units at a zoom: the same conversion `pick_at` makes, for the window's own
/// candidate list (selection cycling needs the list, not just the nearest).
pub fn pick_radius_units(zoom: f64) -> f64 {
    PICK_PIXELS / zoom.max(1e-9)
}

/// How many printed lines to keep. The window shows the last one and a little history; a drawing session can print
/// thousands, and the host must not grow without bound.
const LOG_LINES: usize = 64;

/// A view move the engine asked for, applied by the app after the command returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ViewRequest {
    Extents,
    Window { a: P2, b: P2, exact: bool },
    By(f64),
}

/// The view, as the engine needs to see it: what is on screen and how big it is in drawing units. Kept as plain
/// numbers so the host never borrows the window (a command must not be able to re-enter it).
#[derive(Clone, Copy, Debug)]
pub struct ViewSnapshot {
    pub zoom: f64,
    /// window size in pixels
    pub width: f64,
    pub height: f64,
    /// the world point at the centre of the window
    pub cx: f64,
    pub cy: f64,
}

impl Default for ViewSnapshot {
    fn default() -> Self {
        ViewSnapshot { zoom: 1.0, width: 0.0, height: 0.0, cx: 0.0, cy: 0.0 }
    }
}

/// What the window needs to know about the engine between commands.
#[derive(Debug, Default)]
pub struct Shared {
    /// the engine's current question ("Specify first point:", "Select objects:")
    pub prompt: String,
    /// where the pointer is in world coordinates
    pub view: ViewSnapshot,
    /// the view the engine sees
    /// the last few things it printed
    pub log: Vec<String>,
    pub cursor: Option<P2>,
    pub selection: Vec<u64>,
    /// the last command's name, for the status strip
    pub command: Option<String>,
    /// view moves requested during the last call, oldest first
    pub view_requests: Vec<ViewRequest>,
    /// lineweight display, as the status row and the engine's LWDISPLAY both see it
    pub lwt: bool,
    /// freehand selection (the engine's LASSOMODE, SER132): a left-drag on empty space draws a lasso instead of a box
    pub lasso: bool,
    /// the Plot dialog's area (SER133/SER135): 0 the sheet, 1 the drawing's extents, 2 the view on screen, 3 a window the
    /// person picked. A sheet is PUBLISH's job; the model areas are made by the window from the same `cc_io_cad::plot`
    /// the browser build uses.
    pub plot_area: usize,
    /// the engine asked for the Sheet Set panel (`Host::sheet_set`, SHEETSET): the window owns the dock
    pub want_sheet_set: bool,
    /// the engine asked for a drawing to attach (`Host::pick_drawing`, XATTACH and XREF Reload): the window owns the
    /// picker
    pub want_pick_drawing: bool,
    /// the engine asked for picture files (`Host::pick_pictures`, IMAGEATTACH and IMAGE): the window owns the picker.
    /// `Some(multiple)` records what the command asked for, for the log line when the platform's picker is single-file
    /// (`SER146`).
    pub want_pick_pictures: Option<bool>,
    /// the clipboard every drawing in this window shares (`Host::clip_put` / `clip_get`, SER147): a copy in one tab is
    /// what another tab pastes. The engine keeps one of its own per drawing; this is the window's cross-drawing half.
    pub clip: Option<cc_engine::clip::Shared>,
    /// PROPERTIES / PROPERTIESCLOSE asked for the Properties dock to open or fold (`SER148`): the window owns the dock,
    /// and a command cannot rearrange it from inside itself
    pub want_props: Option<bool>,
    /// QPMODE asked for the Properties dock's switch (the same one the status row's QP control toggles)
    pub want_quick_props: bool,
    /// drafting toggles the *engine* asked for (setvar ORTHOMODE/SNAPMODE/GRIDMODE): the host cannot touch the window's
    /// own state from inside a command, so the session drains these on the next frame (SER143)
    pub want_toggles: Vec<(String, bool)>,
    /// the rectangle the Window area plots, once one has been picked on the drawing (`Host::plot_window`)
    pub plot_window: Option<cc_cad_geom::geom::Bounds>,
    /// the paper a model area is plotted on (`SER137`): an index into `cc_io_cad::plot::PAPERS`, and landscape/portrait
    pub plot_paper: usize,
    pub plot_portrait: bool,
    /// the plot's scale (`SER141`): 0 fits the area to the page, else an index into `cc_io_cad::plot::scale_list`
    pub plot_scale: usize,
    /// the Plot dialog's last ink ("mono" | "color") and pen width (mm), which PUBLISH plots with
    pub plot_ink: String,
    pub plot_pen: f64,
    /// where a blob goes on a host with no file dialog: a test points this at a directory of its own, so two tests
    /// that publish at once cannot read each other's PDF
    pub blob_dir: Option<String>,
    /// the drafting aids the Settings dialog sets: a fixed grid step in drawing units (0 = automatic), the object-snap
    /// reach in pixels, the polar increment in degrees (0 = off), and the unit name shown with the coordinates
    pub grid_step: f64,
    pub snap_radius_px: f64,
    pub polar_inc: f64,
    pub units: String,
    /// which object snaps are on: a preset index into [`SNAP_PRESETS`], so the marker and the click use the same list
    pub snap_preset: usize,
    /// the engine's rubber band: entities to draw over the document while a command is in progress
    pub preview: Vec<Entity>,
    /// a command asked for a dialog: QSELECT wants the Quick select form, FIND the Find form, PLOT/PRINT/EXPORTPDF the
    /// Plot dialog. The host records the wish (it cannot block the engine inside a command); the session opens the
    /// dialog as soon as the command returns, and clears the flag then.
    pub want_qs: bool,
    pub want_find: bool,
    pub want_plot: bool,
    /// VPORTS asked for a split: the layout to apply once the command is back (SER126)
    pub want_panes: Option<String>,
    /// LINKVIEWS: the panes move together
    pub link_views: bool,
}

/// The object-snap presets the Settings dialog cycles, with their names. "all" is every kind the library knows.
pub const SNAP_PRESETS: [(&str, &[&str]); 4] = [
    ("all", &["end", "mid", "cen", "quad", "int", "perp", "tan", "near", "node", "ins"]),
    ("end,mid", &["end", "mid"]),
    ("end", &["end"]),
    ("off", &[]),
];

impl Shared {
    /// The plot settings start where the engine's own default is (mono, 0.25 mm), so a window that has never opened the
    /// Plot dialog plots exactly as it did before the dialog existed.
    pub fn new() -> Shared {
        Shared {
            plot_ink: "mono".to_string(),
            plot_pen: 0.25,
            grid_step: 0.0,
            snap_radius_px: 10.0,
            polar_inc: 0.0,
            want_sheet_set: false,
            want_pick_drawing: false,
            want_pick_pictures: None,
            clip: None,
            want_props: None,
            want_quick_props: false,
            units: "mm".to_string(),
            snap_preset: 0,
            ..Shared::default()
        }
    }

    /// Add a line to the history. Public because the session prints too: a note that must survive the end of a command
    /// (the prompt line is cleared when one resolves) belongs here, not in the prompt (SER145).
    pub fn print_line(&mut self, s: &str) {
        self.log.push(s.to_string());
        if self.log.len() > LOG_LINES {
            self.log.remove(0);
        }
    }

    /// The line the status strip should show: the engine's prompt if it is asking, else its last output.
    pub fn line(&self) -> String {
        if !self.prompt.is_empty() { self.prompt.clone() } else { self.log.last().cloned().unwrap_or_default() }
    }

    pub fn take_view_requests(&mut self) -> Vec<ViewRequest> {
        core::mem::take(&mut self.view_requests)
    }
}

/// The window as the engine sees it.
pub struct WindowHost {
    pub shared: Rc<RefCell<Shared>>,
}

impl WindowHost {
    pub fn new(shared: Rc<RefCell<Shared>>) -> Self {
        WindowHost { shared }
    }
}

impl Host for WindowHost {
    /// QSELECT: the window has a Quick select dialog, so it answers `true` and opens it once the command returns.
    /// Without this the engine asks the same rule as four questions on the command line, which is what a build with
    /// no dialog gets.
    fn quick_select(&mut self) -> bool {
        self.shared.borrow_mut().want_qs = true;
        true
    }

    /// FIND: the window has a Find and replace dialog.
    fn find_dialog(&mut self) -> bool {
        self.shared.borrow_mut().want_find = true;
        true
    }

    /// VPORTS: the window can split the drawing area into panes (SER126).
    fn has_panes(&self) -> bool {
        true
    }

    fn set_panes(&mut self, layout: &str) {
        // the same wish the dialogs use: a command cannot rearrange the window from inside itself
        self.shared.borrow_mut().want_panes = Some(layout.to_string());
    }

    fn link_views(&self) -> Option<bool> {
        Some(self.shared.borrow().link_views)
    }

    fn set_link_views(&mut self, on: bool) {
        self.shared.borrow_mut().link_views = on;
    }

    /// PLOT (PRINT, EXPORTPDF): the window has a Plot dialog, so typing the command opens it - the same dialog the
    /// File menu and the ribbon's Plot button open. Before this the command printed "plotting needs the app" and did
    /// nothing, while the drawer right above it in the same window worked.
    fn plot(&mut self) -> bool {
        self.shared.borrow_mut().want_plot = true;
        true
    }

    /// SHEETSET: this window's Sheet Set panel is the dock's third tab, so the command opens it. `Some(None)` says the
    /// panel is there and no *set file* is open - the tab lists this drawing's own sheets (SER145).
    fn sheet_set(&mut self) -> Option<Option<String>> {
        self.shared.borrow_mut().want_sheet_set = true;
        Some(None)
    }

    /// XATTACH / XREF Reload: the window has a file picker, so the engine may ask for one.
    fn can_pick_files(&self) -> bool {
        true
    }

    /// The picker itself: queued, because a command runs inside `Engine::command` and the dialog belongs to the frame
    /// loop - the session answers through `Engine::deliver_drawing` (SER145).
    fn pick_drawing(&mut self) -> cc_engine::Pick<Option<cc_engine::PickedDrawing>> {
        self.shared.borrow_mut().want_pick_drawing = true;
        cc_engine::Pick::Later
    }

    /// IMAGEATTACH / IMAGE: the window has a file picker for pictures too; it is queued like a drawing, and the
    /// session answers through `Engine::deliver_files` (`SER146`).
    fn pick_pictures(&mut self, multiple: bool) -> cc_engine::Pick<Vec<cc_engine::PickedFile>> {
        self.shared.borrow_mut().want_pick_pictures = Some(multiple);
        cc_engine::Pick::Later
    }

    /// COPYCLIP / CUTCLIP / COPYBASE: the window keeps one clipboard for every drawing it opens (the browser build's
    /// shared store), so a copy in this tab is what another tab pastes (SER147). `true` says the store took it; before
    /// this the host said `false` and every copy claimed it was "too big to share with other tabs".
    fn clip_put(&mut self, clip: &cc_engine::clip::Clip) -> bool {
        self.shared.borrow_mut().clip = Some(cc_engine::clip::Shared::Clip(clip.clone()));
        true
    }

    fn clip_get(&self) -> Option<cc_engine::clip::Shared> {
        self.shared.borrow().clip.clone()
    }

    /// The time now, in ms since 1970 (`SER149`): the engine itself reads no clock, and a new sheet's title block, a
    /// published PDF's date and SWBOUT's date all ask through here. Before this the host said `None`, so `LAYOUT` stamped
    /// its title block 1970-01-01 and PUBLISH wrote a 1970 PDF date. `SystemTime` is std, which the target has.
    fn now_ms(&self) -> Option<f64> {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs_f64() * 1000.0)
    }

    /// The pick tolerance in drawing units (`BVSHOW` asks for it, `SER149`): the window's clicks use 6 screen pixels,
    /// so the reach is those pixels divided by the zoom. The engine's default 1-unit reach would not follow the window.
    fn pick_radius(&self) -> Option<f64> {
        Some(pick_radius_units(self.shared.borrow().view.zoom))
    }

    /// PROPERTIES: the window's right dock is the Properties panel, so the command opens it (`SER148`).
    fn props(&mut self, open: bool) {
        self.shared.borrow_mut().want_props = Some(open);
    }

    /// QPMODE: the Properties dock's own switch, the same one the status row's QP control clicks (`SER148`).
    fn quick_props(&mut self) {
        self.shared.borrow_mut().want_quick_props = true;
    }

    fn plot_prefs(&self) -> Option<(String, f64)> {
        let shared = self.shared.borrow();
        Some((shared.plot_ink.clone(), shared.plot_pen))
    }

    /// The window can write a file the engine produces (PUBLISH's PDF, COUNT's CSV): `save_blob` puts it somewhere the
    /// person chose, or in the home directory when the platform's dialog is not there to ask.
    fn can_save_blob(&self) -> bool {
        true
    }

    fn save_blob(&mut self, name: &str, data: &[u8], _mime: &str) {
        // the engine names the file ("Drawing1.pdf"); the window decides where it goes
        let clean = name.rsplit('/').next().unwrap_or(name).to_string();
        #[cfg(target_os = "serenity")]
        let target = {
            if !cc_serenity_gui::ffi::gui_ready() {
                // no window, so no save dialog: write to the blob directory the caller named, or the temp directory,
                // which is what the host build does (SER157: a test binary for the target has no GUI)
                let dir = self.shared.borrow().blob_dir.clone();
                let base = dir.map_or_else(std::env::temp_dir, std::path::PathBuf::from);
                Some(base.join(&clean).display().to_string())
            } else {
                let start = std::env::var("HOME").unwrap_or_else(|_| "/home/anon".to_string());
                match cc_serenity_gui::ffi::save_file_dialog("Save as", &start, &clean) {
                    Some(path) => Some(path),
                    // cancelled: the engine still thinks it saved; say so instead of writing somewhere else
                    None => None,
                }
            }
        };
        #[cfg(not(target_os = "serenity"))]
        let target = {
            let dir = self.shared.borrow().blob_dir.clone();
            let base = dir.map_or_else(std::env::temp_dir, std::path::PathBuf::from);
            Some(base.join(&clean).display().to_string())
        };
        let Some(path) = target else {
            self.shared.borrow_mut().prompt = "not saved: no destination chosen".to_string();
            return;
        };
        match std::fs::write(&path, data) {
            Ok(()) => self.shared.borrow_mut().prompt = format!("saved {path} ({} bytes)", data.len()),
            Err(e) => self.shared.borrow_mut().prompt = format!("{path}: {e}"),
        }
    }

    /// The window has a lineweight setting (the status row's LWT), so `LWDISPLAY` can read and flip it instead of
    /// telling the user it is a browser-only command.
    fn lasso(&self) -> Option<bool> {
        Some(self.shared.borrow().lasso)
    }

    fn set_lasso(&mut self, on: bool) {
        self.shared.borrow_mut().lasso = on;
    }

    fn plot_window(&mut self, w: Option<cc_cad_geom::geom::Bounds>) {
        self.shared.borrow_mut().plot_window = w;
    }

    fn lwt(&self) -> Option<bool> {
        Some(self.shared.borrow().lwt)
    }

    fn polar_inc(&self) -> Option<f64> {
        Some(self.shared.borrow().polar_inc.to_radians())
    }

    fn set_polar_inc(&mut self, v: f64) {
        self.shared.borrow_mut().polar_inc = v.to_degrees();
    }

    fn set_toggle(&mut self, name: &str, on: bool) {
        // the engine's `setvar` path sends these keys (`engine/lisp/host.rs` ORTHOMODE/SNAPMODE/GRIDMODE, and
        // `ucscmd.rs` LWDISPLAY). Only `lwt` was answered, so `setvar ORTHOMODE 1` silently did nothing (SER143).
        match name.to_ascii_lowercase().as_str() {
            "lwt" => self.shared.borrow_mut().lwt = on,
            "ortho" => self.shared.borrow_mut().want_toggles.push(("ortho".to_string(), on)),
            "snapgrid" => self.shared.borrow_mut().want_toggles.push(("snap".to_string(), on)),
            "grid" => self.shared.borrow_mut().want_toggles.push(("grid".to_string(), on)),
            _ => {}
        }
    }

    fn print(&mut self, s: &str) {
        self.shared.borrow_mut().print_line(s);
    }

    fn prompt(&mut self, s: &str) {
        self.shared.borrow_mut().prompt = s.to_string();
    }

    fn cursor(&self) -> Option<P2> {
        self.shared.borrow().cursor
    }

    fn selection(&self) -> Vec<u64> {
        self.shared.borrow().selection.clone()
    }

    fn set_selection(&mut self, ids: &[u64]) {
        self.shared.borrow_mut().selection = ids.to_vec();
    }

    fn pick_at(&self, doc: &Doc, p: P2) -> Option<u64> {
        // The tolerance is a *screen* distance -- a click has to land within a few pixels of the line -- so it is
        // converted with the view's zoom. A fixed 0.5 drawing units was unusable at any real zoom: on the sample
        // plan (12% ) one pixel is ~8 units, so a click had to be within 0.06 px of the wall to select it.
        let mut best = None;
        let mut best_d = PICK_PIXELS / self.shared.borrow().view.zoom.max(1e-9);
        for e in doc.entities() {
            // an object on an off or frozen layer is not there as far as a pick is concerned (ui-egui's picker has
            // always done this; without it a hidden layer could still be selected and then edited blind)
            if !doc.visible(e) {
                continue;
            }
            let d = cc_cad_geom::pick::dist_to_entity(e, p, Some(&doc.blocks));
            if d < best_d {
                best_d = d;
                best = e.id;
            }
        }
        best
    }

    fn pick_window(&self, doc: &Doc, w: &Bounds, crossing: bool) -> Vec<u64> {
        doc.entities()
            .filter(|e| doc.visible(e))
            .filter(|e| cc_cad_geom::pick::in_window(e, w, crossing, Some(&doc.blocks)))
            .filter_map(|e| e.id)
            .collect()
    }

    fn preview(&mut self, ents: Vec<Entity>) {
        // kept for the app to draw over the document (rung 6): the engine hands over the rubber band as entities,
        // not as geometry, so the app flattens them with the same `walk_batches` the document uses
        self.shared.borrow_mut().preview = ents;
    }

    fn on_command(&mut self, name: Option<&str>) {
        let mut sh = self.shared.borrow_mut();
        sh.command = name.map(str::to_string);
        if name.is_none() {
            sh.prompt.clear();
        }
    }

    fn zoom_extents(&mut self) {
        self.shared.borrow_mut().view_requests.push(ViewRequest::Extents);
    }

    fn zoom_window(&mut self, a: P2, b: P2, exact: bool) {
        self.shared.borrow_mut().view_requests.push(ViewRequest::Window { a, b, exact });
    }

    fn zoom_previous(&mut self) -> bool {
        // rung 5 keeps one view: ZOOM Previous is honest about that rather than pretending
        false
    }

    fn zoom_by(&mut self, factor: f64) {
        self.shared.borrow_mut().view_requests.push(ViewRequest::By(factor));
    }

    fn view_rect(&self) -> Option<(f64, f64)> {
        let ViewSnapshot { zoom, width, height, .. } = self.shared.borrow().view;
        if width <= 0.0 || height <= 0.0 || zoom <= 0.0 {
            return None;
        }
        Some((width / zoom, height / zoom))
    }

    fn view_center(&self) -> Option<P2> {
        let view = self.shared.borrow().view;
        Some(P2 { x: view.cx, y: view.cy })
    }

    fn view_extents(&self) -> Option<Bounds> {
        let view = self.shared.borrow().view;
        let c = view.cx;
        let cy = view.cy;
        let (rect_w, rect_h) = self.view_rect()?;
        Some(Bounds { min_x: c - rect_w / 2.0, min_y: cy - rect_h / 2.0, max_x: c + rect_w / 2.0, max_y: cy + rect_h / 2.0 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> (WindowHost, Rc<RefCell<Shared>>) {
        let shared = Rc::new(RefCell::new(Shared::default()));
        (WindowHost::new(Rc::clone(&shared)), shared)
    }

    #[test]
    fn print_and_prompt_fill_the_status_line_and_the_log_is_bounded() {
        let (mut h, shared) = host();
        h.print("Regenerating model.");
        assert_eq!(shared.borrow().line(), "Regenerating model.");
        h.prompt("Specify first point:");
        assert_eq!(shared.borrow().line(), "Specify first point:", "the question wins over the last output");
        for i in 0..(LOG_LINES * 2) {
            h.print(&format!("line {i}"));
        }
        assert_eq!(shared.borrow().log.len(), LOG_LINES, "the log grew without bound");
    }

    #[test]
    fn zoom_requests_are_collected_not_applied() {
        let (mut h, shared) = host();
        h.zoom_extents();
        h.zoom_by(2.0);
        let reqs = shared.borrow_mut().take_view_requests();
        assert_eq!(reqs.len(), 2);
        assert!(matches!(reqs[0], ViewRequest::Extents));
        assert!(matches!(reqs[1], ViewRequest::By(f) if (f - 2.0).abs() < 1e-9));
        assert!(shared.borrow_mut().take_view_requests().is_empty(), "requests are taken once");
    }

    #[test]
    fn the_view_reaches_the_engine_as_a_rect_and_a_centre() {
        let (h, shared) = host();
        shared.borrow_mut().view = ViewSnapshot { zoom: 4.0, width: 800.0, height: 600.0, cx: 10.0, cy: -5.0 };
        let (w, hh) = h.view_rect().expect("a sized window has a view");
        assert!((w - 200.0).abs() < 1e-9 && (hh - 150.0).abs() < 1e-9);
        let c = h.view_center().expect("centre");
        assert!((c.x - 10.0).abs() < 1e-9 && (c.y + 5.0).abs() < 1e-9);
        let e = h.view_extents().expect("extents");
        assert!((e.max_x - e.min_x - 200.0).abs() < 1e-9);
        assert!((e.min_x - (10.0 - 100.0)).abs() < 1e-9);
    }

    #[test]
    fn a_click_picks_within_a_few_pixels_of_a_line_not_within_a_fraction_of_one() {
        // a horizontal line at y = 10, from x = 0 to 100, in a window zoomed to 12% (like the sample plan)
        let mut doc = cc_cad::Doc::default();
        // the fixture shape the loaders produce (x1/y1/x2/y2, not p1/p2)
        doc.load(&serde_json::json!({ "layers": [], "entities": [
            { "type": "line", "id": 1, "x1": 0.0, "y1": 10.0, "x2": 100.0, "y2": 10.0, "layer": "0" }
        ]}));
        let (h, shared) = host();
        shared.borrow_mut().view = ViewSnapshot { zoom: 0.12, width: 1024.0, height: 768.0, cx: 50.0, cy: 10.0 };

        // 6 px at 12% is 50 units: a point 20 units above the line is a hit, 60 units is a miss
        assert_eq!(h.pick_at(&doc, P2 { x: 50.0, y: 30.0 }), Some(1), "a click 2.4 px away did not pick");
        assert_eq!(h.pick_at(&doc, P2 { x: 50.0, y: 70.0 }), None, "a click 7 px away picked");
    }

    #[test]
    fn a_hidden_layer_is_not_pickable() {
        let mut doc = cc_cad::Doc::default();
        doc.load(&serde_json::json!({ "layers": [{ "name": "0" }, { "name": "Walls" }], "entities": [
            { "type": "line", "id": 1, "x1": 0.0, "y1": 10.0, "x2": 100.0, "y2": 10.0, "layer": "Walls" }
        ]}));
        let (h, shared) = host();
        shared.borrow_mut().view = ViewSnapshot { zoom: 1.0, width: 800.0, height: 600.0, cx: 50.0, cy: 10.0 };
        let p = P2 { x: 50.0, y: 10.5 };
        assert_eq!(h.pick_at(&doc, p), Some(1), "a visible wall must be pickable");
        doc.change("hide Walls", |d| {
            if let Some(l) = d.layers.get_mut("Walls") {
                l.on = false;
            }
            Ok(())
        })
        .expect("change");
        assert_eq!(h.pick_at(&doc, p), None, "a wall on a hidden layer was pickable");
    }

    #[test]
    fn an_unsized_window_reports_nothing_rather_than_a_zero_rect() {
        let (h, _shared) = host();
        assert!(h.view_rect().is_none(), "an unsized window must not report a 0x0 view");
        assert!(h.view_extents().is_none());
        assert!(h.view_center().is_some(), "the centre is known even before the first resize");
    }

    #[test]
    fn the_engine_accepts_this_host() {
        let (h, shared) = host();
        let mut doc = cc_cad::Doc::default();
        doc.load(&serde_json::json!({ "layers": [], "entities": [] }));
        let mut engine = cc_engine::Engine::new(doc, Box::new(h), cc_engine::Lang::new(&serenity_lang()));
        engine.text("AUDIT");
        // whatever it answers, it went through this host without panicking
        let _ = shared.borrow().line();
    }
}
