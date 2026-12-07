//! CadCraft's SerenityOS frontend, rung 2: one LibGUI window with the drawing rasterised by the CPU.
//!
//! Three layers, each with one job:
//!
//! * [`view`]: world ↔ window transform (pan, zoom, fit). Platform-free, unit-tested on the host.
//! * [`raster`]: the geometry [`cc_render::build_geometry`] produces → `0xAARRGGBB` pixels. Also platform-free
//!   and unit-tested here, so the pixels the window shows are checked without a SerenityOS machine.
//! * [`ffi`]: the C ABI to `ports/serenity/gui-shim/ccgui.cpp`, which owns the window (LibGUI) and copies each
//!   frame into a `Gfx::Bitmap`. The only `unsafe` in the crate, and it is not built on other targets.
//!
//! What rung 2 deliberately does not do: text (it lives in `Space::batches`, not in the geometry), images,
//! multiple spaces or sheets, tools and hit-testing, the command palette. Rung 3 work; see
//! `ports/serenity/README.md`. What it does do is the whole chain a real window needs: a drawing in, pixels
//! out, and pan/zoom/resize re-rendering from the same geometry the GPU frontend uses.

pub mod appicon;
pub mod chrome;
pub mod commands;
pub mod font;
pub mod icons;
pub mod panes;
pub mod raster;
pub mod text;
pub mod view;

use std::collections::HashMap;
use std::rc::Rc;

use cc_drawing::{Bounds, Space};
use cc_render::SpaceGeometry;

/// One space of a drawing with the geometry built for it once (`build_geometry`), reused for every frame.
#[derive(Debug)]
pub struct SceneSpace {
    pub space: Space,
    pub geometry: SpaceGeometry,
}

impl SceneSpace {
    pub fn new(space: Space) -> SceneSpace {
        let geometry = cc_render::build_geometry(&space);
        SceneSpace { space, geometry }
    }
}

/// What the window can show: the spaces of one drawing and an optional overlay.
#[derive(Debug, Default)]
pub struct Scene {
    pub spaces: Vec<SceneSpace>,
    /// which space is on screen
    pub index: usize,
}

impl Scene {
    pub fn new(spaces: Vec<SceneSpace>) -> Scene {
        Scene { spaces, index: 0 }
    }

    pub fn current(&self) -> Option<&SceneSpace> {
        self.spaces.get(self.index).or_else(|| self.spaces.first())
    }

    /// The bounds of the space on screen (empty when there is nothing to show).
    pub fn bounds(&self) -> Bounds {
        // a sheet fits to its paper: the layout's own linework (a border, a title block) would otherwise decide the
        // view, and an empty sheet would have no bounds at all
        self.current().map(|s| s.space.paper.unwrap_or(s.space.bounds)).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.current().is_none()
    }

    /// A drawing (from the engine, or any other producer of `cc_drawing::Drawing`) as a scene: one `SceneSpace`
    /// per space, geometry built once here rather than per frame.
    pub fn from_drawing(drawing: &cc_drawing::Drawing) -> Scene {
        Scene::new(drawing.spaces.iter().cloned().map(SceneSpace::new).collect())
    }

    /// Put space `index` on screen (clamped; index 0 is the model space).
    pub fn select(&mut self, index: usize) {
        if !self.spaces.is_empty() {
            self.index = index.min(self.spaces.len() - 1);
        }
    }
}

/// What the window drives. The C++ shim only knows one context pointer, so everything the window sends — a paint,
/// a pointer event, a key, a resize — goes through this trait.
///
/// [`Ui`] implements it (the whole viewer), and an app that owns more than the viewer — rung 5: the engine, a
/// command line, a document that changes under it — implements it on its own type and keeps the [`Ui`] inside.
pub trait App {
    fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize);
    fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32);
    fn wheel(&mut self, dx: i32, dy: i32, x: f64, y: f64);
    /// A key press. `mods` is the shim's modifier bitmask (1 shift, 2 ctrl, 4 alt, 8 super), so an app can have
    /// chords without the window inventing a key space.
    fn key(&mut self, key: i32, mods: i32);
    fn resize(&mut self, width: usize, height: usize);
}

impl App for Ui {
    fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        Ui::paint(self, pixels, width, height);
    }
    fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32) {
        Ui::pointer(self, kind, x, y, buttons);
    }
    fn wheel(&mut self, dx: i32, dy: i32, x: f64, y: f64) {
        Ui::wheel(self, dx, dy, x, y);
    }
    fn key(&mut self, key: i32, mods: i32) {
        Ui::key(self, key, mods);
    }
    fn resize(&mut self, width: usize, height: usize) {
        self.resize(width, height);
    }
}

/// The split-screen state (`SER126`): which layout, where the divider is, which pane is the live one, and the view
/// each of the other panes is looking through. The active pane's view is `Ui::view`, so everything that already reads
/// the camera keeps working; a pane here is its rectangle plus a view for the panes that are not live.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitPanes {
    pub layout: String,
    pub split: f64,
    pub active: usize,
    /// one view per pane; the active pane's entry is not read (its view is `Ui::view`)
    pub views: Vec<view::View>,
    /// the divider being dragged: true when it is the vertical one
    pub dragging: Option<bool>,
}

impl SplitPanes {
    /// A split of `layout`, every pane looking at the same place.
    pub fn new(layout: &str, view: view::View) -> SplitPanes {
        SplitPanes { layout: layout.to_string(), split: 0.5, active: 0, views: vec![view; panes::count(layout)], dragging: None }
    }
}

/// The interaction state of the window: what is shown, where the camera is, and the last pointer position
/// while a drag is in progress.
#[derive(Debug)]
pub struct Ui {
    pub scene: Scene,
    /// drawn over the document: the engine's rubber band and the selection highlight (rung 6)
    overlay: Option<Space>,
    /// drawn on top of everything but the strip: the layers panel
    panel: Option<raster::Panel>,
    /// the window's bands (menu, ribbon, docks, tabs, command, status). `None` keeps the bare viewer.
    chrome: Option<chrome::Chrome>,
    /// the canvas grid, on unless the status row's Grid toggle turns it off
    grid: bool,
    /// a selection window being dragged, in pixels: (x0, y0, x1, y1)
    rubber: Option<(f64, f64, f64, f64)>,
    /// the window's band sizes, so a collapsed dock is simply a dock of width zero (`SER134`)
    metrics: crate::chrome::Metrics,
    /// A lasso being dragged (`SER132`): the pointer's path in screen pixels, drawn instead of the rectangle, because a
    /// freehand path cannot be described by a box.
    lasso: Option<Vec<(f64, f64)>>,
    /// the object snap the next click would take: where, in pixels, and which kind ("end", "mid", ...)
    snap_marker: Option<(f64, f64, String)>,
    /// the selected object's grips, in pixels: (x, y, is the one being dragged)
    grips: Vec<(f64, f64, bool)>,
    /// draw the drawing's lineweights (the status row's LWT)
    lwt: bool,
    /// the chrome's palette (light), separate from the drawing's (dark)
    chrome_theme: chrome::ChromeTheme,
    pub view: view::View,
    /// the split screen, when the drawing area is cut into panes (SER126)
    pub panes: Option<SplitPanes>,
    pub theme: raster::Theme,
    /// the pointer buttons currently down (bit0 primary, bit1 secondary, bit2 middle)
    buttons: i32,
    /// the last pointer position while dragging
    drag: Option<(f64, f64)>,
    /// the window size the last frame was drawn at
    size: (usize, usize),
    /// pan/zoom happened since the last paint
    dirty: bool,
    /// a status line for the window title or the shell (rung 3 draws it in the window)
    pub status: String,
    /// set by the app when the engine has something to say (rung 5): it replaces the viewer's own status text
    status_line: Option<String>,
    /// decoded pictures, by the name the drawing gives the file (`SER146`): the app decodes them (it owns the file
    /// formats), the raster draws them under each space's linework
    pictures: HashMap<String, Rc<raster::Picture>>,
}

impl Ui {
    pub fn new(scene: Scene) -> Ui {
        let mut ui = Ui {
            scene,
            panes: None,
            overlay: None,
            panel: None,
            chrome: None,
            grid: true,
            rubber: None,
            metrics: crate::chrome::Metrics::default(),
            lasso: None,
            snap_marker: None,
            grips: Vec::new(),
            lwt: false,
            chrome_theme: chrome::ChromeTheme::default(),
            view: view::View::default(),
            theme: raster::Theme::default(),
            buttons: 0,
            drag: None,
            size: (0, 0),
            dirty: true,
            status: String::new(),
            status_line: None,
            pictures: HashMap::new(),
        };
        ui.fit();
        ui
    }

    /// Fit the drawing into the current window size.
    pub fn fit(&mut self) {
        // the drawing fits the *canvas*: fitting the whole window would push the plan under the docks
        let r = self.canvas_rect();
        let (w, h) = (r.w as f64, r.h as f64);
        if w > 0.0 && h > 0.0 {
            self.view = view::View::fit(&self.scene.bounds(), w, h);
        }
    }

    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    pub fn take_dirty(&mut self) -> bool {
        let dirty = self.dirty;
        self.dirty = false;
        dirty
    }

    /// Resize the window's drawing area (a resize always repaints and refits if the view was empty).
    pub fn resize(&mut self, width: usize, height: usize) {
        if width == self.size.0 && height == self.size.1 {
            return;
        }
        let first = self.size == (0, 0);
        self.size = (width, height);
        if first {
            self.fit();
        }
        self.dirty = true;
    }

    /// Draw one frame into `pixels`. A buffer shorter than `width * height` draws less, never panics: it comes
    /// over FFI from the C++ shim, so its length is not something this side can assume.
    pub fn paint(&mut self, pixels: &mut [u32], width: usize, height: usize) {
        if width == 0 || height == 0 {
            return;
        }
        if self.size != (width, height) {
            self.resize(width, height);
        }
        let mut frame = raster::Frame::new(pixels, width, height);
        // the status row's LWT decides whether the drawing's own lineweights are drawn
        frame.set_lwt(self.lwt);
        frame.clear(self.theme.canvas);
        // with chrome, the drawing lives inside the canvas band and the bands are painted over the rest
        if let Some(c) = &self.chrome {
            let l = self.layout();
            frame.set_canvas(l.canvas.x as f64, l.canvas.y as f64, l.canvas.w as f64, l.canvas.h as f64);
            // the canvas first, then the bands over it, then the drawing inside the band: a zoomed-in plan cannot
            // paint over the docks because the clip drops what falls outside the canvas
            frame.clear_rect(l.canvas.x, l.canvas.y, l.canvas.w, l.canvas.h, self.theme.canvas);
            // the chrome has its own palette: a light grey chrome round the dark canvas, as the mockup has it
            chrome::draw(&mut frame, &l, c, &self.chrome_theme);
            let (cx, cy, cw, ch) = frame.canvas();
            frame.set_clip(cx as i64, cy as i64, cw as i64, ch as i64);
        }
        match &self.panes {
            // split screen: every pane draws the same drawing through its own view, inside its own rectangle, and
            // the live one keeps the camera the rest of the window reads
            Some(p) => {
                let canvas = self.layout().canvas;
                let rects = panes::rects(&p.layout, canvas, p.split);
                let active = p.active.min(rects.len().saturating_sub(1));
                for (i, r) in rects.iter().enumerate() {
                    frame.set_canvas(r.x as f64, r.y as f64, r.w as f64, r.h as f64);
                    frame.set_clip(r.x, r.y, r.w, r.h);
                    let v = if i == active { self.view } else { p.views.get(i).copied().unwrap_or(self.view) };
                    self.draw_scene(&mut frame, v);
                    // every pane is framed, and the live one in the accent colour: which pane the next click and
                    // the crosshair belong to has to be visible without trying one
                    frame.stroke_rect(r.x, r.y, r.w, r.h, if i == active { self.theme.accent } else { self.theme.ruler });
                }
                if let Some(r) = rects.get(active) {
                    // the overlay, the grips and the snap marker belong to the live pane
                    frame.set_canvas(r.x as f64, r.y as f64, r.w as f64, r.h as f64);
                    frame.set_clip(r.x, r.y, r.w, r.h);
                }
            }
            None => self.draw_scene(&mut frame, self.view),
        }
        if let Some(overlay) = &self.overlay {
            // the highlight is the same raster path with a theme whose ink is the accent colour: one drawing model,
            // two passes
            let mut theme = self.theme;
            theme.ink = self.theme.accent;
            let geometry = cc_render::build_geometry(overlay);
            raster::draw_space(&mut frame, overlay, &geometry, &self.view, &theme);
            raster::draw_texts(&mut frame, overlay, &self.view, &theme);
        }
        for (gx, gy, dragged) in self.grips.clone() {
            // a 5x5 square: filled when it is the grip being dragged, hollow otherwise
            let (x, y) = (gx.round() as i64 - 2, gy.round() as i64 - 2);
            let colour = self.theme.accent;
            if dragged {
                frame.fill_rect(x, y, 5, 5, colour);
            } else {
                frame.stroke_rect(x, y, 5, 5, colour);
            }
        }
        if let Some((sx, sy, kind)) = self.snap_marker.clone() {
            // the classic marker: a small square round the point, with the kind's name beside it. Drawn in the accent
            // colour so it reads over both the dark canvas and a white sheet.
            let x = sx.round() as i64;
            let y = sy.round() as i64;
            let accent = self.theme.accent;
            let dim = self.theme.ink;
            for (dx, dy) in [(-4i64, -4i64), (4, -4), (-4, 4), (4, 4)] {
                frame.fill_rect(x + dx, y, 1, 1, accent);
                frame.fill_rect(x, y + dy, 1, 1, accent);
            }
            for (dx, dy) in [(-4i64, -4i64), (4, -4), (-4, 4), (4, 4)] {
                frame.fill_rect(x + dx, y + dy, 1, 1, accent);
            }
            if !kind.is_empty() {
                let label = kind.to_uppercase();
                let (tx, ty) = (x + 8, y - 14);
                // a dark backing so the name is readable on the grid as well as on paper
                frame.fill_rect(tx - 2, ty - 2, (label.len() as i64) * 8 + 4, 12, 0x001F1A16);
                frame.text_at(tx as f64, ty as f64, &label, dim, 10.0, false);
            }
        }
        if let Some(path) = &self.lasso {
            // the lasso: the pointer's own path in the accent colour, **dotted**, so the gesture cannot be mistaken for
            // the selection it is about to make - the selected objects are drawn in the same accent, solid, and the two
            // are on screen together whenever something was already selected. Dots every ~3 px along each segment,
            // because the path can be anything from two points to a few hundred.
            let dotted = |frame: &mut crate::raster::Frame<'_>, a: (f64, f64), b: (f64, f64), rgb: u32| {
                let len = (b.0 - a.0).hypot(b.1 - a.1);
                let steps = (len / 3.0).ceil().max(1.0) as i64;
                for i in 0..=steps {
                    let t = i as f64 / steps as f64;
                    frame.fill_rect((a.0 + (b.0 - a.0) * t).round() as i64, (a.1 + (b.1 - a.1) * t).round() as i64, 1, 1, rgb);
                }
            };
            for w in path.windows(2) {
                if let [(x0, y0), (x1, y1)] = w {
                    dotted(&mut frame, (*x0, *y0), (*x1, *y1), self.theme.accent);
                }
            }
            if let (Some(a), Some(b)) = (path.first(), path.last())
                && path.len() > 2
            {
                // the closing edge is dotted too: it is what a person sees before the loop is closed for real
                dotted(&mut frame, (b.0, b.1), (a.0, a.1), self.theme.accent);
            }
        }
        if let Some((x0, y0, x1, y1)) = self.rubber {
            // a selection window: the accent colour, one pixel, with a dim fill so a dense drawing still reads
            let (l, t) = (x0.min(x1) as i64, y0.min(y1) as i64);
            let (w, h) = ((x1 - x0).abs() as i64, (y1 - y0).abs() as i64);
            for y in t..t + h {
                for x in l..l + w {
                    let edge = x == l || y == t || x == l + w - 1 || y == t + h - 1;
                    if edge {
                        frame.fill_rect(x, y, 1, 1, self.theme.accent);
                    }
                }
            }
        }
        // the welcome panel is modal: it goes over the drawing, not under it. On the target the drawing's text is
        // drawn by the window after the pixels, so what the panel covers has to be dropped *before* it is handed over.
        if let Some(c) = &self.chrome {
            frame.clear_clip();
            let l = self.layout();
            if c.welcome.is_some() {
                let w = chrome::welcome_rect(&l);
                text::prune_intersecting((w.x, w.y, w.w, w.h));
            }
            chrome::draw_welcome(&mut frame, &l, c, &self.chrome_theme);
            if c.plot.is_some() {
                let p = chrome::plot_dialog_rect(&l);
                text::prune_intersecting((p.x, p.y, p.w, p.h));
                chrome::draw_plot_dialog(&mut frame, &l, c, &self.chrome_theme);
            }
            if c.settings.is_some() {
                let s = chrome::settings_dialog_rect(&l, c);
                text::prune_intersecting((s.x, s.y, s.w, s.h));
                chrome::draw_settings_dialog(&mut frame, &l, c, &self.chrome_theme);
            }
            if c.help.is_some() {
                let h = chrome::help_panel_rect(&l);
                text::prune_intersecting((h.x, h.y, h.w, h.h));
                chrome::draw_help_panel(&mut frame, &l, c, &self.chrome_theme);
            }
            // the two object-finding dialogs are hit-tested first, so they paint last of the modals
            if c.qs.is_some() {
                let q = chrome::qs_dialog_rect(&l);
                text::prune_intersecting((q.x, q.y, q.w, q.h));
                chrome::draw_qs_dialog(&mut frame, &l, c, &self.chrome_theme);
            }
            if c.find.is_some() {
                let f = chrome::find_dialog_rect(&l);
                text::prune_intersecting((f.x, f.y, f.w, f.h));
                chrome::draw_find_dialog(&mut frame, &l, c, &self.chrome_theme);
            }
            // the suggestion list is a popup over the drawing, drawn after it and under the menus
            if let Some(p) = chrome::palette_rect(&l, c) {
                text::prune_intersecting((p.x, p.y, p.w, p.h));
                chrome::draw_palette(&mut frame, &l, c, &self.chrome_theme);
            }
            // a question about losing work goes over everything else
            if c.ask.is_some() {
                let a = chrome::ask_dialog_rect(&l);
                text::prune_intersecting((a.x, a.y, a.w, a.h));
                chrome::draw_ask_dialog(&mut frame, &l, c, &self.chrome_theme);
            }
            if let Some(open) = c.menu_open
                && let Some(r) = chrome::menu_dropdown_rect(&l, c, open)
            {
                text::prune_intersecting((r.x, r.y, r.w, r.h));
            }
            // the menu popup goes over the modal: it is the topmost thing in the window
            chrome::draw_menu(&mut frame, &l, c, &self.chrome_theme);
        }
        if self.chrome.is_none() {
            // the bare viewer keeps its own status strip; with chrome, the status row is part of it
            if let Some(panel) = &self.panel {
                raster::draw_panel(&mut frame, panel, &self.theme);
            }
            let status = self.status_text();
            raster::status_bar(&mut frame, &status, &self.theme);
        }
        self.dirty = false;
    }

    /// A pointer event from the window. `kind`: 0 move, 1 down, 2 up, 3 leave.
    pub fn pointer(&mut self, kind: i32, x: f64, y: f64, buttons: i32) {
        let (w, h) = (self.size.0 as f64, self.size.1 as f64);
        match kind {
            1 => {
                self.buttons = buttons;
                self.drag = Some((x, y));
            }
            2 => {
                self.buttons = buttons;
                self.drag = None;
            }
            3 => {
                self.buttons = 0;
                self.drag = None;
            }
            _ => {
                self.buttons = buttons;
                if let Some((px, py)) = self.drag {
                    if buttons & 7 != 0 {
                        self.view.pan(x - px, y - py);
                        self.dirty = true;
                    }
                    self.drag = Some((x, y));
                }
            }
        }
        let _ = (w, h);
    }

    /// A wheel event: zoom about the pointer. Positive `dy` is "scroll down" = zoom out.
    pub fn wheel(&mut self, _dx: i32, dy: i32, x: f64, y: f64) {
        if dy == 0 {
            return;
        }
        let (w, h) = (self.size.0 as f64, self.size.1 as f64);
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let factor = if dy > 0 { 1.0 / 1.15 } else { 1.15 };
        self.view.zoom_at(factor, x, y, w, h);
        self.dirty = true;
    }

    /// A key event, as the shim forwards it (ASCII for printable keys, `\t` for Tab).
    ///
    /// The key does not decide anything itself: it looks the command up in `commands::UI_COMMANDS` and dispatches
    /// it, so the window and a future control channel run the same code.
    pub fn key(&mut self, key: i32, _mods: i32) {
        let Some(ch) = char::from_u32(u32::try_from(key).unwrap_or(0)) else {
            return;
        };
        if let Some(cmd) = commands::for_key(ch.to_ascii_lowercase().max(ch)) {
            let _ = commands::dispatch(self, cmd.id);
        }
        self.dirty = true;
    }

    /// What the status strip says: where we are, how far in, and what the keys do.
    pub fn status_text(&self) -> String {
        if let Some(s) = &self.status_line {
            return s.clone();
        }
        let space = self.scene.current().map(|s| s.space.name.clone()).unwrap_or_else(|| "no drawing".to_string());
        format!("{}   {:.0}%   |   F fit   +/- zoom   1 one-to-one   Tab next space   m model", space, self.view.zoom * 100.0)
    }

    /// The geometry drawn over the document (the engine's rubber band and the selection), or `None`.
    pub fn set_overlay(&mut self, space: Option<Space>) {
        self.overlay = space;
        self.dirty = true;
    }

    pub fn overlay(&self) -> Option<&Space> {
        self.overlay.as_ref()
    }

    /// Whether the canvas draws its grid (the status row's Grid toggle).
    pub fn set_grid(&mut self, on: bool) {
        self.grid = on;
        self.dirty = true;
    }

    pub fn grid(&self) -> bool {
        self.grid
    }

    /// The selected object's grips in pixels, the dragged one marked: `None`-like empty list when there is no selection.
    pub fn set_grips(&mut self, grips: Vec<(f64, f64, bool)>) {
        self.grips = grips;
        self.dirty = true;
    }

    /// The grips (for tests, which cannot see the pixels).
    pub fn grips(&self) -> Vec<(f64, f64, bool)> {
        self.grips.clone()
    }

    /// The object snap the next click would take, in pixels, with its kind's name - or `None` for no snap.
    pub fn set_snap_marker(&mut self, marker: Option<(f64, f64, String)>) {
        self.snap_marker = marker;
        self.dirty = true;
    }

    /// The snap marker (for tests, which cannot see the pixels).
    pub fn snap_marker(&self) -> Option<(f64, f64, String)> {
        self.snap_marker.clone()
    }

    /// Draw lineweights or hairlines: the status row's LWT, and what the engine's `LWDISPLAY` sets.
    pub fn set_lwt(&mut self, on: bool) {
        self.lwt = on;
        self.dirty = true;
    }

    /// Whether lineweights are drawn (for tests).
    pub fn lwt(&self) -> bool {
        self.lwt
    }

    /// The selection window being dragged (for tests, which cannot see the pixels).
    pub fn rubber_probe(&self) -> Option<(f64, f64, f64, f64)> {
        self.rubber
    }

    /// The selection window being dragged, in pixels, or `None`.
    pub fn set_lasso(&mut self, lasso: Option<Vec<(f64, f64)>>) {
        self.lasso = lasso;
    }

    /// The lasso path being dragged, if any: what the drawing shows while a freehand selection is in progress.
    pub fn lasso_path(&self) -> Option<&[(f64, f64)]> {
        self.lasso.as_deref()
    }

    pub fn set_rubber(&mut self, rubber: Option<(f64, f64, f64, f64)>) {
        self.rubber = rubber;
        self.dirty = true;
    }

    /// The window's chrome: bands and docks drawn round the canvas. `None` draws the drawing over the whole window.
    pub fn set_chrome(&mut self, chrome: Option<chrome::Chrome>) {
        self.chrome = chrome;
        self.dirty = true;
    }

    pub fn chrome(&self) -> Option<&chrome::Chrome> {
        self.chrome.as_ref()
    }

    /// Where the drawing goes, given the chrome (or the whole window without it).
    pub fn layout(&self) -> chrome::Layout {
        let (w, h) = (self.size.0 as i64, self.size.1 as i64);
        match self.chrome.as_ref() {
            // the classic workspace wraps its toolbar rows and has no ribbon band (S8b); the ribbon keeps one strip
            Some(c) => chrome::layout_for(w, h, self.metrics, c.presentation, chrome::rows_for_tools(c.tools.len(), w)),
            None => chrome::layout(w, h, self.metrics),
        }
    }

    /// The window metrics a layout is made from. A dock that is collapsed is a dock of width zero, so the drawing
    /// takes its space and every rectangle below it moves by itself (`SER134`).
    pub fn metrics(&self) -> crate::chrome::Metrics {
        self.metrics
    }

    pub fn set_metrics(&mut self, metrics: crate::chrome::Metrics) {
        if self.metrics != metrics {
            self.metrics = metrics;
            self.mark_dirty();
        }
    }

    /// The drawing area in pixels, which is what the pointer maps through.
    pub fn canvas_rect(&self) -> chrome::Rect {
        let canvas = self.layout().canvas;
        let Some(p) = &self.panes else { return canvas };
        let rects = panes::rects(&p.layout, canvas, p.split);
        rects.get(p.active.min(rects.len().saturating_sub(1))).copied().unwrap_or(canvas)
    }

    /// Split the drawing area into `layout`'s panes (`VPORTS`): every pane starts on the view the window has now, and
    /// the first one is the live one. A layout this build does not know is one pane.
    pub fn set_panes(&mut self, layout: &str) {
        if panes::count(layout) < 2 {
            self.panes = None;
        } else {
            let view = self.view;
            self.panes = Some(SplitPanes::new(layout, view));
        }
        self.dirty = true;
    }

    /// Back to one view, keeping the camera the live pane had.
    pub fn clear_panes(&mut self) {
        self.panes = None;
        self.dirty = true;
    }

    /// Which pane is the live one (0 when the screen is not split).
    pub fn active_pane(&self) -> usize {
        self.panes.as_ref().map_or(0, |p| p.active)
    }

    /// Which pane a window point is in, if the screen is split.
    pub fn pane_at(&self, x: f64, y: f64) -> Option<usize> {
        let p = self.panes.as_ref()?;
        panes::pane_at(&p.layout, self.layout().canvas, p.split, x, y)
    }

    /// Make pane `i` the live one: the two views change places, so each pane keeps what it was showing.
    pub fn activate_pane(&mut self, i: usize) {
        let Some(p) = self.panes.as_mut() else { return };
        if i >= p.views.len() || i == p.active {
            return;
        }
        let old = p.active;
        let view = self.view;
        if let Some(slot) = p.views.get_mut(old) {
            *slot = view;
        }
        if let Some(v) = p.views.get(i).copied() {
            self.view = v;
        }
        p.active = i;
        self.dirty = true;
    }

    /// LINKVIEWS: make every pane look through the live one's view, and keep doing it after each pan or zoom.
    pub fn link_pane_views(&mut self) {
        let view = self.view;
        if let Some(p) = self.panes.as_mut() {
            p.views.fill(view);
        }
        self.dirty = true;
    }

    /// The divider under a window point, if any: `Some(true)` for the vertical one.
    pub fn divider_at(&self, x: f64, y: f64) -> Option<bool> {
        let p = self.panes.as_ref()?;
        panes::dividers(&p.layout, self.layout().canvas, p.split).into_iter().find(|d| d.rect.contains(x, y)).map(|d| d.vertical)
    }

    /// Drag the divider: the fraction of the canvas it now sits at, clamped away from the edges.
    pub fn drag_divider(&mut self, x: f64, y: f64) {
        let canvas = self.layout().canvas;
        let Some(p) = self.panes.as_mut() else { return };
        let f = if p.dragging == Some(true) {
            (x - canvas.x as f64) / canvas.w.max(1) as f64
        } else {
            (y - canvas.y as f64) / canvas.h.max(1) as f64
        };
        if f.is_finite() {
            p.split = f.clamp(panes::SPLIT_MIN, panes::SPLIT_MAX);
            self.dirty = true;
        }
    }

    /// The drawing itself, through one view, inside whatever canvas the frame is set to: the split screen calls it
    /// once per pane, the ordinary window once.
    fn draw_scene(&self, frame: &mut raster::Frame<'_>, view: view::View) {
        if self.grid && self.chrome.is_some() {
            raster::draw_grid(frame, &view, &self.theme);
        }
        let Some(current) = self.scene.current() else { return };
        if current.space.kind == cc_drawing::SpaceKind::Paper {
            raster::draw_paper(frame, &current.space, &view, &self.theme);
        }
        // a sheet is light, so its ink has to be dark: drawing paper-space linework with the model's light ink
        // makes a title block almost invisible on the paper it was drawn for (measured in the first render)
        let space_theme = if current.space.kind == cc_drawing::SpaceKind::Paper {
            let mut t = self.theme;
            t.ink = 0xFF262626;
            t
        } else {
            self.theme
        };
        // pictures sit under the linework they belong with, and over the sheet they are placed on (`SER146`);
        // one the app has not decoded (a file the drawing names but does not carry) is simply absent
        raster::draw_pictures(frame, &current.space, &view, &self.pictures);
        // a sheet shows the model through its viewports; the sheet's own linework goes on top of that
        if current.space.kind == cc_drawing::SpaceKind::Paper
            && let Some(model) = self.scene.spaces.iter().find(|s| s.space.kind == cc_drawing::SpaceKind::Model)
        {
            raster::draw_viewports(frame, &current.space, &view, &model.space, &model.geometry, &space_theme, &self.pictures);
        }
        raster::draw_space(frame, &current.space, &current.geometry, &view, &space_theme);
        raster::draw_texts(frame, &current.space, &view, &space_theme);
    }

    /// The layers panel drawn over the drawing, or `None` to hide it.
    pub fn set_panel(&mut self, panel: Option<raster::Panel>) {
        self.panel = panel;
        self.dirty = true;
    }

    pub fn panel(&self) -> Option<&raster::Panel> {
        self.panel.as_ref()
    }

    /// Put the app's own line in the status strip (the engine's prompt or last output), or `None` for the default.
    pub fn set_status_line(&mut self, line: Option<String>) {
        self.status_line = line;
        self.dirty = true;
    }

    /// Note that something changed and the window has to repaint.
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Keep a decoded picture for the spaces to draw (`SER146`), by the name the drawing gives the file.
    pub fn set_picture(&mut self, name: &str, pic: raster::Picture) {
        self.pictures.insert(name.to_string(), Rc::new(pic));
        self.dirty = true;
    }

    /// Is this picture already decoded?
    pub fn has_picture(&self, name: &str) -> bool {
        self.pictures.contains_key(name)
    }

    /// The bytes every decoded picture holds, for the app's cache budget.
    pub fn picture_bytes(&self) -> usize {
        self.pictures.values().map(|p| p.bytes()).sum()
    }

    /// Forget every decoded picture (the drawing's picture files changed).
    pub fn clear_pictures(&mut self) {
        if self.pictures.is_empty() {
            return;
        }
        self.pictures.clear();
        self.dirty = true;
    }
}

/// A small drawing to open with no file at hand — the same role `--sample` plays for the CLI. It exercises
/// every geometry kind the raster handles: thin and thick ink lines, a true colour, a fill and a dense polyline.
pub fn demo_scene() -> Scene {
    use cc_drawing::{Batch, Color, Fill, Space, SpaceKind, Text};

    let mut grid = Vec::new();
    for i in 0..=20 {
        let x = f64::from(i) * 5.0;
        grid.push(vec![x, 0.0, x, 60.0]);
        let y = f64::from(i) * 3.0;
        grid.push(vec![0.0, y, 100.0, y]);
    }
    // a circle as one flattened polyline, 128 segments
    let mut circle = Vec::new();
    let (cx, cy, r) = (70.0, 40.0, 12.0);
    for i in 0..=128 {
        let t = f64::from(i) * core::f64::consts::TAU / 128.0;
        circle.push(cx + r * t.cos());
        circle.push(cy + r * t.sin());
    }
    // the building outline, 0.50 mm
    let outline = vec![vec![10.0, 10.0, 40.0, 10.0, 40.0, 30.0, 10.0, 30.0, 10.0, 10.0]; 1];
    let site = vec![0.0, 0.0, 100.0, 0.0, 100.0, 60.0, 0.0, 60.0, 0.0, 0.0];
    // a diagonal at a heavy weight
    let heavy = vec![vec![0.0, 0.0, 100.0, 60.0]];

    let space = Space {
        key: "model".to_string(),
        name: "Model".to_string(),
        kind: SpaceKind::Model,
        batches: vec![
            Batch { layer: "GRID".to_string(), color: Color::Rgb(0x3A4A5A), lw: 0.0, lines: grid, fills: Vec::new(), texts: Vec::new() },
            Batch {
                layer: "FILL".to_string(),
                color: Color::Rgb(0x2E6B3A),
                lw: 0.0,
                lines: Vec::new(),
                fills: vec![Fill { rings: vec![vec![10.0, 10.0, 40.0, 10.0, 40.0, 30.0, 10.0, 30.0, 10.0, 10.0]], pattern: false }],
                texts: Vec::new(),
            },
            Batch { layer: "0".to_string(), color: Color::Ink, lw: 0.25, lines: vec![site, circle], fills: Vec::new(), texts: Vec::new() },
            Batch { layer: "WALLS".to_string(), color: Color::Ink, lw: 0.5, lines: outline, fills: Vec::new(), texts: Vec::new() },
            Batch { layer: "AXIS".to_string(), color: Color::Rgb(0xD05050), lw: 0.35, lines: heavy, fills: Vec::new(), texts: Vec::new() },
            // annotations: the raster's own 5x7 font, at drawing heights (2.5 mm labels, one bigger title)
            Batch {
                layer: "TEXT".to_string(),
                color: Color::Ink,
                lw: 0.0,
                lines: Vec::new(),
                fills: Vec::new(),
                texts: vec![
                    Text { x: 2.0, y: 57.5, h: 3.5, rot: 0.0, s: "SITE PLAN 1:100".to_string(), ha: 0, va: 3, mirror: false },
                    Text { x: 25.0, y: 37.0, h: 2.5, rot: 0.0, s: "BUILDING A 30.0 x 20.0".to_string(), ha: 1, va: 1, mirror: false },
                    Text { x: 25.0, y: 6.0, h: 2.5, rot: 0.0, s: "AREA 600 m2".to_string(), ha: 1, va: 1, mirror: false },
                    Text { x: 70.0, y: 24.0, h: 2.5, rot: 0.0, s: "TANK R12".to_string(), ha: 1, va: 1, mirror: false },
                ],
            },
        ],
        bounds: Bounds { min_x: 0.0, min_y: 0.0, max_x: 100.0, max_y: 60.0 },
        paper: None,
        paper_unit: None,
        viewports: Vec::new(),
        images: Vec::new(),
    };
    Scene::new(vec![SceneSpace::new(space)])
}

#[cfg(target_os = "serenity")]
pub mod ffi;

#[cfg(target_os = "serenity")]
pub use ffi::run;

/// Ask the window to repaint (a no-op on a host build, where there is no window).
pub fn invalidate() {
    #[cfg(target_os = "serenity")]
    ffi::invalidate();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::Theme;

    fn demo_space() -> Space {
        cc_drawing::Space {
            key: "model".to_string(),
            name: "Model".to_string(),
            kind: cc_drawing::SpaceKind::Model,
            batches: vec![cc_drawing::Batch {
                layer: "0".to_string(),
                color: cc_drawing::Color::Ink,
                lw: 0.25,
                lines: vec![vec![0.0, 0.0, 100.0, 0.0], vec![0.0, 0.0, 0.0, 100.0]],
                fills: Vec::new(),
                texts: Vec::new(),
            }],
            bounds: Bounds { min_x: 0.0, min_y: 0.0, max_x: 100.0, max_y: 100.0 },
            paper: None,
            paper_unit: None,
            viewports: Vec::new(),
            images: Vec::new(),
        }
    }

    #[test]
    fn a_frame_of_a_drawing_has_pixels_in_it() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        let mut px = vec![0u32; 320 * 200];
        ui.paint(&mut px, 320, 200);
        let theme: Theme = ui.theme;
        assert!(px.iter().any(|p| *p != theme.canvas), "nothing was drawn");
    }

    #[test]
    fn an_empty_scene_paints_only_the_canvas_and_the_status_strip() {
        // the strip's text must be *drawn*, and on SerenityOS text is recorded for the window's painter by default
        let (records, rotated) = (crate::text::records_runs(), crate::text::records_rotated());
        crate::text::set_recording(false);
        crate::text::set_recording_rotated(false);
        let (w, h) = (200usize, 200usize);
        let mut ui = Ui::new(Scene::default());
        let mut px = vec![0u32; w * h];
        ui.paint(&mut px, w, h);
        let theme = ui.theme;
        // everything above the 22 px status strip is untouched canvas
        let above = &px[..(h - 22) * w];
        assert!(above.iter().all(|p| *p == theme.canvas), "the drawing area is not clean");
        // and the strip itself is drawn (it says so, rather than being an empty band)
        let strip = &px[(h - 22) * w..];
        assert!(strip.contains(&theme.ruler), "no status strip");
        assert!(strip.contains(&theme.ink), "the strip has no text");
        crate::text::set_recording(records);
        crate::text::set_recording_rotated(rotated);
    }

    #[test]
    fn a_drag_pans_and_the_zoom_stays_put() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        ui.resize(800, 600);
        let (cx, cy, zoom) = (ui.view.cx, ui.view.cy, ui.view.zoom);
        ui.pointer(1, 400.0, 300.0, 1); // down at the centre
        ui.pointer(0, 500.0, 260.0, 1); // drag right and up
        ui.pointer(2, 500.0, 260.0, 0); // up
        assert!(ui.dirty, "a pan must schedule a repaint");
        assert!((ui.view.zoom - zoom).abs() < 1e-12, "panning changed the zoom");
        // "grab the paper": the drawing follows the pointer, so dragging right moves the camera left and dragging
        // up moves it down - in this view's convention (screen y down, centre cy) that is cx and cy both smaller.
        assert!(ui.view.cx < cx, "camera did not follow the drag horizontally: {} vs {cx}", ui.view.cx);
        assert!(ui.view.cy < cy, "camera did not follow the drag vertically: {} vs {cy}", ui.view.cy);
    }

    #[test]
    fn a_move_without_a_button_does_not_pan() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        ui.resize(800, 600);
        let (cx, cy) = (ui.view.cx, ui.view.cy);
        ui.pointer(0, 100.0, 100.0, 0); // hover, no button held
        ui.pointer(0, 700.0, 500.0, 0);
        assert!((ui.view.cx - cx).abs() < 1e-12 && (ui.view.cy - cy).abs() < 1e-12, "hovering panned the view");
    }

    #[test]
    fn the_wheel_zooms_about_the_pointer_and_keeps_that_point_still() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        ui.resize(800, 600);
        let (px, py) = (640.0, 180.0);
        let before = ui.view.to_world(px, py, 800.0, 600.0);
        ui.wheel(0, -1, px, py);
        assert!(ui.view.zoom > 1e-9);
        let after = ui.view.to_world(px, py, 800.0, 600.0);
        assert!((before.0 - after.0).abs() < 1e-6 && (before.1 - after.1).abs() < 1e-6, "{before:?} vs {after:?}");
    }

    #[test]
    fn a_zero_scroll_does_not_touch_the_view() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        ui.resize(800, 600);
        let z = ui.view.zoom;
        ui.wheel(0, 0, 400.0, 300.0);
        assert!((ui.view.zoom - z).abs() < 1e-12, "a zero scroll zoomed");
    }

    #[test]
    fn the_first_frame_fits_the_drawing_and_a_resize_keeps_it_visible() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        let mut px = vec![0u32; 300 * 300];
        ui.paint(&mut px, 300, 300);
        let zoom_300 = ui.view.zoom;
        let mut px2 = vec![0u32; 600 * 600];
        ui.paint(&mut px2, 600, 600);
        // the first size wins: the view is fitted at the first paint, not refitted on every resize
        assert!((ui.view.zoom - zoom_300).abs() < 1e-9);
    }

    #[test]
    fn a_drag_pans_the_view_and_a_wheel_zooms_it() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        let mut px = vec![0u32; 200 * 200];
        ui.paint(&mut px, 200, 200);
        let before = ui.view;
        ui.pointer(1, 50.0, 50.0, 1);
        ui.pointer(0, 80.0, 60.0, 1);
        ui.pointer(2, 80.0, 60.0, 0);
        assert!((ui.view.cx - before.cx).abs() > 1e-9 || (ui.view.cy - before.cy).abs() > 1e-9);
        let zoomed = ui.view.zoom;
        ui.wheel(0, -1, 100.0, 100.0);
        assert!(ui.view.zoom > zoomed);
    }

    #[test]
    fn a_short_pixel_buffer_is_not_a_panic() {
        let mut ui = Ui::new(Scene::new(vec![SceneSpace::new(demo_space())]));
        let mut px = vec![0u32; 4];
        ui.paint(&mut px, 200, 200);
    }
}
