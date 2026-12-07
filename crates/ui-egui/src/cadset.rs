//! Settings › CadCraft (0.5's settings.inc, read and kept by cadcraft.js): the cursor's size (crosshair, pick box and
//! how far a click reaches), the paste point, what a click does to the selection (the Properties panel's PICKADD
//! button is the same setting), press and drag (lasso or rectangle, LASSOMODE's setting) and the sheet tabs (full
//! names, or sheet numbers only: sheetnum.js). Words: CadCraft's catalog (`set.*`). Changed through
//! `settings.set {name: "cad.<key>=<value>"}`; kept with the other settings (`settings.json` on the desktop, the
//! browser's storage on the web), as 0.5 keeps `cadcraft.settings` in localStorage.
//!
//! The corner indicator (`corner`): automatic (the default: the axis icon on the Model tab, the view cube on the 3D
//! tab), the view cube, the axis icon (X/Y/Z on the 3D tab), or none — the last three in both places
//! (cadcraft.js `applyCorner`). My tools: mytoolsdlg.rs.

use serde_json::{Value, json};

use crate::UiApp;

/// view.js `CURSOR_SIZES`: (crosshair arm, pick box side, pick reach) in screen px. 0.12.1's fourth choice, "full", is
/// CURSORSIZE 100: the crosshair reaches the drawing's edge (the arm is clipped by the canvas).
pub const CURSOR_SIZES: [(&str, f32, f32, f64); 4] =
    [("small", 20.0, 7.0, 5.0), ("medium", 40.0, 9.0, 6.0), ("large", 90.0, 13.0, 8.0), ("full", 100_000.0, 13.0, 8.0)];

/// What Settings › CadCraft keeps (cadcraft.js `settings` minus the drafting toggles).
#[derive(Clone, Debug, PartialEq)]
pub struct CadSet {
    /// "small" | "medium" | "large"
    pub cursor: String,
    /// a pasted copy hangs from its centre (else its lower-left corner)
    pub paste_center: bool,
    /// a click replaces the selection (else it adds: PICKADD on)
    pub pick_replace: bool,
    /// press and drag draws a rectangle (else a lasso)
    pub lasso_box: bool,
    /// sheet tabs show sheet numbers only
    pub tabs_number: bool,
    /// the corner indicator: "auto" | "cube" | "axes" | "none"
    pub corner: String,
    /// 0.12.1 Toolbar rows: "auto" (wrap to fit) | "2" | "1" (scrolls)
    pub toolbar_rows: String,
    /// the workspace presentation (0.12.1 S8b): "ribbon" (the desktop default) | "classic" (docked toolbar rows, a
    /// text menu bar, the command line at the bottom and the status bar: the SerenityOS window's default)
    pub presentation: String,
    /// Settings › Selection cycling is "List" (`ccCycleList`): a click on overlapping objects shows the list
    pub cycle_list: bool,
    /// the full-screen (edge-to-edge) crosshair switch: `cad.crosshair=on|off`
    pub crosshair: bool,
    /// the interface style choice (`Layouts`: the shared one and this app's own)
    pub layouts: crate::layout::Layouts,
    /// Settings › Hardware specs: share the (preview-only here) report
    pub hw_share: bool,
    /// the one "Don't show this again" list
    pub hidden: crate::layout::Hidden,
    /// 0.12.1's `cc-tours`: the first-run tour may start by itself (Settings › CadCraft › First-drawing tour)
    pub tour_auto: bool,
    /// the remembered answers of "units on import"
    pub import_units: crate::importunits::Store,
    /// the drafting toggles and the object snap kinds (cadcraft.js `settings.grid / ortho / osnap / polar / lwt /
    /// polarInc / kinds`): kept between runs and carried to every drawing opened, as 0.5 keeps them app-wide
    pub draft: Draft,
    /// the lasso setting last handed to the editor (LASSOMODE changes it there)
    pushed_lasso: Option<bool>,
}

/// The drafting toggles 0.5 keeps in `cadcraft.settings` (the status bar's Grid, Ortho, Snap, Polar, LWT and the
/// object snap kinds' list).
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub grid: bool,
    pub ortho: bool,
    pub osnap: bool,
    pub polar: bool,
    pub lwt: bool,
    /// POLARANG's step in degrees (0 < x ≤ 180)
    pub polar_inc: f64,
    /// the kinds on, in the order they were turned on (a JS Set's order)
    pub kinds: Vec<&'static str>,
}

impl Default for Draft {
    fn default() -> Self {
        Draft { grid: true, ortho: false, osnap: true, polar: false, lwt: false, polar_inc: 90.0, kinds: crate::edit::SNAP_KINDS.to_vec() }
    }
}

impl Draft {
    /// Read back as cadcraft.js does (`saved.x ?? default`; `new Set(saved.kinds || default)`), unknown kinds dropped.
    fn load(v: &Value) -> Draft {
        let d = Draft::default();
        let b = |k: &str, def: bool| v.get(k).and_then(Value::as_bool).unwrap_or(def);
        let kinds = match v.get("kinds").and_then(Value::as_array) {
            Some(a) => {
                let mut out: Vec<&'static str> = Vec::new();
                for k in a.iter().take(64).filter_map(Value::as_str) {
                    if let Some(kk) = cc_cad_geom::pick::SNAP_KINDS.iter().copied().find(|x| *x == k)
                        && !out.contains(&kk)
                    {
                        out.push(kk);
                    }
                }
                out
            }
            None => d.kinds.clone(),
        };
        let inc = v.get("polarInc").and_then(Value::as_f64).filter(|x| *x > 0.0 && *x <= 180.0).unwrap_or(90.0);
        Draft {
            grid: b("grid", d.grid),
            ortho: b("ortho", d.ortho),
            osnap: b("osnap", d.osnap),
            polar: b("polar", d.polar),
            lwt: b("lwt", d.lwt),
            polar_inc: inc,
            kinds,
        }
    }
}

impl Default for CadSet {
    fn default() -> Self {
        CadSet {
            cursor: "medium".into(),
            paste_center: false,
            pick_replace: false,
            lasso_box: false,
            tabs_number: false,
            corner: "auto".into(),
            toolbar_rows: "auto".into(),
            presentation: "ribbon".into(),
            cycle_list: false,
            crosshair: false,
            layouts: crate::layout::Layouts::default(),
            hw_share: false,
            hidden: crate::layout::Hidden::default(),
            tour_auto: true,
            import_units: crate::importunits::Store::default(),
            draft: Draft::default(),
            pushed_lasso: None,
        }
    }
}

impl CadSet {
    /// (arm, box, reach) of the cursor setting.
    pub fn cursor_spec(&self) -> (f32, f32, f64) {
        CURSOR_SIZES.iter().find(|c| c.0 == self.cursor).map_or((40.0, 9.0, 6.0), |c| (c.1, c.2, c.3))
    }
    /// As cadcraft.js stores them.
    pub fn json(&self) -> Value {
        json!({
            "cursor": self.cursor,
            "pasteBase": if self.paste_center { "center" } else { "lower-left" },
            "pick": if self.pick_replace { "replace" } else { "add" },
            "lasso": if self.lasso_box { "box" } else { "lasso" },
            "tabs": if self.tabs_number { "number" } else { "full" },
            "corner": self.corner,
            "toolbarRows": self.toolbar_rows,
            "presentation": self.presentation,
            "cycleList": if self.cycle_list { "list" } else { "off" },
            "crosshairAll": self.crosshair,
            "layouts": self.layouts.json(),
            "hwShare": self.hw_share,
            "tourAuto": self.tour_auto,
            "hidden": {
                "start": self.hidden.start,
                "startApp": self.hidden.start_app,
                "startOther": self.hidden.start_other,
                "newhere": self.hidden.newhere,
                "fit": self.hidden.fit,
            },
            "importUnits": self.import_units.map.iter().map(|(k, a)| (k.clone(), json!([a.unit.clone(), a.at]))).collect::<serde_json::Map<_, _>>(),
            "grid": self.draft.grid,
            "ortho": self.draft.ortho,
            "osnap": self.draft.osnap,
            "polar": self.draft.polar,
            "lwt": self.draft.lwt,
            "polarInc": self.draft.polar_inc,
            "kinds": self.draft.kinds,
        })
    }
    /// Read back (cadcraft.js's checks: anything else keeps the default).
    pub fn load(&mut self, v: &Value) {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("");
        let c = s("cursor");
        self.cursor = if CURSOR_SIZES.iter().any(|x| x.0 == c) { c.to_string() } else { "medium".into() };
        self.paste_center = s("pasteBase") == "center";
        self.pick_replace = s("pick") == "replace";
        self.lasso_box = s("lasso") == "box";
        self.tabs_number = s("tabs") == "number";
        let c = s("corner");
        self.corner = if CORNERS.contains(&c) { c.to_string() } else { "auto".into() };
        let r = s("toolbarRows");
        self.toolbar_rows = crate::layout::Rows::parse(r).unwrap_or_default().as_str().to_string();
        self.presentation = crate::workspace::Mode::parse(s("presentation")).unwrap_or_default().as_str().to_string();
        self.cycle_list = s("cycleList") == "list";
        self.crosshair = v.get("crosshairAll").and_then(Value::as_bool).unwrap_or(false);
        self.layouts = crate::layout::Layouts::from_json(v.get("layouts").unwrap_or(&Value::Null));
        self.hw_share = v.get("hwShare").and_then(Value::as_bool).unwrap_or(false);
        self.tour_auto = v.get("tourAuto").and_then(Value::as_bool).unwrap_or(true);
        if let Some(h) = v.get("hidden").filter(|h| h.is_object()) {
            let b = |k: &str| h.get(k).and_then(Value::as_bool).unwrap_or(false);
            let n = h.get("startOther").and_then(Value::as_u64).filter(|n| *n <= 10_000).unwrap_or(0);
            self.hidden = crate::layout::Hidden {
                start: b("start"),
                start_app: h.get("startApp").and_then(Value::as_str).filter(|s| s.len() <= 40).unwrap_or("").to_string(),
                start_other: u32::try_from(n).unwrap_or(0),
                newhere: b("newhere"),
                fit: b("fit"),
            };
        }
        self.import_units = crate::importunits::Store::default();
        if let Some(m) = v.get("importUnits").and_then(Value::as_object) {
            for (k, a) in m.iter().take(crate::importunits::MAX_FILES) {
                if let Some(arr) = a.as_array()
                    && let (Some(u), at) = (arr.first().and_then(Value::as_str), arr.get(1).and_then(Value::as_f64))
                    && crate::importunits::is_unit(u)
                {
                    self.import_units.map.insert(k.clone(), crate::importunits::Answer { unit: u.to_string(), at: at.unwrap_or(0.0) });
                }
            }
        }
        self.draft = Draft::load(v);
        self.pushed_lasso = None;
    }
    /// `settings.set {name: "cad.<key>=<value>"}`.
    pub fn set(&mut self, key: &str, v: &str) -> Result<(), String> {
        self.set_for(key, v, "cadcraft")
    }

    /// The same, for the app showing (the layout scope is kept per app).
    pub fn set_for(&mut self, key: &str, v: &str, app: &str) -> Result<(), String> {
        let bad = |allowed: &str| format!("settings.set: cad.{key} {v} is not one of {allowed}");
        match key {
            "cursor" if CURSOR_SIZES.iter().any(|x| x.0 == v) => self.cursor = v.to_string(),
            "cursor" => return Err(bad("small, medium, large, full")),
            "paste" => self.paste_center = choose(v, "center", "lower-left").ok_or_else(|| bad("lower-left, center"))?,
            "pick" => self.pick_replace = choose(v, "replace", "add").ok_or_else(|| bad("add, replace"))?,
            "lasso" => self.lasso_box = choose(v, "box", "lasso").ok_or_else(|| bad("lasso, box"))?,
            "tabs" => self.tabs_number = choose(v, "number", "full").ok_or_else(|| bad("full, number"))?,
            "corner" if CORNERS.contains(&v) => self.corner = v.to_string(),
            "corner" => return Err(bad("auto, cube, axes, none")),
            "toolbar_rows" => self.toolbar_rows = crate::layout::Rows::parse(v).ok_or_else(|| bad("auto, 2, 1"))?.as_str().to_string(),
            "presentation" => {
                self.presentation = crate::workspace::Mode::parse(v).ok_or_else(|| bad("ribbon, classic"))?.as_str().to_string();
            }
            "cycle_list" => self.cycle_list = choose(v, "list", "off").ok_or_else(|| bad("off, list"))?,
            "crosshair" => self.crosshair = choose(v, "on", "off").ok_or_else(|| bad("on, off"))?,
            "hw_share" => self.hw_share = choose(v, "on", "off").ok_or_else(|| bad("on, off"))?,
            "tour_auto" => self.tour_auto = choose(v, "on", "off").ok_or_else(|| bad("on, off"))?,
            "layout_scope" => {
                let scope = match v {
                    "this" => crate::layout::Scope::ThisApp,
                    "every" => crate::layout::Scope::EveryApp,
                    _ => return Err(bad("this, every")),
                };
                let style = self.layouts.resolved(app).to_string();
                self.layouts.set(app, scope, &style);
            }
            "style" => {
                if v.is_empty() || v.len() > 80 {
                    return Err(bad("a style id"));
                }
                let scope = self.layouts.scope(app);
                self.layouts.set(app, scope, v);
            }
            "hidden_again" => {
                if v == "all" {
                    self.hidden.show_all();
                } else if !self.hidden.show_again(v) {
                    return Err(bad("start, start-other, newhere, fit, all"));
                }
            }
            _ => {
                return Err(format!(
                    "settings.set: no setting cad.{key} (cursor, paste, pick, lasso, corner, tabs, toolbar_rows, presentation, cycle_list, crosshair, hw_share, tour_auto, layout_scope, style, hidden_again)"
                ));
            }
        }
        Ok(())
    }
}

/// cadcraft.js's corner indicator choices.
pub const CORNERS: [&str; 4] = ["auto", "cube", "axes", "none"];

impl CadSet {
    /// The axis icon on the Model tab (automatic or axis icon).
    pub fn axis_icon_2d(&self) -> bool {
        self.corner == "auto" || self.corner == "axes"
    }
}

fn choose(v: &str, yes: &str, no: &str) -> Option<bool> {
    if v == yes {
        Some(true)
    } else if v == no {
        Some(false)
    } else {
        None
    }
}

/// Hand the settings to the open drawing (every frame): what a click does, the paste point, the pick reach; the
/// lasso setting goes both ways (LASSOMODE sets it in the editor).
pub fn push(app: &mut UiApp) {
    // the drafting toggles: a drawing just opened takes the kept ones; after that what it changes is kept
    app.look.grid = app.cadset.draft.grid;
    if let Some(ed) = app.editor.as_mut() {
        let d = &mut app.cadset.draft;
        if ed.draft_seeded {
            let h = ed.hs.borrow();
            d.osnap = ed.osnap;
            d.ortho = ed.ortho;
            d.polar = ed.polar;
            d.lwt = h.lwt;
            d.polar_inc = h.polar_inc;
            d.kinds.clone_from(&ed.kinds);
        } else {
            ed.osnap = d.osnap;
            ed.ortho = d.ortho;
            ed.polar = d.polar;
            ed.kinds.clone_from(&d.kinds);
            let mut h = ed.hs.borrow_mut();
            h.lwt = d.lwt;
            h.polar_inc = d.polar_inc;
            drop(h);
            ed.draft_seeded = true;
        }
    }
    let Some(ed) = app.editor.as_ref() else { return };
    let (_, _, reach) = app.cadset.cursor_spec();
    let mut h = ed.hs.borrow_mut();
    if app.cadset.pushed_lasso.is_some_and(|was| was != h.lasso_box) {
        app.cadset.lasso_box = h.lasso_box;
    }
    h.lasso_box = app.cadset.lasso_box;
    app.cadset.pushed_lasso = Some(h.lasso_box);
    h.pick_replace = app.cadset.pick_replace;
    h.paste_center = app.cadset.paste_center;
    h.pick_px = reach;
    h.cycle_list = app.cadset.cycle_list;
}

fn tr(k: &str) -> String {
    crate::edit::lang_text(k, &[])
}

/// CadCraft's sections of the Settings window (settings.inc's fieldsets), by their legend's key: the window lists
/// them on the left and shows one ([`section`]).
pub const SECTIONS: [&str; 13] = [
    "set.cursor",
    "set.paste_point",
    "set.clicking_objects",
    "set.lasso",
    "set.toolbar_rows",
    "set.corner_indicator",
    "set.tabs",
    "set.cyclelist",
    "shell.crosshair.legend",
    "shell.layout",
    "shell.hw.legend",
    "set.tour",
    "shell.hidden.legend",
];

/// A section's name (its legend).
pub fn section_title(key: &str) -> String {
    tr(key)
}

/// One CadCraft section of the Settings window (its choices and hint; the window draws the head): each choice asks
/// for `settings.set` through `act`.
pub fn section(app: &UiApp, ui: &mut egui::Ui, key: &str, act: &mut Option<String>) {
    let t = app.tokens;
    let c = &app.cadset;
    let mut group = |ui: &mut egui::Ui, setting: &str, now: &str, opts: &[(&str, &str)], hint: &str| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            for (v, label) in opts {
                if ui.radio(now == *v, tr(label)).clicked() && now != *v {
                    *act = Some(format!("cad.{setting}={v}"));
                }
            }
        });
        ui.add_space(6.0);
        if !hint.is_empty() {
            crate::shell::note(ui, &t, &tr(hint));
        }
    };
    match key {
        "set.cursor" => group(
            ui,
            "cursor",
            &c.cursor,
            &[("small", "set.small"), ("medium", "set.medium"), ("large", "set.large"), ("full", "set.full_screen")],
            "set.crosshair_pick_box_drawing",
        ),
        "set.paste_point" => group(
            ui,
            "paste",
            if c.paste_center { "center" } else { "lower-left" },
            &[("lower-left", "set.lower_left_corner"), ("center", "set.center")],
            "set.where_pasted_copy_hangs",
        ),
        "set.clicking_objects" => group(
            ui,
            "pick",
            if c.pick_replace { "replace" } else { "add" },
            &[("add", "set.adds_selection"), ("replace", "set.replaces_selection")],
            "set.no_command_running_adds",
        ),
        "set.lasso" => group(
            ui,
            "lasso",
            if c.lasso_box { "box" } else { "lasso" },
            &[("lasso", "set.lasso.lasso"), ("box", "set.lasso.box")],
            "set.lasso.hint",
        ),
        "set.corner_indicator" => group(
            ui,
            "corner",
            &c.corner,
            &[("auto", "set.automatic_axis_icon_drawing"), ("cube", "set.view_cube"), ("axes", "set.axis_icon"), ("none", "set.none")],
            "set.automatic_shows_axis_icon",
        ),
        "set.tabs" => group(
            ui,
            "tabs",
            if c.tabs_number { "number" } else { "full" },
            &[("full", "set.tabs.full"), ("number", "set.tabs.number")],
            "set.tabs.hint",
        ),
        "set.toolbar_rows" => group(
            ui,
            "toolbar_rows",
            &c.toolbar_rows,
            &[("auto", "set.toolbar_rows.auto"), ("2", "set.toolbar_rows.2"), ("1", "set.toolbar_rows.1")],
            "set.toolbar_rows.hint",
        ),
        "set.cyclelist" => group(
            ui,
            "cycle_list",
            if c.cycle_list { "list" } else { "off" },
            &[("off", "set.cyclelist.off"), ("list", "set.cyclelist.list")],
            "set.cyclelist.hint",
        ),
        "shell.crosshair.legend" => {
            let mut on = c.crosshair;
            if ui.checkbox(&mut on, tr("shell.crosshair.all")).changed() {
                *act = Some(format!("cad.crosshair={}", if on { "on" } else { "off" }));
            }
            ui.add_space(6.0);
            crate::shell::note(ui, &t, &tr("shell.crosshair.hint"));
        }
        "shell.layout" => {
            // S8b: the workspace presentation, in 0.12.1's own style words (the ribbon, or the classic workspace)
            group(
                ui,
                "presentation",
                &c.presentation,
                &[("classic", crate::workspace::Mode::Classic.label_key()), ("ribbon", crate::workspace::Mode::Ribbon.label_key())],
                "",
            );
            ui.separator();
            ui.add_space(6.0);
            let scope = c.layouts.scope(app.active_app());
            group(
                ui,
                "layout_scope",
                match scope {
                    crate::layout::Scope::ThisApp => "this",
                    crate::layout::Scope::EveryApp => "every",
                },
                &[("every", "shell.ws.scope.all"), ("this", "shell.ws.scope.app")],
                "shell.ws.scope.hint",
            );
        }
        "shell.hw.legend" => {
            let mut on = c.hw_share;
            if ui.checkbox(&mut on, tr("shell.hw.share")).changed() {
                *act = Some(format!("cad.hw_share={}", if on { "on" } else { "off" }));
            }
            ui.add_space(6.0);
            crate::shell::note(ui, &t, &tr("shell.hw.why"));
            let report = crate::hardware::payload(&crate::hardware::Facts { app: app.active_app().to_string(), ..Default::default() });
            let text = serde_json::to_string_pretty(&report).unwrap_or_default();
            egui::CollapsingHeader::new(tr("shell.hw.preview")).id_salt("hw_report").show(ui, |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).monospace().small()).wrap());
            });
        }
        "set.tour" => {
            if ui.add(crate::shell::Btn::new(tr("set.tour.again"))).clicked() {
                *act = Some("cad.tour=open".into());
            }
            crate::shell::note(ui, &t, &tr("set.tour.hint"));
            let mut on = c.tour_auto;
            if ui.checkbox(&mut on, tr("set.tour.auto")).changed() {
                *act = Some(format!("cad.tour_auto={}", if on { "on" } else { "off" }));
            }
            ui.add_space(6.0);
            crate::shell::note(ui, &t, &tr("set.tour.auto.hint"));
        }
        "shell.hidden.legend" => {
            crate::shell::note(ui, &t, &tr("shell.hidden.lede"));
            let items = c.hidden.items();
            if items.is_empty() {
                ui.label(egui::RichText::new(tr("shell.hidden.none")).small().color(t.text_dim));
            }
            for it in items {
                ui.horizontal(|ui| {
                    ui.label(&it.label);
                    if ui.small_button(tr("shell.hidden.again")).clicked() {
                        *act = Some(format!("cad.hidden_again={}", it.id));
                    }
                });
            }
            if ui.small_button(tr("shell.hidden.all")).clicked() {
                *act = Some("cad.hidden_again=all".into());
            }
        }
        _ => {}
    }
}

impl CadSet {
    /// cadcraft.js's `cc-settings-reset`: the cursor, paste point, clicking, dragging, corner and tabs back to their
    /// defaults (the drafting toggles and snap kinds stay as they are).
    pub fn reset(&mut self) {
        let draft = std::mem::take(&mut self.draft);
        // the shared choices (interface style, the hidden list, the import answers, the hardware switch) are not this
        // app's settings: the reference's Reset leaves them (settings.inc's note)
        let layouts = std::mem::take(&mut self.layouts);
        let hidden = std::mem::take(&mut self.hidden);
        let import_units = std::mem::take(&mut self.import_units);
        let hw_share = self.hw_share;
        let presentation = std::mem::take(&mut self.presentation);
        *self = CadSet { draft, layouts, hidden, import_units, hw_share, presentation, ..CadSet::default() };
    }
}

/// sheetnum.js `sheetNumberOf(name, set)`: the open sheet set's number for that layout when it has one, else the
/// first word of the name when it reads like a sheet number (A-101, A1.01, S-2.3, E101, 12, M-201A), else None.
pub fn sheet_number_of(name: &str, set: &[(String, String)]) -> Option<String> {
    let n = name.trim_matches(|c: char| crate::cadset::js_space(c));
    if let Some((_, num)) = set.iter().find(|(lay, num)| lay == n && !num.is_empty()) {
        return Some(num.clone());
    }
    let ch: Vec<char> = n.chars().collect();
    number_prefix(&ch).map(|e| ch.get(..e).unwrap_or(&[]).iter().collect())
}

/// JS `\s` (String.prototype.trim's white space and line terminators).
pub fn js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// The regex `^([A-Z]{0,4}[-.]?\d{1,5}(?:[.-]\d{1,4}){0,3}[A-Z]?)(?=$|[\s_:—–-]+\S)` (flag i) with JS's
/// backtracking order: the end of group 1, or None.
fn number_prefix(ch: &[char]) -> Option<usize> {
    let letter = |i: usize| ch.get(i).is_some_and(char::is_ascii_alphabetic);
    let digit = |i: usize| ch.get(i).is_some_and(char::is_ascii_digit);
    let sep = |i: usize| ch.get(i).is_some_and(|c| *c == '-' || *c == '.');
    // the lookahead after the group
    let ahead = |i: usize| -> bool {
        if i >= ch.len() {
            return true;
        }
        let mut j = i;
        while ch.get(j).is_some_and(|c| js_space(*c) || matches!(c, '_' | ':' | '—' | '–' | '-')) {
            j += 1;
            if ch.get(j).is_some_and(|c| !js_space(*c)) {
                return true;
            }
        }
        false
    };
    // [A-Z]?, then the lookahead
    let tail = |i: usize| -> Option<usize> {
        if letter(i) && ahead(i + 1) {
            return Some(i + 1);
        }
        ahead(i).then_some(i)
    };
    // (?:[.-]\d{1,4}){0,3} from i, `left` groups still allowed, greedy with backtracking
    fn groups(
        i: usize,
        left: u8,
        sep: &dyn Fn(usize) -> bool,
        digit: &dyn Fn(usize) -> bool,
        tail: &dyn Fn(usize) -> Option<usize>,
    ) -> Option<usize> {
        if left > 0 && sep(i) {
            let mut max = 0;
            while max < 4 && digit(i + 1 + max) {
                max += 1;
            }
            for k in (1..=max).rev() {
                if let Some(e) = groups(i + 1 + k, left - 1, sep, digit, tail) {
                    return Some(e);
                }
            }
        }
        tail(i)
    }
    let mut letters = 0;
    while letters < 4 && letter(letters) {
        letters += 1;
    }
    for a in (0..=letters).rev() {
        let starts: &[usize] = if sep(a) { &[a + 1, a] } else { &[a] };
        for &b in starts {
            let mut max = 0;
            while max < 5 && digit(b + max) {
                max += 1;
            }
            for k in (1..=max).rev() {
                if let Some(e) = groups(b + k, 3, &sep, &digit, &tail) {
                    return Some(e);
                }
            }
        }
    }
    None
}

/// view.js `drawUcs`: the axis icon at the bottom left of a model pane — the UCS's X and Y as they lie on screen
/// (turning with the view), a small square while the world UCS is the one in use, "X" and "Y" at the ends.
/// `phi` = the UCS angle less the view's turn (radians, view.js's sign).
pub fn axis_icon(painter: &egui::Painter, rect: egui::Rect, phi: f64, world: bool, t: &crate::theme::Tokens) {
    let l = 34.0_f32;
    let (s, c) = (phi.sin() as f32, phi.cos() as f32);
    let (ux, uy, vx, vy) = (c, -s, -s, -c);
    let x = rect.min.x + 18.0 + l * 0.0_f32.max(-ux).max(-vx);
    let y = rect.max.y - 18.0 - l * 0.0_f32.max(uy).max(vy);
    let o = egui::pos2(x, y);
    let col = t.text_dim;
    let st = egui::Stroke::new(1.5, col);
    painter.line_segment([o, o + egui::vec2(ux * l, uy * l)], st);
    painter.line_segment([o, o + egui::vec2(vx * l, vy * l)], st);
    if world {
        painter.rect_stroke(
            egui::Rect::from_center_size(o, egui::vec2(7.0, 7.0)),
            0.0,
            egui::Stroke::new(1.0, col),
            egui::StrokeKind::Middle,
        );
    }
    let f = egui::FontId::proportional(11.0);
    painter.text(o + egui::vec2(ux * (l + 8.0), uy * (l + 8.0)), egui::Align2::CENTER_CENTER, "X", f.clone(), col);
    painter.text(o + egui::vec2(vx * (l + 8.0), vy * (l + 8.0)), egui::Align2::CENTER_CENTER, "Y", f, col);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M4.58: the corner indicator, kept with the other settings (anything else reads back as automatic).
    #[test]
    fn corner_indicator_setting() {
        let mut c = CadSet::default();
        assert!(c.axis_icon_2d());
        c.set("corner", "cube").unwrap();
        assert!(!c.axis_icon_2d());
        assert!(c.set("corner", "sideways").is_err());
        let mut b = CadSet::default();
        b.load(&c.json());
        assert_eq!(b.corner, "cube");
        b.load(&json!({ "corner": "spin" }));
        assert_eq!(b.corner, "auto");
    }

    #[test]
    fn sheet_numbers_as_sheetnum_js() {
        let n = |s: &str| sheet_number_of(s, &[]);
        // the cases sheetnum.js names, and what its regex gives (node, the frozen file)
        for (name, want) in [
            ("A-101 Floor plan", Some("A-101")),
            ("A1.01 - Site", Some("A1.01")),
            ("S-2.3", Some("S-2.3")),
            ("E101 Power", Some("E101")),
            ("12", Some("12")),
            ("M-201A Mechanical", Some("M-201A")),
            ("Floor plan", None),
            ("Layout1", None),
            ("A-101_Plan", Some("A-101")),
            ("A-101:", None),
            ("A-101 ", Some("A-101")),
            ("ABCDE1", None),
            ("A.1.2.3.4", Some("A.1.2.3.4")),
            ("1.2.3.4 x", Some("1.2.3.4")),
            ("X-12-34A — Detail", Some("X-12-34A")),
            ("  E-5   ", Some("E-5")),
            // checked against the JS on 20,000 random names (4,776 of them numbers) while porting
            ("b1-0é", Some("b1")),
            ("Q9.0_x", Some("Q9.0")),
        ] {
            assert_eq!(n(name).as_deref(), want, "{name}");
        }
        let set = vec![("Plan".to_string(), "A-1".to_string())];
        assert_eq!(sheet_number_of("Plan", &set).as_deref(), Some("A-1"));
    }

    /// S8b: the workspace presentation is kept with the other preferences, and anything unknown reads back as the
    /// ribbon (the desktop app's own default), never as a mode that does not exist.
    #[test]
    fn the_workspace_presentation_round_trips() {
        let mut c = CadSet::default();
        assert_eq!(c.presentation, "ribbon");
        c.set("presentation", "classic").expect("classic");
        assert_eq!(c.presentation, "classic");
        assert!(c.set("presentation", "docked").is_err());
        let mut b = CadSet::default();
        b.load(&c.json());
        assert_eq!(b.presentation, "classic");
        b.load(&json!({"presentation": "Classic"}));
        assert_eq!(b.presentation, "ribbon");
        // Reset the app's settings leaves the shared presentation alone, as it leaves the style choice
        let mut d = CadSet::default();
        d.set("presentation", "classic").expect("classic");
        d.reset();
        assert_eq!(d.presentation, "classic");
    }

    /// S8c: the first-run tour's "start it by itself" switch is kept with the other preferences; a missing or foreign
    /// value reads back on, as 0.12.1's `cc-tours !== 'off'` does.
    #[test]
    fn the_tour_auto_switch_round_trips() {
        let mut c = CadSet::default();
        assert!(c.tour_auto);
        c.set("tour_auto", "off").expect("off");
        assert!(!c.tour_auto);
        assert!(c.set("tour_auto", "maybe").is_err());
        let mut b = CadSet::default();
        b.load(&c.json());
        assert!(!b.tour_auto);
        b.load(&json!({"tourAuto": "off"}));
        assert!(b.tour_auto);
        // Reset the app's settings turns it back on (0.12.1's cc-settings-reset calls setAppTourAuto(true))
        let mut d = CadSet::default();
        d.set("tour_auto", "off").expect("off");
        d.reset();
        assert!(d.tour_auto);
    }

    #[test]
    fn settings_check_their_values() {
        let mut c = CadSet::default();
        c.set("cursor", "large").unwrap();
        c.set("pick", "replace").unwrap();
        c.set("paste", "center").unwrap();
        c.set("lasso", "box").unwrap();
        c.set("tabs", "number").unwrap();
        assert!(c.set("cursor", "huge").is_err());
        assert!(c.set("pick", "maybe").is_err());
        assert!(c.set("colour", "red").is_err());
        let mut d = CadSet::default();
        d.load(&c.json());
        assert_eq!(d, CadSet { pushed_lasso: None, ..c.clone() });
        d.load(&json!({"cursor": 3, "pick": "REPLACE"}));
        assert_eq!(d, CadSet::default());
        assert_eq!(c.cursor_spec(), (90.0, 13.0, 8.0));
    }
}
