//! CadCraft's Plot dialog and the page setup manager (0.12.1 `plot-ui.js`, `pagesetup-ui.js` over `plot.js` and
//! `pagesetup.js`, both ported in cc-io-cad): a sheet at full size, or the model (everything, what is on screen, or a
//! picked window) on a paper, landscape or portrait, at a standard scale or fitted, printed with a plot style table
//! and a pen width; a preview of the sheet; Save PDF writes the vector PDF where the person chooses (the browser build
//! downloads it) and prints the 0.5 line ("Plotted … (… bytes, … mm)"). Every control is a `plot.*` command, so the
//! CLI and assistants reach the same plot.
//!
//! The dialog starts from the drawing's current page setup: the named set of paper, area, scale, offset, table and pen
//! a sheet (or the model) plots with. The manager (`PAGESETUP`) makes, changes, renames, deletes and sets them, and
//! keeps a person's own paper sizes with their margins; every change to the drawing is one undo step.
//!
//! Pictures plot at their own resolution or capped at 600 / 300 / 150 dpi (PNGs shrunk, JPEGs kept and said so). With
//! two or more sheets, Publish writes them into one PDF, each on its own paper, with a bookmark per sheet; it uses
//! each sheet's own plot style table, else the dialog's.
//!
//! Open to print shows the PDF in the system's PDF viewer (the web build: a new tab, downloaded when the tab is blocked).

use cc_cad::js;
use cc_io_cad::pagesetup::{self, PageSetup, PageSetups, SheetOptions};
use cc_io_cad::plot::{
    DisplayList, PAPERS, PEN_WIDTHS, display_list_with, extents_of, layout_sheet, model_sheet, model_sheet_opts, paper_by_key, paper_label,
    scale_list, to_pdf_dpi, to_pdf_pages,
};
use cc_io_cad::plotstyle::{self, PlotStyleTable, PlotStyles};
use egui::Color32;
use serde_json::{Map, Value, json};

use crate::{Params, UiApp};

/// The dialog's settings (cadcraft.js plotPrefs + plotState.win).
pub struct PlotDlg {
    pub open: bool,
    /// "extents" | "display" | "window"
    pub area: String,
    pub win: Option<cc_cad_geom::geom::Bounds>,
    pub paper: String,
    pub portrait: bool,
    /// 1:n, or None = fit to paper
    pub scale: Option<f64>,
    pub mono: bool,
    pub pen: f64,
    /// pictures: 0 = their own resolution, else a cap in dpi on paper (600, 300, 150)
    pub dpi: u32,
    /// the last result line
    pub status: String,
    /// the plot style table this sheet (or the model) plots with ('' = none chosen); saved with the drawing
    pub style: String,
    /// centre the plot on the paper, else the offset below (mm)
    pub center: bool,
    pub ox: f64,
    pub oy: f64,
    /// the page setup the row shows ('' = none current)
    pub setup: String,
    /// a setup's paper that has no listed key (its own w × h, mm) — a size another program wrote
    pub paper_mm: Option<(f64, f64)>,
    /// the name typed in the row's Save as field
    pub save_name: String,
    /// paper chosen by the person (else the drawing's default: letter for inches / feet, ISO A4 otherwise)
    paper_set: bool,
}
impl Default for PlotDlg {
    fn default() -> Self {
        PlotDlg {
            open: false,
            area: "extents".into(),
            win: None,
            paper: "iso-a4".into(),
            portrait: false,
            scale: None,
            mono: true,
            pen: 0.25,
            dpi: 0,
            status: String::new(),
            style: "monochrome".into(),
            center: true,
            ox: 0.0,
            oy: 0.0,
            setup: String::new(),
            paper_mm: None,
            save_name: String::new(),
            paper_set: false,
        }
    }
}

/// The page setup manager (`pagesetup-ui.js`): its list, the form open, the rename row and the paper sizes.
#[derive(Clone, Debug)]
pub struct PageSetupDlg {
    pub open: bool,
    /// the setup the list has selected
    pub sel: String,
    /// the manager was opened from the Plot dialog's Manage…, which opens again when it closes
    pub from_plot: bool,
    /// the last line the person saw
    pub note: String,
    pub form: Option<SetupForm>,
    pub rename_from: Option<String>,
    pub rename_to: String,
    // the paper size being added
    pub paper_name: String,
    pub paper_w: String,
    pub paper_h: String,
    pub paper_m: [String; 4],
}
impl Default for PageSetupDlg {
    fn default() -> Self {
        PageSetupDlg {
            open: false,
            sel: String::new(),
            from_plot: false,
            note: String::new(),
            form: None,
            rename_from: None,
            rename_to: String::new(),
            paper_name: String::new(),
            paper_w: String::new(),
            paper_h: String::new(),
            paper_m: std::array::from_fn(|_| String::new()),
        }
    }
}

/// The manager's form: the same fields as a setup, as typed text (`openForm`).
#[derive(Clone, Debug)]
pub struct SetupForm {
    /// the setup being changed (None = a new one)
    pub from: Option<String>,
    pub name: String,
    pub paper: String,
    pub orient: String,
    pub area: String,
    pub win_min_x: String,
    pub win_min_y: String,
    pub win_max_x: String,
    pub win_max_y: String,
    pub scale: String,
    pub center: bool,
    pub ox: String,
    pub oy: String,
    pub style: String,
    pub pen: f64,
}
impl SetupForm {
    /// `openForm(null)`: the reference's new-setup defaults (ISO A3, landscape, the sheet's plot or the model's, the
    /// sheet's table or the model's, else monochrome; 0.25 mm).
    pub fn new(ps: &PageSetups, on_sheet: bool, style: &str) -> SetupForm {
        SetupForm {
            from: None,
            name: free_name(ps, &t("pagesetup.new.name")),
            paper: "iso-a3".into(),
            orient: "landscape".into(),
            area: if on_sheet { "layout".into() } else { "extents".into() },
            win_min_x: String::new(),
            win_min_y: String::new(),
            win_max_x: String::new(),
            win_max_y: String::new(),
            scale: String::new(),
            center: true,
            ox: "0".into(),
            oy: "0".into(),
            style: style.into(),
            pen: 0.25,
        }
    }
    /// `openForm(name)`: a setup's own values in the form.
    pub fn from_setup(s: &PageSetup) -> SetupForm {
        let win = s.window;
        SetupForm {
            from: Some(s.name.clone()),
            name: s.name.clone(),
            paper: s.paper.clone(),
            orient: s.orient.clone(),
            area: s.area.clone(),
            win_min_x: win.map(|w| num_text(w.min_x)).unwrap_or_default(),
            win_min_y: win.map(|w| num_text(w.min_y)).unwrap_or_default(),
            win_max_x: win.map(|w| num_text(w.max_x)).unwrap_or_default(),
            win_max_y: win.map(|w| num_text(w.max_y)).unwrap_or_default(),
            scale: s.scale.map(num_text).unwrap_or_default(),
            center: s.center,
            ox: num_text(s.ox),
            oy: num_text(s.oy),
            style: s.style.clone(),
            pen: s.pen,
        }
    }
}

/// UI commands of the dialog.
pub const COMMANDS: &[(&str, &str, &str, &str)] = &[
    ("plot.open", "Plot to PDF", "Ctrl+P", "{} → opens the Plot dialog (the PLOT command does the same)"),
    ("plot.close", "Close the Plot dialog", "", "{}"),
    (
        "plot.set",
        "Plot: set an option",
        "",
        "{name: \"area=extents|display|window\" | \"paper=<key>\" | \"orient=landscape|portrait\" | \"scale=<n>|\" (1:n, empty = fit) | \"ink=mono|color\" | \"pen=<mm>\" | \"dpi=0|600|300|150\" | \"window=minX,minY,maxX,maxY\" | \"style=<table>\" | \"center=on|off\" | \"ox=<mm>\" | \"oy=<mm>\"}",
    ),
    (
        "plot.setup.use",
        "Plot: make a page setup current",
        "",
        "{name: string} → the open sheet's or the model's current setup ('' = none), its choices in the dialog",
    ),
    ("plot.setup.save", "Plot: save the choices as a page setup", "", "{name: string}"),
    ("plot.setup.update", "Plot: keep the choices in the current page setup", "", "{name?: string}"),
    ("plot.setup.open", "Page setup: open the manager", "", "{}"),
    ("plot.setup.close", "Page setup: close the manager", "", "{}"),
    ("plot.ps.sel", "Page setup: select one", "", "{name: string}"),
    ("plot.ps.new", "Page setup: a new one", "", "{}"),
    ("plot.ps.edit", "Page setup: change the selected one", "", "{}"),
    ("plot.ps.rename", "Page setup: rename the selected one", "", "{name: string}"),
    ("plot.ps.delete", "Page setup: delete the selected one", "", "{}"),
    ("plot.ps.current", "Page setup: make the selected one current", "", "{}"),
    ("plot.ps.save", "Page setup: save the form", "", "{}"),
    ("plot.ps.cancel", "Page setup: close the form", "", "{}"),
    ("plot.ps.paper.add", "Page setup: add a paper size", "", "{} → the manager's paper fields"),
    ("plot.ps.paper.remove", "Page setup: remove a paper size", "", "{name: string}"),
    ("plot.save", "Plot: save the PDF", "", "{name?: file name} → plots with the dialog's settings and saves the PDF"),
    (
        "plot.print",
        "Open to print",
        "",
        "{} → plots with the dialog's settings and opens the PDF to print (desktop: the PDF viewer; web: a new tab), then closes the dialog",
    ),
    (
        "plot.publish",
        "Plot: publish every sheet",
        "",
        "{} → writes every sheet into one PDF (its own paper, a bookmark each), then closes the dialog",
    ),
];

fn t(k: &str) -> String {
    crate::edit::lang_text(k, &[])
}
fn tv(k: &str, vars: &[(&str, String)]) -> String {
    crate::edit::lang_text(k, vars)
}
fn fmt(n: f64) -> String {
    cc_engine::input::fmt(n)
}
/// `Number(String(v).replace(',', '.'))`: a typed number, or `d`.
fn num_text_or(v: &str, d: f64) -> f64 {
    let s = v.trim().replace(',', ".");
    if s.is_empty() {
        return d;
    }
    s.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(d)
}
fn num_text(n: f64) -> String {
    if n.is_finite() { js::num_to_string(n) } else { String::new() }
}
/// The message a refused setup or paper operation shows (`pagesetup.err.*`).
fn err_text(key: &str) -> String {
    tv(&format!("pagesetup.err.{key}"), &[])
}

// -------------------------------------------------------------------------------------------------------------------
// The model helpers the dialog and its tests share

/// The drawing's page setups, cleaned (a file's record is untrusted).
pub fn page_setups(doc: &cc_cad::Doc) -> PageSetups {
    pagesetup::clean_page_setups(doc.meta.get("pageSetups"))
}

/// The drawing's plot style tables, cleaned.
pub fn plot_styles(doc: &cc_cad::Doc) -> PlotStyles {
    plotstyle::clean_plot_styles(doc.meta.get("plotStyles"))
}

/// One setup as the JSON `upsert` and `cleanSetup` take it (`setup_value`).
pub fn setup_json(s: &PageSetup) -> Value {
    let one = PageSetups { setups: vec![s.clone()], ..PageSetups::default() };
    pagesetup::to_value(&one).get("setups").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(Value::Null)
}

/// The layout open in the drawing (None = the model).
fn layout_name(doc: &cc_cad::Doc) -> Option<String> {
    doc.layout().map(|l| l.name.clone())
}

/// A paper key's size in millimetres (the standard papers convert their inches; the drawing's own are already mm).
pub fn paper_size(ps: &PageSetups, key: &str) -> Option<(f64, f64)> {
    if let Some(p) = paper_by_key(key) {
        let k = if p.unit == "in" { 25.4 } else { 1.0 };
        return Some((p.w * k, p.h * k));
    }
    let name = key.strip_prefix("cust:")?;
    ps.papers.iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| (p.w, p.h))
}

/// `paperDefs(ps)`: the standard papers, then the drawing's own, with the labels the combo shows.
pub fn paper_defs(ps: &PageSetups) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = PAPERS.iter().map(|p| (p.key.to_string(), paper_label(p, &t))).collect();
    for p in &ps.papers {
        out.push((format!("cust:{}", p.name), format!("{} ({} × {} mm)", p.name, fmt(p.w), fmt(p.h))));
    }
    out
}

/// The label of a paper key in the combo (an unknown key reads as itself).
pub fn paper_name(ps: &PageSetups, key: &str) -> String {
    if let Some(p) = paper_by_key(key) {
        return paper_label(p, &t);
    }
    if let Some(name) = key.strip_prefix("cust:")
        && let Some(p) = ps.papers.iter().find(|p| p.name.eq_ignore_ascii_case(name))
    {
        return format!("{} ({} × {} mm)", p.name, fmt(p.w), fmt(p.h));
    }
    if key.is_empty() { String::new() } else { key.to_string() }
}

/// `fillRow`'s names: every setup for a sheet, the model's own (not a sheet's area) for the model.
pub fn setup_names(ps: &PageSetups, on_sheet: bool) -> Vec<String> {
    ps.setups.iter().filter(|s| on_sheet || s.area != "layout").map(|s| s.name.clone()).collect()
}

/// `write(s, withStyle)`: the setup's choices into the dialog. A sheet keeps its own paper (it belongs to its
/// viewports) and only takes the table and the pen, as the reference does.
pub fn apply_setup(dlg: &mut PlotDlg, s: &PageSetup, on_sheet: bool, with_style: bool) {
    if !on_sheet {
        if s.paper.is_empty() {
            dlg.paper.clear();
            dlg.paper_mm = Some((s.w, s.h));
        } else {
            dlg.paper = s.paper.clone();
            dlg.paper_mm = None;
        }
        dlg.paper_set = true;
        dlg.portrait = s.orient == "portrait";
        dlg.area = if s.area == "layout" { "extents".into() } else { s.area.clone() };
        dlg.win = s.window.map(|w| cc_cad_geom::geom::Bounds { min_x: w.min_x, min_y: w.min_y, max_x: w.max_x, max_y: w.max_y });
        dlg.scale = s.scale;
        dlg.center = s.center;
        dlg.ox = s.ox;
        dlg.oy = s.oy;
    }
    if with_style {
        dlg.style = s.style.clone();
        dlg.mono = !s.style.trim().eq_ignore_ascii_case("colour");
        if s.pen.is_finite() && s.pen > 0.0 {
            dlg.pen = s.pen;
        }
    }
    dlg.setup = s.name.clone();
}

/// `read()` + `setupFromState`: the dialog's choices as a cleaned setup (`cleanSetup` refuses anything unusable).
pub fn dialog_setup(dlg: &PlotDlg, name: &str, on_sheet: bool, ps: &PageSetups) -> Result<PageSetup, &'static str> {
    let (w, h) = if dlg.paper.is_empty() { dlg.paper_mm.ok_or("bad")? } else { paper_size(ps, &dlg.paper).ok_or("bad")? };
    let area = if on_sheet { "layout" } else { dlg.area.as_str() };
    if area == "window" && dlg.win.is_none() {
        return Err("window");
    }
    let win = dlg.win.map(|b| json!({ "minX": b.min_x, "minY": b.min_y, "maxX": b.max_x, "maxY": b.max_y }));
    let v = json!({
        "name": name,
        "paper": dlg.paper,
        "w": w,
        "h": h,
        "orient": if dlg.portrait { "portrait" } else { "landscape" },
        "area": area,
        "window": win,
        "scale": dlg.scale,
        "center": dlg.center,
        "ox": dlg.ox,
        "oy": dlg.oy,
        "style": dlg.style,
        "pen": dlg.pen,
    });
    pagesetup::clean_setup(Some(&v)).ok_or("bad")
}

/// `paperFor` + `sheetOptions` for the dialog's paper, scale and offset (what `modelSheet` takes).
pub fn paper_options(dlg: &PlotDlg, ps: &PageSetups) -> Option<SheetOptions> {
    let (w, h) = if dlg.paper.is_empty() { dlg.paper_mm? } else { paper_size(ps, &dlg.paper)? };
    let setup = PageSetup {
        name: "dialog".into(),
        paper: dlg.paper.clone(),
        w: js::max(w, h),
        h: js::min(w, h),
        orient: if dlg.portrait { "portrait".into() } else { "landscape".into() },
        area: "extents".into(),
        window: None,
        scale: dlg.scale,
        center: dlg.center,
        ox: dlg.ox,
        oy: dlg.oy,
        style: dlg.style.clone(),
        pen: dlg.pen,
        from_file: false,
    };
    Some(pagesetup::sheet_options(ps, &setup))
}

/// `setupFromState` for the manager's form: a cleaned setup, or the message key the form shows.
pub fn form_setup(f: &SetupForm, ps: &PageSetups) -> Result<PageSetup, &'static str> {
    let (w, h) = paper_size(ps, &f.paper).ok_or("bad")?;
    let win = if f.area == "window" {
        let (a, b, c, d) = (
            num_text_or(&f.win_min_x, f64::NAN),
            num_text_or(&f.win_min_y, f64::NAN),
            num_text_or(&f.win_max_x, f64::NAN),
            num_text_or(&f.win_max_y, f64::NAN),
        );
        if !(a.is_finite() && b.is_finite() && c.is_finite() && d.is_finite() && c > a && d > b) {
            return Err("window");
        }
        Some(json!({ "minX": a, "minY": b, "maxX": c, "maxY": d }))
    } else {
        None
    };
    let scale = {
        let n = num_text_or(&f.scale, f64::NAN);
        if n.is_finite() && n > 0.0 { Some(n) } else { None }
    };
    let v = json!({
        "name": f.name.trim(),
        "paper": f.paper,
        "w": w,
        "h": h,
        "orient": if f.orient == "portrait" { "portrait" } else { "landscape" },
        "area": f.area,
        "window": win,
        "scale": scale,
        "center": f.center,
        "ox": num_text_or(&f.ox, 0.0),
        "oy": num_text_or(&f.oy, 0.0),
        "style": f.style,
        "pen": f.pen,
    });
    pagesetup::clean_setup(Some(&v)).ok_or("bad")
}

/// `freeName(base)`: the first name not taken, " (2)", " (3)"…
pub fn free_name(ps: &PageSetups, base: &str) -> String {
    let mut n = base.to_string();
    let mut k = 2u32;
    while pagesetup::find(ps, &n).is_some() {
        n = format!("{base} ({k})");
        k = k.saturating_add(1);
        if k > 10_000 {
            break;
        }
    }
    n
}

/// The table a plot prints with: the chosen one, else the built-in the ink switch picks (`mono`).
pub fn plot_table(styles: &PlotStyles, style: &str, mono: bool) -> Option<PlotStyleTable> {
    plotstyle::find_table(styles, style).or_else(|| plotstyle::builtin_table(if mono { "monochrome" } else { "colour" }))
}

/// The table the preview draws with: the reference falls back to the colour table so a missing one still shows.
pub fn preview_table(styles: &PlotStyles, style: &str) -> Option<PlotStyleTable> {
    plotstyle::find_table(styles, style).or_else(|| plotstyle::builtin_table("colour"))
}

// -------------------------------------------------------------------------------------------------------------------
// Commands

/// `plot.*` commands.
pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    match id {
        "plot.open" => {
            app.editor.as_ref().ok_or("plot.open: no drawing is open for editing")?;
            open(app);
        }
        "plot.close" => app.plot.open = false,
        "plot.set" => {
            let spec = params.name.clone().ok_or("plot.set: name = \"<option>=<value>\" is required")?;
            let (k, v) = spec.split_once('=').ok_or("plot.set: name = \"<option>=<value>\"")?;
            match k {
                "style" => {
                    set_style(app, v)?;
                }
                "setup" => use_setup(app, v)?,
                _ => {
                    let paper_ok = paper_known(app, v);
                    let p = &mut app.plot;
                    match k {
                        "area" if matches!(v, "extents" | "display" | "window") => {
                            p.area = v.into();
                            if v != "window" {
                                p.win = None;
                            }
                        }
                        "paper" if paper_ok => {
                            p.paper = v.into();
                            p.paper_mm = None;
                            p.paper_set = true;
                        }
                        "orient" if matches!(v, "landscape" | "portrait") => p.portrait = v == "portrait",
                        "scale" => {
                            p.scale = if v.is_empty() {
                                None
                            } else {
                                Some(v.parse::<f64>().ok().filter(|n| *n > 0.0).ok_or("plot.set: scale = a number > 0, or empty (fit)")?)
                            }
                        }
                        "ink" if matches!(v, "mono" | "color") => p.mono = v == "mono",
                        "dpi" if matches!(v, "0" | "600" | "300" | "150") => {
                            p.dpi = v.parse().map_err(|_| "plot.set: dpi = 0, 600, 300 or 150".to_string())?;
                        }
                        "pen" => p.pen = v.parse::<f64>().ok().filter(|w| (0.05..=2.0).contains(w)).ok_or("plot.set: pen = 0.05 … 2 mm")?,
                        "center" if matches!(v, "on" | "off" | "true" | "false") => p.center = v == "on" || v == "true",
                        "ox" => p.ox = v.parse::<f64>().ok().filter(|n| n.is_finite()).ok_or("plot.set: ox = a number of millimetres")?,
                        "oy" => p.oy = v.parse::<f64>().ok().filter(|n| n.is_finite()).ok_or("plot.set: oy = a number of millimetres")?,
                        "window" => {
                            let n: Vec<f64> = v.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).collect();
                            let [a, b, c, d] = n.as_slice() else { return Err("plot.set: window = minX,minY,maxX,maxY".into()) };
                            if !(a - c).abs().gt(&1e-9) || !(b - d).abs().gt(&1e-9) {
                                return Err("plot.set: the window has no area".into());
                            }
                            p.win =
                                Some(cc_cad_geom::geom::Bounds { min_x: a.min(*c), min_y: b.min(*d), max_x: a.max(*c), max_y: b.max(*d) });
                            p.area = "window".into();
                        }
                        _ => return Err(format!("plot.set: {k} = {v} is not an option")),
                    }
                }
            }
        }
        "plot.setup.use" => {
            let name = params.name.clone().ok_or("plot.setup.use: name is required")?;
            use_setup(app, &name)?;
        }
        "plot.setup.save" => setup_save(app, params.name.as_deref())?,
        "plot.setup.update" => setup_update(app, params.name.as_deref())?,
        "plot.setup.open" => {
            app.editor.as_ref().ok_or("plot.setup.open: no drawing is open for editing")?;
            app.plot.open = false;
            app.psdlg.open = true;
            app.psdlg.from_plot = true;
            app.psdlg.note.clear();
            let ps = {
                let ed = app.editor.as_ref().ok_or("plot.setup.open: no drawing is open for editing")?;
                page_setups(&ed.eng.doc())
            };
            app.psdlg.sel = current_setup_of(app).unwrap_or_else(|| ps.setups.first().map(|s| s.name.clone()).unwrap_or_default());
        }
        "plot.setup.close" => {
            app.psdlg.open = false;
            let from_plot = std::mem::take(&mut app.psdlg.from_plot);
            if from_plot {
                open(app);
            }
        }
        "plot.ps.sel" => app.psdlg.sel = params.name.clone().unwrap_or_default(),
        "plot.ps.new" => {
            let (ps, on_sheet, style) = manager_context(app)?;
            app.psdlg.form = Some(SetupForm::new(&ps, on_sheet, &style));
        }
        "plot.ps.edit" => {
            let (ps, _, _) = manager_context(app)?;
            let sel = app.psdlg.sel.clone();
            let Some(s) = pagesetup::find(&ps, &sel) else { return Err(format!("plot.ps.edit: there is no page setup \"{sel}\"")) };
            app.psdlg.form = Some(SetupForm::from_setup(s));
        }
        "plot.ps.rename" => ps_rename(app, params.name.as_deref())?,
        "plot.ps.delete" => ps_delete(app)?,
        "plot.ps.current" => ps_current(app)?,
        "plot.ps.save" => ps_save(app)?,
        "plot.ps.cancel" => app.psdlg.form = None,
        "plot.ps.paper.add" => ps_paper_add(app)?,
        "plot.ps.paper.remove" => {
            let name = params.name.clone().ok_or("plot.ps.paper.remove: name is required")?;
            ps_paper_remove(app, &name)?;
        }
        "plot.save" => save(app, params.name.as_deref())?,
        "plot.print" => open_print(app)?,
        "plot.publish" => {
            app.editor.as_ref().ok_or("plot.publish: no drawing is open for editing")?;
            publish(app)?;
        }
        other => return Err(format!("unknown command {other}")),
    }
    Ok(())
}

/// Is `key` a standard paper or one of the drawing's own?
fn paper_known(app: &UiApp, key: &str) -> bool {
    if paper_by_key(key).is_some() {
        return true;
    }
    let Some(ed) = app.editor.as_ref() else { return false };
    let ps = page_setups(&ed.eng.doc());
    key.strip_prefix("cust:").is_some_and(|n| ps.papers.iter().any(|p| p.name.eq_ignore_ascii_case(n)))
}

/// The manager's drawing side: its setups, whether a sheet is open, and the table a new setup starts with.
fn manager_context(app: &UiApp) -> Result<(PageSetups, bool, String), String> {
    let ed = app.editor.as_ref().ok_or("no drawing is open for editing")?;
    let doc = ed.eng.doc();
    let ps = page_setups(&doc);
    let layout = layout_name(&doc);
    let styles = plot_styles(&doc);
    let own = plotstyle::style_name_for(&styles, layout.as_deref());
    let style = if plotstyle::find_table(&styles, &own).is_some() { own } else { "monochrome".into() };
    Ok((ps, layout.is_some(), style))
}

/// The current setup's name for the open sheet or the model (None = none).
fn current_setup_of(app: &UiApp) -> Option<String> {
    let ed = app.editor.as_ref()?;
    let doc = ed.eng.doc();
    let ps = page_setups(&doc);
    let n = pagesetup::current_name(&ps, layout_name(&doc).as_deref());
    (!n.is_empty()).then_some(n)
}

/// `storeList` + `assignCurrent`'s style: one undo step for the list and, when a table is given, the sheet's or the
/// model's plot style.
fn apply_page_setups(app: &mut UiApp, next: &PageSetups, style: Option<(&Option<String>, &str)>, label: &str) -> Result<(), String> {
    let ed = app.editor.as_mut().ok_or("There is no drawing open for editing.")?;
    let mut doc = ed.eng.doc_mut();
    doc.change(label, |d| {
        let mut patch = Map::new();
        if pagesetup::is_empty(next) {
            patch.insert("pageSetups".into(), Value::Null);
        } else {
            patch.insert("pageSetups".into(), pagesetup::to_value(next));
        }
        if let Some((layout, name)) = style
            && !name.trim().is_empty()
        {
            let styles = plotstyle::clean_plot_styles(d.meta.get("plotStyles"));
            if let Some(ns) = plotstyle::assign(&styles, layout.as_deref(), name) {
                patch.insert("plotStyles".into(), plotstyle::to_value(&ns));
            }
        }
        d.set_meta(&patch)
    })
    .map_err(|e| e.to_string())
}

/// `assignCurrent`: make a setup the open sheet's or the model's current one, its table too (`setup.style`).
fn assign_current(app: &mut UiApp, ps: &PageSetups, name: &str) -> Result<Option<PageSetup>, String> {
    let (layout, next, s) = {
        let ed = app.editor.as_ref().ok_or("There is no drawing open for editing.")?;
        let doc = ed.eng.doc();
        let layout = layout_name(&doc);
        let next = pagesetup::assign(ps, layout.as_deref(), name).ok_or_else(|| format!("There is no page setup \"{name}\"."))?;
        let s = pagesetup::find(&next, name).cloned();
        (layout, next, s)
    };
    let style = s.as_ref().filter(|s| !s.style.is_empty()).map(|s| (&layout, s.style.as_str()));
    apply_page_setups(app, &next, style, &t("pagesetup.undo.current"))?;
    app.sync_editor();
    Ok(s)
}

/// `plot.setup.use` / the row's picker: the setup is current here and its choices are in the dialog.
fn use_setup(app: &mut UiApp, name: &str) -> Result<(), String> {
    let ed = app.editor.as_ref().ok_or("There is no drawing open for editing.")?;
    let ps = page_setups(&ed.eng.doc());
    let on_sheet = ed.eng.doc().layout().is_some();
    let s = assign_current(app, &ps, name)?;
    match s {
        Some(s) => {
            apply_setup(&mut app.plot, &s, on_sheet, true);
            app.plot.status = tv("pagesetup.set.current", &[("name", s.name)]);
        }
        None => {
            app.plot.setup.clear();
            app.plot.status.clear();
        }
    }
    Ok(())
}

/// `read()` into a setup and upsert it; `replace` is the setup a change replaces (a rename keeps its place).
fn upsert_from_dialog(app: &mut UiApp, name: &str, replace: Option<&str>) -> Result<(PageSetups, PageSetup), String> {
    let ed = app.editor.as_ref().ok_or("There is no drawing open for editing.")?;
    let doc = ed.eng.doc();
    let ps = page_setups(&doc);
    let on_sheet = doc.layout().is_some();
    let s = dialog_setup(&app.plot, name, on_sheet, &ps).map_err(err_text)?;
    let next = pagesetup::upsert(&ps, &setup_json(&s), replace).map_err(err_text)?;
    Ok((next, s))
}

fn setup_save(app: &mut UiApp, name: Option<&str>) -> Result<(), String> {
    let name = name.map(str::trim).unwrap_or("");
    if name.is_empty() {
        app.plot.status = t("pagesetup.plot.save.ask");
        return Err(t("pagesetup.plot.save.ask"));
    }
    let (next, s) = upsert_from_dialog(app, name, None)?;
    let layout = {
        let ed = app.editor.as_ref().ok_or("There is no drawing open for editing.")?;
        layout_name(&ed.eng.doc())
    };
    // Save as new makes it current here too, in the same undo step (the reference's assignCurrent)
    let next = pagesetup::assign(&next, layout.as_deref(), &s.name).unwrap_or(next);
    let style = (!s.style.is_empty()).then_some((&layout, s.style.as_str()));
    apply_page_setups(app, &next, style, &t("pagesetup.undo.make"))?;
    app.sync_editor();
    app.plot.setup = s.name.clone();
    app.plot.save_name.clear();
    app.plot.status = tv("pagesetup.made", &[("name", s.name)]);
    Ok(())
}

fn setup_update(app: &mut UiApp, name: Option<&str>) -> Result<(), String> {
    let from = name.map(str::to_string).unwrap_or_else(|| app.plot.setup.clone());
    if pagesetup::find(&page_setups_of(app)?, &from).is_none() {
        return Err("plot.setup.update: choose a page setup first".into());
    }
    let keep = s_name_or(app, &from);
    let (next, s) = upsert_from_dialog(app, &keep, Some(&from))?;
    apply_page_setups(app, &next, None, &t("pagesetup.undo.change"))?;
    app.sync_editor();
    app.plot.setup = s.name.clone();
    app.plot.status = tv("pagesetup.changed", &[("name", s.name)]);
    Ok(())
}

/// The name an update keeps: the dialog's own Save as name is empty there, so the setup's name.
fn s_name_or(app: &UiApp, from: &str) -> String {
    let n = app.plot.save_name.trim();
    if n.is_empty() { from.to_string() } else { n.to_string() }
}

fn page_setups_of(app: &UiApp) -> Result<PageSetups, String> {
    let ed = app.editor.as_ref().ok_or("There is no drawing open for editing.")?;
    Ok(page_setups(&ed.eng.doc()))
}

fn ps_save(app: &mut UiApp) -> Result<(), String> {
    let f = app.psdlg.form.clone().ok_or("plot.ps.save: no page setup form is open")?;
    let ps = page_setups_of(app)?;
    let s = form_setup(&f, &ps).map_err(err_text)?;
    let next = pagesetup::upsert(&ps, &setup_json(&s), f.from.as_deref()).map_err(err_text)?;
    let make = f.from.is_none();
    apply_page_setups(app, &next, None, &t(if make { "pagesetup.undo.make" } else { "pagesetup.undo.change" }))?;
    app.sync_editor();
    app.psdlg.sel = s.name.clone();
    app.psdlg.form = None;
    app.psdlg.note = tv(if make { "pagesetup.made" } else { "pagesetup.changed" }, &[("name", s.name.clone())]);
    if app.plot.setup.eq_ignore_ascii_case(&s.name) || f.from.as_deref().is_some_and(|x| app.plot.setup.eq_ignore_ascii_case(x)) {
        app.plot.setup = s.name;
    }
    Ok(())
}

fn ps_rename(app: &mut UiApp, to: Option<&str>) -> Result<(), String> {
    let to = to.map(str::trim).unwrap_or("");
    if to.is_empty() {
        return Err("plot.ps.rename: name is required".into());
    }
    let from = app.psdlg.sel.clone();
    let ps = page_setups_of(app)?;
    let Some(s) = pagesetup::find(&ps, &from) else { return Err(format!("plot.ps.rename: there is no page setup \"{from}\"")) };
    let mut setup = setup_json(s);
    if let Some(o) = setup.as_object_mut() {
        o.insert("name".into(), json!(to));
    } else {
        return Err("plot.ps.rename: the setup could not be read".into());
    }
    if pagesetup::clean_setup(Some(&setup)).is_none() {
        return Err(err_text("bad"));
    }
    let next = pagesetup::upsert(&ps, &setup, Some(&from)).map_err(err_text)?;
    apply_page_setups(app, &next, None, &t("pagesetup.undo.change"))?;
    app.sync_editor();
    app.psdlg.sel = to.to_string();
    app.psdlg.rename_from = None;
    app.psdlg.note = tv("pagesetup.changed", &[("name", to.to_string())]);
    Ok(())
}

fn ps_delete(app: &mut UiApp) -> Result<(), String> {
    let name = app.psdlg.sel.clone();
    let ps = page_setups_of(app)?;
    if pagesetup::find(&ps, &name).is_none() {
        return Err(format!("plot.ps.delete: there is no page setup \"{name}\""));
    }
    let next = pagesetup::remove(&ps, &name);
    apply_page_setups(app, &next, None, &t("pagesetup.undo.delete"))?;
    app.sync_editor();
    app.psdlg.sel = next.setups.first().map(|s| s.name.clone()).unwrap_or_default();
    app.psdlg.note = tv("pagesetup.deleted", &[("name", name)]);
    Ok(())
}

fn ps_current(app: &mut UiApp) -> Result<(), String> {
    let name = app.psdlg.sel.clone();
    let ps = page_setups_of(app)?;
    if pagesetup::find(&ps, &name).is_none() {
        return Err("plot.ps.current: select a page setup first".into());
    }
    assign_current(app, &ps, &name)?;
    app.sync_editor();
    app.psdlg.note = tv("pagesetup.set.current", &[("name", name)]);
    Ok(())
}

fn ps_paper_add(app: &mut UiApp) -> Result<(), String> {
    let ps = page_setups_of(app)?;
    let (w, h) = (num_text_or(&app.psdlg.paper_w, f64::NAN), num_text_or(&app.psdlg.paper_h, f64::NAN));
    let m = |i: usize| num_text_or(app.psdlg.paper_m.get(i).map_or("", String::as_str), 0.0);
    let def = json!({
        "name": app.psdlg.paper_name.trim(),
        "w": w,
        "h": h,
        "margins": { "left": m(0), "bottom": m(1), "right": m(2), "top": m(3) },
    });
    let next = pagesetup::add_paper(&ps, &def).map_err(|k| err_text(&format!("paper.{k}")))?;
    apply_page_setups(app, &next, None, &t("pagesetup.undo.paper"))?;
    app.sync_editor();
    let name = next.papers.last().map(|p| p.name.clone()).unwrap_or_default();
    app.psdlg.paper_name.clear();
    app.psdlg.note = tv("pagesetup.paper.added", &[("name", name)]);
    Ok(())
}

fn ps_paper_remove(app: &mut UiApp, name: &str) -> Result<(), String> {
    let ps = page_setups_of(app)?;
    let key = format!("cust:{name}");
    if ps.setups.iter().any(|s| s.paper.eq_ignore_ascii_case(&key)) {
        app.psdlg.note = tv("pagesetup.paper.used", &[("name", name.to_string())]);
        return Ok(());
    }
    let next = pagesetup::remove_paper(&ps, name);
    apply_page_setups(app, &next, None, &t("pagesetup.undo.paper"))?;
    app.sync_editor();
    app.psdlg.note = tv("pagesetup.paper.removed", &[("name", name.to_string())]);
    Ok(())
}

/// `setPlotStyle`: the table this sheet (or the model) plots with, kept with the drawing — one undo step.
fn set_style(app: &mut UiApp, name: &str) -> Result<(), String> {
    let (layout, styles) = {
        let ed = app.editor.as_ref().ok_or("There is no drawing open for editing.")?;
        let doc = ed.eng.doc();
        (layout_name(&doc), plot_styles(&doc))
    };
    let canonical = if name.trim().is_empty() {
        String::new()
    } else {
        plotstyle::find_table(&styles, name).map(|t| t.name).ok_or_else(|| format!("plot.set: there is no plot style table \"{name}\""))?
    };
    if !canonical.eq_ignore_ascii_case(&app.plot.style)
        && let Some(next) = plotstyle::assign(&styles, layout.as_deref(), &canonical)
    {
        {
            let ed = app.editor.as_mut().ok_or("There is no drawing open for editing.")?;
            let mut doc = ed.eng.doc_mut();
            doc.change(&t("plotstyle.undo.assign"), |d| {
                let mut patch = Map::new();
                patch.insert("plotStyles".into(), plotstyle::to_value(&next));
                d.set_meta(&patch)
            })
            .map_err(|e| e.to_string())?;
        }
        app.sync_editor();
    }
    app.plot.style = canonical;
    app.plot.mono = !app.plot.style.trim().eq_ignore_ascii_case("colour");
    Ok(())
}

fn open(app: &mut UiApp) {
    let (units, layout, styles, ps) = {
        let ed = match app.editor.as_ref() {
            Some(e) => e,
            None => return,
        };
        let doc = ed.eng.doc();
        let units = doc.meta.get("units").and_then(Value::as_str).unwrap_or("").to_string();
        (units, layout_name(&doc), plot_styles(&doc), page_setups(&doc))
    };
    let current = pagesetup::current(&ps, layout.as_deref()).cloned();
    let p = &mut app.plot;
    // PLOT starts from the sheet's or the model's current page setup (`pagesetup.js`: "PLOT starts from the current
    // one"): its paper, area, scale, centre and offset; a sheet keeps its own paper and only shows its setup's name.
    if let Some(s) = &current {
        apply_setup(p, s, layout.is_some(), false);
    } else {
        p.setup.clear();
        if !p.paper_set {
            p.paper = if matches!(units.as_str(), "inches" | "feet") { "letter".into() } else { "iso-a4".into() };
        }
    }
    // the sheet's or the model's own table; else the dialog keeps a table the drawing has, else monochrome
    let own = plotstyle::style_name_for(&styles, layout.as_deref());
    if plotstyle::find_table(&styles, &own).is_some() {
        p.style = own;
    } else if plotstyle::find_table(&styles, &p.style).is_none() {
        p.style = "monochrome".into();
    }
    p.mono = !p.style.trim().eq_ignore_ascii_case("colour");
    p.status.clear();
    p.open = true;
}

// -------------------------------------------------------------------------------------------------------------------
// Plotting

/// The sheet the dialog would plot, and the line that says what it is (cadcraft.js currentSheet).
fn current_sheet(app: &UiApp) -> (Option<cc_io_cad::plot::Sheet>, String) {
    let Some(ed) = app.editor.as_ref() else { return (None, String::new()) };
    let doc = ed.eng.doc();
    if let Some(lay) = doc.layout() {
        return (Some(layout_sheet(&doc, lay)), String::new());
    }
    let p = &app.plot;
    let area = match p.area.as_str() {
        "window" => p.win,
        "display" => ed.hs.borrow().view_box,
        _ => extents_of(&doc),
    };
    let Some(area) = area else {
        return (None, t(if p.area == "window" { "app.pick_window_plot" } else { "app.there_nothing_plot_yet" }));
    };
    let ps = page_setups(&doc);
    let sheet = match paper_options(p, &ps) {
        Some(o) => model_sheet_opts(&doc, &area, &o),
        None => model_sheet(&doc, &area, &p.paper, p.portrait, p.scale),
    };
    let info = match &sheet.scale {
        Some(sc) => {
            let mm = |v: f64| fmt(cc_cad::js::round(v * 10.0) / 10.0);
            let mut line = tv(
                if sc.fits { "app.plot.area" } else { "app.plot.area.toobig" },
                &[("scale", sc.label.clone()), ("w", mm((area.max_x - area.min_x) * sc.s)), ("h", mm((area.max_y - area.min_y) * sc.s))],
            );
            // the area comes out tiny on the paper: usually the drawing's Units are not what it was drawn in
            let a_mm = (area.max_x - area.min_x) * sc.s;
            let b_mm = (area.max_y - area.min_y) * sc.s;
            if sc.fits && a_mm < sheet.w * 0.1 && b_mm < sheet.h * 0.1 {
                let u = match doc.meta.get("units").and_then(Value::as_str) {
                    Some(u @ ("millimeters" | "centimeters" | "meters" | "inches" | "feet")) => t(&format!("props.units.{u}")),
                    _ => t("props.units.none"),
                };
                line.push(' ');
                line.push_str(&tv("app.plot.area.tiny", &[("units", u)]));
            }
            line
        }
        None => String::new(),
    };
    (Some(sheet), info)
}

/// Plot with the dialog's settings and save the PDF (`name` = the file name; default the drawing's name).
pub fn save(app: &mut UiApp, name: Option<&str>) -> Result<(), String> {
    out(app, name, false)
}

/// "Open to print": plot and show the PDF where it can be printed (cadcraft-ui.js plotUi.open: the browser's new tab;
/// the desktop's PDF viewer), then close the dialog.
pub fn open_print(app: &mut UiApp) -> Result<(), String> {
    out(app, None, true)
}

/// A file name the platform takes (`safeName`).
fn safe_name(n: &str) -> String {
    let mut out: String =
        n.chars().map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
    if !out.to_ascii_lowercase().ends_with(".pdf") {
        out.push_str(".pdf");
    }
    out
}

fn out(app: &mut UiApp, name: Option<&str>, to_print: bool) -> Result<(), String> {
    let (sheet, info) = current_sheet(app);
    let sheet = sheet.ok_or(if info.is_empty() { "There is nothing to plot.".to_string() } else { info })?;
    let ed = app.editor.as_ref().ok_or("plot.save: no drawing is open for editing")?;
    let (bytes, list_w, list_h, file, scale_label, missing, pics) = {
        let doc = ed.eng.doc();
        let styles = plot_styles(&doc);
        let table = plot_table(&styles, &app.plot.style, app.plot.mono);
        let list = display_list_with(&doc, &sheet, app.plot.mono, table.as_ref());
        let dname = match doc.meta.get("name") {
            Some(v) if js::truthy(Some(v)) => js::to_js_string(v),
            _ => "Drawing1".into(),
        };
        let lay = doc.layout().map(|l| l.name.clone());
        let title = match &lay {
            Some(l) => format!("{dname} – {l}"),
            None => dname.clone(),
        };
        let date = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0).floor();
        let pdf = to_pdf_dpi(&list, app.plot.pen, &title, date, true, f64::from(app.plot.dpi));
        let file = format!("{dname}{}.pdf", lay.map(|l| format!("-{l}")).unwrap_or_default());
        (pdf.bytes, list.w, list.h, file, sheet.scale.as_ref().map(|s| s.label.clone()), pdf.missing, (pdf.pictures, pdf.shrunk, pdf.kept))
    };
    let clean = safe_name(&name.map_or_else(|| file.clone(), str::to_string));
    let n = bytes.len();
    let mut shown = None;
    if to_print {
        let open = app.services.open_pdf.as_mut().ok_or("Opening a PDF to print is not available here.")?;
        shown = Some(open(&clean, &bytes)?);
    } else {
        let saved = match app.services.save.as_mut() {
            Some(save) => save(&clean, bytes)?,
            None => return Err("Saving is not available here.".into()),
        };
        if saved.is_none() {
            app.plot.status = t("app.not_saved");
            return Ok(());
        }
    }
    let mut vars = vec![("name", clean.clone()), ("bytes", group3(n)), ("w", fmt(list_w)), ("h", fmt(list_h))];
    let key = match scale_label {
        Some(s) => {
            vars.push(("scale", s));
            "app.plot.done.scale"
        }
        None => "app.plot.done",
    };
    let line = tv(key, &vars);
    app.plot.status = line.clone();
    if let Some(ed) = app.editor.as_mut() {
        let mut hs = ed.hs.borrow_mut();
        hs.log.push_back(line);
        if missing > 0 {
            hs.log.push_back(format!("  {}", tv("app.plot.missing_chars", &[("n", missing.to_string())])));
        }
        let (n, shrunk, kept) = pics;
        if n > 0 {
            let cap = if shrunk > 0 { app.plot.dpi.to_string() } else { String::new() };
            hs.log.push_back(format!("  {}", tv("app.plot.pictures", &[("n", n.to_string()), ("cap", cap)])));
        }
        if kept > 0 {
            hs.log.push_back(format!("  {}", tv("app.plot.pictures_jpeg", &[("n", kept.to_string())])));
        }
        match shown {
            // the web build's new tab says 0.5's words; the desktop's viewer its own
            Some(true) if cfg!(target_arch = "wasm32") => hs.log.push_back(t("app.pdf_opened_new_tab")),
            Some(true) => hs.log.push_back("  The PDF opened in your PDF viewer: print it from there.".into()),
            Some(false) => hs.log.push_back(t("app.browser_blocked_new_tab")),
            None => {}
        }
    }
    if shown.is_some() {
        app.plot.open = false;
    }
    Ok(())
}

/// PUBLISH from the dialog: every sheet into one PDF, its own paper (and orientation) and a bookmark each, with the
/// sheet's own plot style table, else the dialog's (`layertools.js` PUBLISH).
fn publish(app: &mut UiApp) -> Result<(), String> {
    let (bytes, names, base, missing) = {
        let ed = app.editor.as_ref().ok_or("plot.publish: no drawing is open for editing")?;
        let doc = ed.eng.doc();
        if doc.layouts.is_empty() {
            return Err(t("publish.nosheets"));
        }
        let styles = plot_styles(&doc);
        let fallback = plot_table(&styles, &app.plot.style, app.plot.mono);
        let mut lists: Vec<DisplayList> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for l in &doc.layouts {
            let own = plotstyle::style_name_for(&styles, Some(&l.name));
            let table = plotstyle::find_table(&styles, &own).or_else(|| fallback.clone());
            lists.push(display_list_with(&doc, &layout_sheet(&doc, l), app.plot.mono, table.as_ref()));
            names.push(l.name.clone());
        }
        let base = match doc.meta.get("name") {
            Some(v) if js::truthy(Some(v)) => js::to_js_string(v),
            _ => "Drawing1".into(),
        };
        let date = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0).floor();
        let pdf = to_pdf_pages(&lists, app.plot.pen, &base, &names, date, true);
        (pdf.bytes, names, base, pdf.missing)
    };
    let file = safe_name(&base);
    let saved = match app.services.save.as_mut() {
        Some(save) => save(&file, bytes)?,
        None => return Err("Saving is not available here.".into()),
    };
    if saved.is_none() {
        app.plot.status = t("app.not_saved");
        return Ok(());
    }
    let list = list_of(&names);
    let line = tv("publish.done", &[("n", names.len().to_string()), ("file", file), ("list", list)]);
    app.plot.status = line.clone();
    app.plot.open = false;
    if let Some(ed) = app.editor.as_mut() {
        let mut hs = ed.hs.borrow_mut();
        hs.log.push_back(line);
        if missing > 0 {
            hs.log.push_back(format!("  {}", tv("publish.missing", &[("n", missing.to_string())])));
        }
    }
    Ok(())
}

/// `listOf`: the first eight names, then " …".
fn list_of(names: &[String]) -> String {
    let mut s = names.iter().take(8).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > 8 {
        s.push_str(" …");
    }
    s
}

/// `n.toLocaleString('en-US')`.
fn group3(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

// -------------------------------------------------------------------------------------------------------------------
// The windows

/// The width of the Plot dialog's choices (its 19rem column less the labels).
const COMBO_W: f32 = 178.0;

/// The dialog window.
pub fn window(app: &mut UiApp, ctx: &egui::Context) {
    if !app.plot.open || app.editor.is_none() {
        return;
    }
    let tok = app.tokens;
    let (sheet, info) = current_sheet(app);
    let (on_sheet, mut papers, setups, style_names, scales) = {
        let Some(ed) = app.editor.as_ref() else { return };
        let doc = ed.eng.doc();
        let ps = page_setups(&doc);
        let styles = plot_styles(&doc);
        let on_sheet = doc.layout().is_some();
        (on_sheet, paper_defs(&ps), setup_names(&ps, on_sheet), plotstyle::table_names(&styles), scale_list(&doc))
    };
    // a setup's paper that has no listed key: the reference adds it to the list with its size
    if let Some((w, h)) = app.plot.paper_mm {
        papers.push((String::new(), tv("pagesetup.paper.size", &[("w", fmt(w)), ("h", fmt(h))])));
    }
    // the sheet's own note, read before the dialog borrows the drawing's choices
    let sheet_note = app.editor.as_ref().and_then(|ed| {
        let doc = ed.eng.doc();
        doc.layout().map(|l| {
            let key = l.paper.get("key").and_then(Value::as_str).unwrap_or("");
            let label = paper_by_key(key).map_or_else(
                || {
                    let n = |k: &str| l.paper.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                    format!("{} × {} {}", fmt(n("w")), fmt(n("h")), l.paper.get("unit").and_then(Value::as_str).unwrap_or(""))
                },
                |x| paper_label(x, &t),
            );
            (l.name.clone(), label)
        })
    });
    let list = {
        let ed = match app.editor.as_ref() {
            Some(e) => e,
            None => return,
        };
        let doc = ed.eng.doc();
        let styles = plot_styles(&doc);
        let table = preview_table(&styles, &app.plot.style);
        sheet.as_ref().map(|s| display_list_with(&doc, s, app.plot.mono, table.as_ref()))
    };
    let sheets = app.editor.as_ref().map_or(0, |e| e.eng.doc().layouts.len());
    let mut act: Vec<(String, String)> = Vec::new();
    let mut do_save = false;
    let mut do_print = false;
    let mut publish_now = false;
    let mut pick = false;
    let mut open = true;
    {
        let p = &mut app.plot;
        crate::shell::Dialog::new(t("ui.plot_pdf"))
            .open(&mut open)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .collapsible(false)
            .show(ctx, |ui| {
                // 0.5 / 0.7 `.cc-plot-body`: the options in a 19rem column (a 1 px rule at its right), the preview beside it
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(272.0);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        if on_sheet {
                            if let Some((name, label)) = &sheet_note {
                                crate::shell::note(ui, &tok, &tv("app.plot.sheet", &[("name", name.clone()), ("paper", label.clone())]));
                            }
                        } else {
                            crate::shell::note(ui, &tok, &t("app.plots_model_onto_sheet"));
                        }
                        // the page setup row (0.12.1 ORS3.1), right under the note
                        ui.add_space(4.0);
                        egui::Grid::new("plot_setup").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label(t("pagesetup.plot.label"));
                            ui.horizontal(|ui| {
                                let cur = if p.setup.is_empty() { t("pagesetup.none") } else { p.setup.clone() };
                                egui::ComboBox::from_id_salt("plot_setup_pick").width(COMBO_W - 96.0).selected_text(cur).show_ui(
                                    ui,
                                    |ui| {
                                        if ui.selectable_label(p.setup.is_empty(), t("pagesetup.none")).clicked() {
                                            act.push(("setup".into(), String::new()));
                                        }
                                        for n in &setups {
                                            if ui.selectable_label(p.setup.eq_ignore_ascii_case(n), n).clicked() {
                                                act.push(("setup".into(), n.clone()));
                                            }
                                        }
                                    },
                                );
                                if ui
                                    .add_enabled(!p.setup.is_empty(), crate::shell::Btn::new(t("pagesetup.plot.update")))
                                    .on_hover_text(t("pagesetup.plot.update.title"))
                                    .clicked()
                                {
                                    act.push(("update".into(), p.setup.clone()));
                                }
                                if ui
                                    .add(crate::shell::Btn::new(t("pagesetup.plot.manage")))
                                    .on_hover_text(t("pagesetup.plot.manage.title"))
                                    .clicked()
                                {
                                    act.push(("manage".into(), String::new()));
                                }
                            });
                            ui.end_row();
                            ui.label(t("pagesetup.plot.save.label"));
                            ui.horizontal(|ui| {
                                ui.add(
                                    egui::TextEdit::singleline(&mut p.save_name)
                                        .desired_width(COMBO_W - 132.0)
                                        .hint_text(t("pagesetup.plot.name.ph")),
                                );
                                if ui
                                    .add_enabled(!p.save_name.trim().is_empty(), crate::shell::Btn::new(t("pagesetup.plot.save")))
                                    .on_hover_text(t("pagesetup.plot.save.title"))
                                    .clicked()
                                {
                                    act.push(("save".into(), p.save_name.trim().to_string()));
                                }
                            });
                            ui.end_row();
                        });
                        if !on_sheet {
                            ui.add_space(8.0);
                            egui::Grid::new("plot_opts").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                                ui.label(t("ui.area"));
                                ui.horizontal(|ui| {
                                    let areas = [
                                        ("extents", t("ui.everything_extents")),
                                        ("display", t("ui.what_screen")),
                                        ("window", t("ui.a_window")),
                                    ];
                                    let cur = areas.iter().find(|(k, _)| *k == p.area).map(|(_, l)| l.clone()).unwrap_or_default();
                                    egui::ComboBox::from_id_salt("plot_area")
                                        .width(if p.area == "window" { COMBO_W - 48.0 } else { COMBO_W })
                                        .selected_text(cur)
                                        .show_ui(ui, |ui| {
                                            for (k, l) in &areas {
                                                if ui.selectable_label(*k == p.area, l).clicked() {
                                                    act.push(("area".into(), (*k).into()));
                                                }
                                            }
                                        });
                                    if p.area == "window" && ui.small_button(t("ui.pick")).clicked() {
                                        pick = true;
                                    }
                                });
                                ui.end_row();
                                ui.label(t("ui.paper"));
                                let cur = paper_name_from(&papers, &p.paper);
                                egui::ComboBox::from_id_salt("plot_paper").width(COMBO_W).selected_text(cur).show_ui(ui, |ui| {
                                    for (key, label) in &papers {
                                        if ui.selectable_label(*key == p.paper, label).clicked() {
                                            act.push(("paper".into(), key.clone()));
                                        }
                                    }
                                });
                                ui.end_row();
                                ui.label(t("ui.orientation"));
                                egui::ComboBox::from_id_salt("plot_orient")
                                    .width(COMBO_W)
                                    .selected_text(t(if p.portrait { "ui.portrait" } else { "ui.landscape" }))
                                    .show_ui(ui, |ui| {
                                        if ui.selectable_label(!p.portrait, t("ui.landscape")).clicked() {
                                            act.push(("orient".into(), "landscape".into()));
                                        }
                                        if ui.selectable_label(p.portrait, t("ui.portrait")).clicked() {
                                            act.push(("orient".into(), "portrait".into()));
                                        }
                                    });
                                ui.end_row();
                                ui.label(t("ui.scale"));
                                let cur = match p.scale {
                                    None => t("app.fit_paper"),
                                    Some(n) => {
                                        scales.iter().find(|x| x.n == n).map_or_else(|| format!("1:{}", fmt(n)), |x| x.label.clone())
                                    }
                                };
                                egui::ComboBox::from_id_salt("plot_scale").width(COMBO_W).selected_text(cur).show_ui(ui, |ui| {
                                    if ui.selectable_label(p.scale.is_none(), t("app.fit_paper")).clicked() {
                                        act.push(("scale".into(), String::new()));
                                    }
                                    for x in &scales {
                                        if ui.selectable_label(p.scale == Some(x.n), &x.label).clicked() {
                                            act.push(("scale".into(), js::num_to_string(x.n)));
                                        }
                                    }
                                });
                                ui.end_row();
                            });
                        }
                        ui.add_space(8.0);
                        crate::shell::sec_break_in(ui, &tok);
                        egui::Grid::new("plot_style_pen").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label(t("plotstyle.plot.label"));
                            ui.horizontal(|ui| {
                                let cur = if p.style.is_empty() {
                                    t("pagesetup.style.none")
                                } else if plotstyle::builtin_table(&p.style).is_some() {
                                    t(&format!("plotstyle.builtin.{}", pagesetup::bare_style(&p.style)))
                                } else {
                                    p.style.clone()
                                };
                                egui::ComboBox::from_id_salt("plot_style").width(COMBO_W - 108.0).selected_text(cur).show_ui(ui, |ui| {
                                    for (n, builtin) in &style_names {
                                        let label = if *builtin { t(&format!("plotstyle.builtin.{n}")) } else { n.clone() };
                                        if ui.selectable_label(p.style.eq_ignore_ascii_case(n), label).clicked() {
                                            act.push(("style".into(), n.clone()));
                                        }
                                    }
                                });
                                if ui.add(crate::shell::Btn::new(t("plotstyle.plot.edit"))).clicked() {
                                    act.push(("style-edit".into(), String::new()));
                                }
                            });
                            ui.end_row();
                            ui.label(t("ui.line_weight"));
                            egui::ComboBox::from_id_salt("plot_pen")
                                .width(COMBO_W)
                                .selected_text(format!("{} mm", cc_cad::js::to_fixed(p.pen, 2)))
                                .show_ui(ui, |ui| {
                                    for w in PEN_WIDTHS {
                                        if ui.selectable_label(p.pen == w, format!("{} mm", cc_cad::js::to_fixed(w, 2))).clicked() {
                                            act.push(("pen".into(), cc_cad::js::num_to_string(w)));
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label(t("ui.plot.pictures"));
                            let dpi_label =
                                |d: u32| if d == 0 { t("ui.plot.pictures.own") } else { tv("ui.plot.dpi", &[("n", d.to_string())]) };
                            egui::ComboBox::from_id_salt("plot_dpi").width(COMBO_W).selected_text(dpi_label(p.dpi)).show_ui(ui, |ui| {
                                for d in [0u32, 600, 300, 150] {
                                    if ui.selectable_label(p.dpi == d, dpi_label(d)).clicked() {
                                        act.push(("dpi".into(), d.to_string()));
                                    }
                                }
                            });
                            ui.end_row();
                            if !on_sheet {
                                ui.label(t("pagesetup.f.offset"));
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut p.center, t("pagesetup.f.center")).changed() {
                                        act.push(("center".into(), if p.center { "on".into() } else { "off".into() }));
                                    }
                                    ui.add_enabled_ui(!p.center, |ui| {
                                        let ox =
                                            ui.add(egui::DragValue::new(&mut p.ox).speed(0.5).range(-10_000.0..=10_000.0).suffix(" mm"));
                                        if ox.changed() {
                                            act.push(("ox".into(), js::num_to_string(p.ox)));
                                        }
                                        let oy =
                                            ui.add(egui::DragValue::new(&mut p.oy).speed(0.5).range(-10_000.0..=10_000.0).suffix(" mm"));
                                        if oy.changed() {
                                            act.push(("oy".into(), js::num_to_string(p.oy)));
                                        }
                                    });
                                });
                                ui.end_row();
                            }
                        });
                        if !info.is_empty() {
                            ui.add_space(8.0);
                            crate::shell::note(ui, &tok, &info);
                        }
                    });
                    // the column's rule (`.cc-plot-opts`: border-right 1 px line), from the head's rule to the foot's
                    let r = ui.min_rect();
                    ui.add_space(15.0);
                    let x = ui.cursor().left() - 0.5;
                    ui.painter()
                        .line_segment([egui::pos2(x, r.top() - 14.0), egui::pos2(x, r.bottom() + 14.0)], egui::Stroke::new(1.0, tok.line));
                    ui.add_space(1.0);
                    // the preview: the sheet in white with the plotted lines, as tall as the paper's shape asks
                    let pw = 360.0_f32;
                    let ph = list
                        .as_ref()
                        .filter(|l| l.w > 0.0 && l.h > 0.0)
                        .map_or(220.0, |l| ((f64::from(pw) - 24.0) * l.h / l.w + 24.0) as f32)
                        .clamp(160.0, 380.0);
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(pw, ph), egui::Sense::hover());
                    let painter = ui.painter_at(rect);
                    // `.cc-plot-preview`: the ink at 12 % over the sheet
                    painter.rect_filled(rect, 0.0, crate::theme::mix(tok.rule, tok.canvas_bg, 0.12));
                    if let Some(list) = list.as_ref() {
                        preview(&painter, rect, list, p.pen);
                    }
                });
                // `.cc-plot-foot`: the status at the left, then Publish, Open to print and Download PDF at the right
                let status = p.status.clone();
                crate::shell::foot_split(
                    ui,
                    |ui| {
                        if !status.is_empty() {
                            crate::shell::note(ui, &tok, &status);
                        }
                    },
                    |ui| {
                        if sheets >= 2 && ui.add(crate::shell::Btn::new(t("plot.publish"))).on_hover_text(t("plot.publish.title")).clicked()
                        {
                            publish_now = true;
                        }
                        if ui.add_enabled(sheet.is_some(), crate::shell::Btn::new(t("ui.open_print"))).clicked() {
                            do_print = true;
                        }
                        if ui.add_enabled(sheet.is_some(), crate::shell::Btn::primary(t("ui.download_pdf"))).clicked() {
                            do_save = true;
                        }
                    },
                );
            });
    }
    if !open {
        app.plot.open = false;
    }
    for (k, v) in act {
        match k.as_str() {
            "setup" => app.run_ui_pub("plot.setup.use", &Params { name: Some(v), ..Default::default() }),
            "update" => app.run_ui_pub("plot.setup.update", &Params { name: Some(v), ..Default::default() }),
            "manage" => app.run_ui_pub("plot.setup.open", &Params::default()),
            "save" => app.run_ui_pub("plot.setup.save", &Params { name: Some(v), ..Default::default() }),
            "style" => app.run_ui_pub("plot.set", &Params { name: Some(format!("style={v}")), ..Default::default() }),
            "style-edit" => app.run_ui_pub("cmd.line", &Params { name: Some("PLOTSTYLES".into()), ..Default::default() }),
            _ => app.run_ui_pub("plot.set", &Params { name: Some(format!("{k}={v}")), ..Default::default() }),
        }
    }
    if pick {
        // the dialog steps aside; _PLOTWIN asks the two corners, then opens it again
        app.plot.open = false;
        app.run_ui_pub("cmd.line", &Params { name: Some("_PLOTWIN".into()), ..Default::default() });
    }
    if do_save {
        app.run_ui_pub("plot.save", &Params::default());
    }
    if do_print {
        app.run_ui_pub("plot.print", &Params::default());
    }
    if publish_now {
        app.run_ui_pub("plot.publish", &Params::default());
    }
}

/// The label of a paper key in the combo, from `paperDefs`.
fn paper_name_from(defs: &[(String, String)], key: &str) -> String {
    defs.iter().find(|(k, _)| k == key).map(|(_, l)| l.clone()).unwrap_or_else(|| key.to_string())
}

// -------------------------------------------------------------------------------------------------------------------
// The page setup manager

/// The page setup manager (`PAGESETUP`, and Manage… in the Plot dialog). Its list, form, rename row and paper sizes
/// are `pagesetup-ui.js`'s; every change to the drawing goes through a `plot.ps.*` command (one undo step each).
pub fn pagesetup_window(app: &mut UiApp, ctx: &egui::Context) {
    if !app.psdlg.open || app.editor.is_none() {
        return;
    }
    let tok = app.tokens;
    let (ps, on_sheet, layout, defs, tables, scales, current) = {
        let Some(ed) = app.editor.as_ref() else { return };
        let doc = ed.eng.doc();
        let ps = page_setups(&doc);
        let styles = plot_styles(&doc);
        let layout = layout_name(&doc);
        let current = pagesetup::current_name(&ps, layout.as_deref());
        let defs = paper_defs(&ps);
        let tables = plotstyle::table_names(&styles);
        let scales = scale_list(&doc);
        (ps, layout.is_some(), layout, defs, tables, scales, current)
    };
    let rows: Vec<(String, String, String, String)> = ps
        .setups
        .iter()
        .map(|s| {
            let paper = paper_name(&ps, &s.paper);
            let paper = if s.orient == "portrait" { format!("{paper} {}", t("pagesetup.portrait.short")) } else { paper };
            let plot = format!("{}, {}", t(&format!("pagesetup.area.{}", s.area)), scale_label_of(s, &scales));
            (s.name.clone(), paper, plot, s.style.clone())
        })
        .collect();
    let mut cmds: Vec<(String, String)> = Vec::new();
    let mut shown = true;
    {
        let dlg = &mut app.psdlg;
        crate::shell::Dialog::new(t("pagesetup.title"))
            .open(&mut shown)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .collapsible(false)
            .show(ctx, |ui| {
                ui.set_width(640.0);
                let where_line = match &layout {
                    Some(name) => tv(
                        "pagesetup.where.sheet",
                        &[("name", name.clone()), ("setup", if current.is_empty() { t("pagesetup.none") } else { current.clone() })],
                    ),
                    None => {
                        tv("pagesetup.where.model", &[("setup", if current.is_empty() { t("pagesetup.none") } else { current.clone() })])
                    }
                };
                crate::shell::note(ui, &tok, &where_line);
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    egui::Grid::new("ps_list").num_columns(5).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                        for k in ["name", "paper", "plot", "style", "current"] {
                            ui.label(egui::RichText::new(t(&format!("pagesetup.col.{k}"))).strong());
                        }
                        ui.end_row();
                        for (name, paper, plot, style) in &rows {
                            let selected = dlg.sel.eq_ignore_ascii_case(name);
                            let r = ui.selectable_label(selected, name);
                            if r.clicked() {
                                dlg.sel = name.clone();
                            }
                            if r.double_clicked() {
                                dlg.sel = name.clone();
                                if let Some(s) = pagesetup::find(&ps, name) {
                                    dlg.form = Some(SetupForm::from_setup(s));
                                }
                            }
                            ui.label(paper);
                            ui.label(plot);
                            let sl = if style.is_empty() {
                                String::new()
                            } else if plotstyle::builtin_table(style).is_some() {
                                t(&format!("plotstyle.builtin.{}", pagesetup::bare_style(style)))
                            } else {
                                style.clone()
                            };
                            ui.label(sl);
                            ui.label(if name.eq_ignore_ascii_case(&current) { "✓" } else { "" }).on_hover_text(t("pagesetup.is.current"));
                            ui.end_row();
                        }
                    });
                    if rows.is_empty() {
                        crate::shell::note(ui, &tok, &t("pagesetup.none.made"));
                    }
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let has_sel = rows.iter().any(|(n, ..)| n.eq_ignore_ascii_case(&dlg.sel));
                    if ui.add_enabled(has_sel, crate::shell::Btn::new(t("pagesetup.current"))).clicked() {
                        cmds.push(("current".into(), String::new()));
                    }
                    if ui.add(crate::shell::Btn::new(t("pagesetup.new"))).clicked() {
                        cmds.push(("new".into(), String::new()));
                    }
                    if ui.add_enabled(has_sel, crate::shell::Btn::new(t("pagesetup.modify"))).clicked() {
                        cmds.push(("modify".into(), String::new()));
                    }
                    if ui.add_enabled(has_sel, crate::shell::Btn::new(t("pagesetup.rename"))).clicked() {
                        dlg.rename_from = Some(dlg.sel.clone());
                        dlg.rename_to = dlg.sel.clone();
                    }
                    if ui.add_enabled(has_sel, crate::shell::Btn::new(t("pagesetup.delete"))).clicked() {
                        cmds.push(("delete".into(), String::new()));
                    }
                });
                if let Some(from) = dlg.rename_from.clone() {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(tv("pagesetup.modify.title", &[("name", from.clone())]));
                        ui.add(egui::TextEdit::singleline(&mut dlg.rename_to).desired_width(200.0).char_limit(64));
                        if ui.add(crate::shell::Btn::new(t("pagesetup.rename.save"))).clicked() {
                            cmds.push(("rename".into(), dlg.rename_to.trim().to_string()));
                        }
                        if ui.add(crate::shell::Btn::new(t("pagesetup.cancel"))).clicked() {
                            dlg.rename_from = None;
                        }
                    });
                }
                if dlg.form.is_some() {
                    ui.add_space(8.0);
                    crate::shell::sec_break_in(ui, &tok);
                    form_section(dlg, ui, &defs, &tables, &scales, on_sheet, &mut cmds);
                }
                ui.add_space(10.0);
                crate::shell::sec_break_in(ui, &tok);
                ui.label(egui::RichText::new(t("pagesetup.papers")).strong());
                let used: Vec<String> = ps.papers.iter().map(|p| p.name.clone()).collect();
                for name in &used {
                    ui.horizontal(|ui| {
                        if let Some(p) = ps.papers.iter().find(|p| p.name.eq_ignore_ascii_case(name)) {
                            crate::shell::note(
                                ui,
                                &tok,
                                &tv(
                                    "pagesetup.paper.line",
                                    &[
                                        ("name", p.name.clone()),
                                        ("w", fmt(p.w)),
                                        ("h", fmt(p.h)),
                                        ("l", fmt(p.margins.left)),
                                        ("b", fmt(p.margins.bottom)),
                                        ("r", fmt(p.margins.right)),
                                        ("tp", fmt(p.margins.top)),
                                    ],
                                ),
                            );
                        }
                        if ui.add(egui::Button::new("×")).on_hover_text(t("pagesetup.paper.remove")).clicked() {
                            cmds.push(("paper-remove".into(), name.clone()));
                        }
                    });
                }
                if ps.papers.is_empty() {
                    crate::shell::note(ui, &tok, &t("pagesetup.paper.none"));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut dlg.paper_name)
                            .desired_width(120.0)
                            .hint_text(t("pagesetup.paper.name"))
                            .char_limit(64),
                    );
                    ui.add(egui::TextEdit::singleline(&mut dlg.paper_w).desired_width(56.0).hint_text(t("pagesetup.paper.w")));
                    ui.add(egui::TextEdit::singleline(&mut dlg.paper_h).desired_width(56.0).hint_text(t("pagesetup.paper.h")));
                    for (i, key) in ["m-left", "m-bottom", "m-right", "m-top"].iter().enumerate() {
                        let label = t(&format!("pagesetup.paper.{key}"));
                        if let Some(slot) = dlg.paper_m.get_mut(i) {
                            ui.add(egui::TextEdit::singleline(slot).desired_width(46.0).hint_text(label));
                        }
                    }
                    if ui.add(crate::shell::Btn::new(t("pagesetup.paper.add"))).on_hover_text(t("pagesetup.paper.add.title")).clicked() {
                        cmds.push(("paper-add".into(), String::new()));
                    }
                });
                let note = dlg.note.clone();
                crate::shell::foot_split(
                    ui,
                    |ui| {
                        if !note.is_empty() {
                            crate::shell::note(ui, &tok, &note);
                        }
                    },
                    |ui| {
                        if ui.add(crate::shell::Btn::primary(t("pagesetup.close"))).clicked() {
                            cmds.push(("close".into(), String::new()));
                        }
                    },
                );
            });
    }
    if !shown {
        app.psdlg.open = false;
        let from_plot = std::mem::take(&mut app.psdlg.from_plot);
        if from_plot {
            open(app);
        }
    }
    for (k, v) in cmds {
        let (id, p) = match k.as_str() {
            "close" => {
                app.psdlg.open = false;
                let from_plot = std::mem::take(&mut app.psdlg.from_plot);
                if from_plot {
                    open(app);
                }
                continue;
            }
            "current" => ("plot.ps.current", Params::default()),
            "new" => ("plot.ps.new", Params::default()),
            "modify" => ("plot.ps.edit", Params::default()),
            "delete" => ("plot.ps.delete", Params::default()),
            "save" => ("plot.ps.save", Params::default()),
            "rename" => ("plot.ps.rename", Params { name: Some(v), ..Default::default() }),
            "paper-add" => ("plot.ps.paper.add", Params::default()),
            "paper-remove" => ("plot.ps.paper.remove", Params { name: Some(v), ..Default::default() }),
            _ => continue,
        };
        app.run_ui_pub(id, &p);
    }
}

/// The manager's setup form: the reference's fields in its order.
fn form_section(
    dlg: &mut PageSetupDlg,
    ui: &mut egui::Ui,
    defs: &[(String, String)],
    tables: &[(String, bool)],
    scales: &[cc_io_cad::plot::ScaleDef],
    on_sheet: bool,
    cmds: &mut Vec<(String, String)>,
) {
    let Some(f) = dlg.form.as_mut() else { return };
    ui.label(
        egui::RichText::new(match &f.from {
            Some(n) => tv("pagesetup.modify.title", &[("name", n.clone())]),
            None => t("pagesetup.new.title"),
        })
        .strong(),
    );
    egui::Grid::new("ps_form").num_columns(2).spacing([10.0, 5.0]).show(ui, |ui| {
        ui.label(t("pagesetup.f.name"));
        ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(240.0).char_limit(64));
        ui.end_row();
        ui.label(t("pagesetup.f.paper"));
        let cur = paper_name_from(defs, &f.paper);
        egui::ComboBox::from_id_salt("ps_paper").width(240.0).selected_text(cur).show_ui(ui, |ui| {
            for (key, label) in defs {
                if ui.selectable_label(*key == f.paper, label).clicked() {
                    f.paper = key.clone();
                }
            }
        });
        ui.end_row();
        ui.label(t("pagesetup.f.orient"));
        egui::ComboBox::from_id_salt("ps_orient")
            .width(240.0)
            .selected_text(t(if f.orient == "portrait" { "ui.portrait" } else { "ui.landscape" }))
            .show_ui(ui, |ui| {
                if ui.selectable_label(f.orient != "portrait", t("ui.landscape")).clicked() {
                    f.orient = "landscape".into();
                }
                if ui.selectable_label(f.orient == "portrait", t("ui.portrait")).clicked() {
                    f.orient = "portrait".into();
                }
            });
        ui.end_row();
        ui.label(t("pagesetup.f.area"));
        let areas: &[&str] = if on_sheet { &["layout"] } else { &["extents", "display", "window"] };
        egui::ComboBox::from_id_salt("ps_area")
            .width(240.0)
            .selected_text(t(&format!("pagesetup.area.{}", if on_sheet { "layout" } else { f.area.as_str() })))
            .show_ui(ui, |ui| {
                for a in areas {
                    if ui.selectable_label(f.area.as_str() == *a, t(&format!("pagesetup.area.{a}"))).clicked() {
                        f.area = (*a).into();
                    }
                }
            });
        ui.end_row();
        if f.area == "window" {
            ui.label(t("pagesetup.f.window"));
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut f.win_min_x).desired_width(64.0).hint_text(t("pagesetup.f.window.min-x")));
                ui.add(egui::TextEdit::singleline(&mut f.win_min_y).desired_width(64.0).hint_text(t("pagesetup.f.window.min-y")));
                ui.add(egui::TextEdit::singleline(&mut f.win_max_x).desired_width(64.0).hint_text(t("pagesetup.f.window.max-x")));
                ui.add(egui::TextEdit::singleline(&mut f.win_max_y).desired_width(64.0).hint_text(t("pagesetup.f.window.max-y")));
            });
            ui.end_row();
        }
        ui.label(t("pagesetup.f.scale"));
        let cur = if f.scale.trim().is_empty() {
            t("pagesetup.scale.fit")
        } else {
            let n = num_text_or(&f.scale, 0.0);
            scales.iter().find(|x| (x.n - n).abs() < 1e-9).map_or_else(|| format!("1:{}", js::num_to_string(n)), |x| x.label.clone())
        };
        egui::ComboBox::from_id_salt("ps_scale").width(240.0).selected_text(cur).show_ui(ui, |ui| {
            if ui.selectable_label(f.scale.trim().is_empty(), t("pagesetup.scale.fit")).clicked() {
                f.scale.clear();
            }
            for x in scales {
                if ui.selectable_label(num_text_or(&f.scale, 0.0) == x.n, &x.label).clicked() {
                    f.scale = js::num_to_string(x.n);
                }
            }
        });
        ui.end_row();
        ui.label(t("pagesetup.f.center"));
        ui.horizontal(|ui| {
            ui.checkbox(&mut f.center, "");
            ui.label(t("pagesetup.f.offset"));
            ui.add_enabled_ui(!f.center, |ui| {
                ui.add(egui::TextEdit::singleline(&mut f.ox).desired_width(60.0).hint_text("x"));
                ui.add(egui::TextEdit::singleline(&mut f.oy).desired_width(60.0).hint_text("y"));
            });
        });
        ui.end_row();
        ui.label(t("pagesetup.f.style"));
        let cur = if f.style.is_empty() { t("pagesetup.style.none") } else { f.style.clone() };
        egui::ComboBox::from_id_salt("ps_style").width(240.0).selected_text(cur).show_ui(ui, |ui| {
            if ui.selectable_label(f.style.is_empty(), t("pagesetup.style.none")).clicked() {
                f.style.clear();
            }
            for (n, builtin) in tables {
                let label = if *builtin { t(&format!("plotstyle.builtin.{n}")) } else { n.clone() };
                if ui.selectable_label(f.style.eq_ignore_ascii_case(n), label).clicked() {
                    f.style = n.clone();
                }
            }
        });
        ui.end_row();
        ui.label(t("pagesetup.f.pen"));
        egui::ComboBox::from_id_salt("ps_pen").width(240.0).selected_text(format!("{} mm", cc_cad::js::to_fixed(f.pen, 2))).show_ui(
            ui,
            |ui| {
                for w in pagesetup::PEN_LIST {
                    if ui.selectable_label(f.pen == w, format!("{} mm", cc_cad::js::to_fixed(w, 2))).clicked() {
                        f.pen = w;
                    }
                }
            },
        );
        ui.end_row();
    });
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.add(crate::shell::Btn::new(t("pagesetup.save"))).clicked() {
            cmds.push(("save".into(), String::new()));
        }
        if ui.add(crate::shell::Btn::new(t("pagesetup.cancel"))).clicked() {
            dlg.form = None;
        }
    });
}

/// `scaleLabel`: a setup's scale, or "fit".
fn scale_label_of(s: &PageSetup, scales: &[cc_io_cad::plot::ScaleDef]) -> String {
    match s.scale {
        None => t("pagesetup.scale.fit"),
        Some(n) => {
            scales.iter().find(|x| (x.n - n).abs() < 1e-6 * n).map_or_else(|| format!("1:{}", js::num_to_string(n)), |x| x.label.clone())
        }
    }
}

// -------------------------------------------------------------------------------------------------------------------
// The preview

/// Where a display list goes on a preview: `k` points per millimetre, `ox`/`oy` the paper's top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewFit {
    pub k: f64,
    pub ox: f64,
    pub oy: f64,
}

/// `updatePlot`'s fit: the list in the box with `pad` points round it, centred (`k` points a millimetre).
pub fn preview_fit(w: f64, h: f64, box_w: f64, box_h: f64, pad: f64) -> Option<PreviewFit> {
    if !(w > 0.0 && h > 0.0 && box_w > 0.0 && box_h > 0.0) {
        return None;
    }
    let k = ((box_w - 2.0 * pad) / w).min((box_h - 2.0 * pad) / h);
    if !k.is_finite() || k <= 0.0 {
        return None;
    }
    Some(PreviewFit { k, ox: (box_w - w * k) / 2.0, oy: (box_h - h * k) / 2.0 })
}

/// The preview's transform: the fit, and the box's top-left (screen points). The sheet's y is up, the screen's down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewMap {
    pub k: f64,
    pub left: f64,
    pub top: f64,
    pub w: f64,
    pub h: f64,
}
impl PreviewMap {
    /// A sheet point (mm, y up) on the screen.
    pub fn to_screen(&self, x: f64, y: f64) -> (f64, f64) {
        (self.left + x * self.k, self.top + (self.h - y) * self.k)
    }
    /// The sheet's rectangle on the screen: left, top, right, bottom.
    pub fn paper(&self) -> (f64, f64, f64, f64) {
        let (x0, y0) = self.to_screen(0.0, self.h);
        let (x1, y1) = self.to_screen(self.w, 0.0);
        (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1))
    }
}

/// `updatePlot`'s transform with the box's top-left: the fit plus the screen origin.
pub fn preview_map(w: f64, h: f64, left: f64, top: f64, box_w: f64, box_h: f64, pad: f64) -> Option<PreviewMap> {
    let f = preview_fit(w, h, box_w, box_h, pad)?;
    Some(PreviewMap { k: f.k, left: left + f.ox, top: top + f.oy, w, h })
}

fn hex(c: &str) -> Color32 {
    let h = c.trim_start_matches('#');
    let v = u32::from_str_radix(h.get(..6).unwrap_or("000000"), 16).unwrap_or(0);
    Color32::from_rgb(((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8)
}

fn with_alpha(c: Color32, a: f64) -> Color32 {
    let a = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// A ring of `x,y` pairs as a filled path (text masks and fills).
fn ring_path(pts: &[f64], fill: Color32) -> Option<egui::Shape> {
    if pts.len() < 6 {
        return None;
    }
    let points: Vec<egui::Pos2> = pts.as_chunks::<2>().0.iter().map(|[x, y]| egui::pos2(*x as f32, *y as f32)).collect();
    if points.len() < 3 {
        return None;
    }
    Some(egui::Shape::Path(egui::epaint::PathShape { points, closed: true, fill, stroke: egui::Stroke::NONE.into() }))
}

/// drawPreview on the egui painter: fills, masks, strokes (arcs as short pieces), points and text; text as its baseline.
fn preview(painter: &egui::Painter, rect: egui::Rect, list: &DisplayList, pen: f64) {
    /// geom.js `FONT_EM`: the em of a text height (`e.h` is the cap height).
    const FONT_EM: f64 = 1.0 / 0.718;
    /// geom.js `LINE_SPACING`: baseline to baseline of wrapped lines, × the text height.
    const LINE_SPACING: f64 = 5.0 / 3.0;
    let pad = 12.0;
    let Some(map) =
        preview_map(list.w, list.h, f64::from(rect.min.x), f64::from(rect.min.y), f64::from(rect.width()), f64::from(rect.height()), pad)
    else {
        return;
    };
    let k = map.k;
    let to = |x: f64, y: f64| {
        let (a, b) = map.to_screen(x, y);
        egui::pos2(a as f32, b as f32)
    };
    // the paper's shadow at 25 % (`rgba(0,0,0,.25)`), then the sheet
    let (x0, y0, x1, y1) = map.paper();
    let paper = egui::Rect::from_min_max(egui::pos2(x0 as f32, y0 as f32), egui::pos2(x1 as f32, y1 as f32));
    painter.rect_filled(paper.translate(egui::vec2(3.0, 3.0)), 0.0, Color32::from_black_alpha(64));
    painter.rect_filled(paper, 0.0, Color32::WHITE);
    let clip = painter.with_clip_rect(paper);
    for v in &list.views {
        let vp = match &v.clip {
            Some(c) => {
                let (mut a, mut b) = (egui::pos2(f32::MAX, f32::MAX), egui::pos2(f32::MIN, f32::MIN));
                for q in c {
                    let p = to(q.x, q.y);
                    a = a.min(p);
                    b = b.max(p);
                }
                clip.with_clip_rect(egui::Rect::from_min_max(a, b))
            }
            None => clip.clone(),
        };
        for f in &v.fills {
            let color = with_alpha(hex(&f.color), f.alpha);
            for l in &f.loops {
                let pts: Vec<egui::Pos2> = l.as_chunks::<2>().0.iter().map(|[x, y]| to(*x, *y)).collect();
                if pts.len() < 3 {
                    continue;
                }
                vp.add(egui::Shape::Path(egui::epaint::PathShape {
                    points: pts,
                    closed: true,
                    fill: color,
                    stroke: egui::Stroke::NONE.into(),
                }));
            }
        }
        for s in &v.strokes {
            let w = ((if s.lw >= 0.0 { s.lw.max(0.05) } else { pen }) * k).max(0.6) as f32;
            let st = egui::Stroke::new(w, with_alpha(hex(&s.color), s.alpha));
            for q in &s.prims {
                if q.is_l() {
                    vp.line_segment([to(q.x1, q.y1), to(q.x2, q.y2)], st);
                } else {
                    let (a0, a1) = if q.rev() { (q.a1, q.a0) } else { (q.a0, q.a1) };
                    let n = (((a1 - a0).abs() / 0.15).ceil() as usize).clamp(2, 256);
                    let pts: Vec<egui::Pos2> = (0..=n)
                        .map(|i| {
                            let a = a0 + (a1 - a0) * (i as f64) / (n as f64);
                            to(q.cx + q.r * a.cos(), q.cy + q.r * a.sin())
                        })
                        .collect();
                    vp.add(egui::Shape::line(pts, st));
                }
            }
        }
        for (c, x, y, _layer) in &v.points {
            vp.circle_filled(to(*x, *y), 1.0, hex(c));
        }
        // the text background masks sit over the lines and under the text (WL.8)
        for m in &v.masks {
            let pts: Vec<f64> = m.ring.as_chunks::<2>().0.iter().flat_map(|[x, y]| [to(*x, *y).x as f64, to(*x, *y).y as f64]).collect();
            if let Some(sh) = ring_path(&pts, hex(&m.color)) {
                vp.add(sh);
            }
        }
        for tx in &v.texts {
            if let cc_cad::Geo::Text(tt) = &tx.e.geo {
                let em = tt.h * FONT_EM * k;
                if em > 3.0 {
                    let (px, py) = map.to_screen(tt.x, tt.y);
                    let color = with_alpha(hex(&tx.color), tx.alpha);
                    let font = egui::FontId::proportional(em as f32);
                    let baseline = tt.h * (tt.ls.unwrap_or(1.0)) * LINE_SPACING * k;
                    for (i, line) in tt.s.lines().enumerate() {
                        if line.is_empty() {
                            continue;
                        }
                        let galley = vp.layout_no_wrap(line.to_string(), font.clone(), color);
                        let dx = match tt.ha.as_deref() {
                            Some("center") => -galley.size().x / 2.0,
                            Some("right") => -galley.size().x,
                            _ => 0.0,
                        };
                        let dy = match tt.va.as_deref() {
                            Some("top") => 0.0,
                            Some("middle") => -galley.size().y / 2.0,
                            _ => -galley.size().y,
                        };
                        let pos = egui::pos2(px as f32 + dx, (py + i as f64 * baseline) as f32 + dy);
                        vp.add(egui::epaint::TextShape {
                            pos,
                            galley,
                            underline: egui::Stroke::NONE,
                            fallback_color: color,
                            override_text_color: Some(color),
                            opacity_factor: 1.0,
                            angle: -(tt.rot.unwrap_or(0.0) as f32),
                        });
                    }
                }
            }
        }
    }
    painter.rect_stroke(paper, 0.0, egui::Stroke::new(1.0, Color32::from_gray(0x55)), egui::StrokeKind::Middle);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dialog's named-command params.
    fn named(n: &str) -> Params {
        Params { name: Some(n.into()), ..Default::default() }
    }

    fn ps_with_roll() -> PageSetups {
        pagesetup::clean_page_setups(Some(&json!({
            "setups": [
                { "name": "Plan", "paper": "iso-a3", "area": "extents", "scale": 2, "center": true, "style": "monochrome", "pen": 0.35 },
                { "name": "Roll", "paper": "cust:Roll", "w": 500, "h": 300, "orient": "portrait", "area": "window",
                  "window": { "minX": 0, "minY": 0, "maxX": 10, "maxY": 5 }, "center": false, "ox": 3, "oy": -2, "style": "colour" }
            ],
            "papers": [{ "name": "Roll", "w": 500, "h": 300, "margins": { "left": 10, "bottom": 20, "right": 30, "top": 40 } }],
            "model": "Plan"
        })))
    }

    #[test]
    fn the_dialog_defaults_are_the_references() {
        let d = PlotDlg::default();
        assert_eq!((d.area.as_str(), d.paper.as_str(), d.portrait), ("extents", "iso-a4", false));
        assert!(d.scale.is_none() && d.mono && d.center);
        assert_eq!((d.pen, d.dpi, d.style.as_str()), (0.25, 0, "monochrome"));
        assert!(d.setup.is_empty() && d.save_name.is_empty());
    }

    #[test]
    fn a_setup_writes_the_models_choices_and_a_sheets_table() {
        let ps = ps_with_roll();
        let mut d = PlotDlg::default();
        apply_setup(&mut d, pagesetup::find(&ps, "Plan").expect("Plan"), false, true);
        assert_eq!((d.paper.as_str(), d.portrait, d.scale), ("iso-a3", false, Some(2.0)));
        assert_eq!((d.center, d.ox, d.oy, d.pen), (true, 0.0, 0.0, 0.35));
        assert_eq!((d.style.as_str(), d.mono, d.setup.as_str()), ("monochrome", true, "Plan"));
        // a sheet keeps its own paper and takes only the table and the pen
        let mut d = PlotDlg { paper: "iso-a4".into(), ..PlotDlg::default() };
        apply_setup(&mut d, pagesetup::find(&ps, "Roll").expect("Roll"), true, true);
        assert_eq!((d.paper.as_str(), d.portrait), ("iso-a4", false));
        assert_eq!((d.style.as_str(), d.mono), ("colour", false));
        assert_eq!(d.setup, "Roll");
    }

    #[test]
    fn the_choices_become_a_cleaned_setup() {
        let ps = ps_with_roll();
        let mut d = PlotDlg {
            paper: "cust:Roll".into(),
            portrait: true,
            scale: Some(5.0),
            center: false,
            ox: 3.0,
            oy: -2.0,
            style: "Plot.ctb".into(),
            pen: 0.5,
            ..PlotDlg::default()
        };
        let s = dialog_setup(&d, "Mine", false, &ps).expect("a usable setup");
        assert_eq!((s.name.as_str(), s.paper.as_str(), s.w, s.h), ("Mine", "cust:Roll", 500.0, 300.0));
        assert_eq!((s.orient.as_str(), s.scale, s.center, s.ox, s.oy), ("portrait", Some(5.0), false, 3.0, -2.0));
        assert_eq!((s.style.as_str(), s.pen), ("Plot.ctb", 0.5));
        // a window with no rectangle, and a paper the drawing does not have, are refused
        d.area = "window".into();
        assert_eq!(dialog_setup(&d, "Mine", false, &ps).err(), Some("window"));
        d.area = "extents".into();
        d.paper = "cust:Nope".into();
        assert_eq!(dialog_setup(&d, "Mine", false, &ps).err(), Some("bad"));
    }

    #[test]
    fn the_forms_fields_are_checked_one_by_one() {
        let ps = ps_with_roll();
        let mut f = SetupForm::new(&ps, false, "monochrome");
        assert_eq!(f.name, "Setup", "the reference's new name");
        assert_eq!((f.paper.as_str(), f.orient.as_str(), f.area.as_str()), ("iso-a3", "landscape", "extents"));
        assert!(f.center && f.scale.is_empty() && f.pen == 0.25);
        // a second one is "Setup (2)"
        let one = form_setup(&f, &ps).expect("a setup");
        let mut p2 = ps.clone();
        p2.setups.push(one);
        assert_eq!(f_model_name(&p2), "Setup (2)");
        // the window needs four numbers with right > left and top > bottom
        f.area = "window".into();
        f.win_min_x = "0".into();
        f.win_max_x = "10".into();
        f.win_min_y = "0".into();
        f.win_max_y = "0".into();
        assert_eq!(form_setup(&f, &ps).err(), Some("window"));
        f.win_max_y = "5".into();
        let s = form_setup(&f, &ps).expect("a usable window");
        assert_eq!(s.area, "window");
        // a typed comma is a decimal point
        f.win_max_x = "10,5".into();
        assert_eq!(form_setup(&f, &ps).expect("a comma decimal").window.map(|w| w.max_x), Some(10.5));
        // a custom paper resolves its size; an unknown one is refused
        f.paper = "cust:Roll".into();
        assert_eq!(form_setup(&f, &ps).expect("the drawing's paper").w, 500.0);
        f.paper = "cust:Nope".into();
        assert_eq!(form_setup(&f, &ps).err(), Some("bad"));
    }

    fn f_model_name(ps: &PageSetups) -> String {
        free_name(ps, &t("pagesetup.new.name"))
    }

    #[test]
    fn the_papers_and_the_model_setup_row() {
        let ps = ps_with_roll();
        let defs = paper_defs(&ps);
        assert!(defs.iter().any(|(k, l)| k == "iso-a3" && l.contains("A3")));
        assert!(defs.iter().any(|(k, l)| k == "cust:Roll" && l.contains("500") && l.contains("300")));
        let letter = paper_size(&ps, "letter").expect("Letter");
        assert!((letter.0 - 279.4).abs() < 1e-9 && (letter.1 - 215.9).abs() < 1e-9, "{letter:?}");
        assert_eq!(paper_size(&ps, "cust:roll"), Some((500.0, 300.0)));
        assert_eq!(paper_size(&ps, "nope"), None);
        // a sheet offers every setup; the model leaves a setup whose area is "the sheet" out
        assert_eq!(setup_names(&ps, true), vec!["Plan".to_string(), "Roll".to_string()]);
        assert_eq!(setup_names(&ps, false), vec!["Plan".to_string(), "Roll".to_string()]);
        let mut with_layout = ps.clone();
        let mut only_sheet = ps.setups[0].clone();
        only_sheet.name = "Sheet only".into();
        only_sheet.area = "layout".into();
        with_layout.setups.push(only_sheet);
        assert_eq!(setup_names(&with_layout, false), vec!["Plan".to_string(), "Roll".to_string()]);
        assert_eq!(setup_names(&with_layout, true).len(), 3);
        // the dialog's paper object turns with the orientation and carries the margins
        let d = PlotDlg { paper: "cust:Roll".into(), portrait: true, ..PlotDlg::default() };
        let o = paper_options(&d, &ps).expect("the paper");
        assert_eq!((o.paper.w, o.paper.h), (300.0, 500.0));
        assert_eq!(o.margins.left, 20.0);
        assert_eq!(o.offset, None);
    }

    #[test]
    fn the_preview_fits_the_sheet_in_its_box() {
        let f = preview_fit(100.0, 50.0, 400.0, 400.0, 12.0).expect("a fit");
        assert!((f.k - 3.76).abs() < 1e-9, "the width limits it: {}", f.k);
        assert!((f.ox - 12.0).abs() < 1e-9, "the sheet is centred");
        assert_eq!(preview_fit(0.0, 50.0, 400.0, 400.0, 12.0), None);
        assert_eq!(preview_fit(100.0, 50.0, 10.0, 10.0, 12.0), None, "no room for the padding");
        // the sheet's y is up, the screen's down: (0,0) is the paper's bottom-left, (w,h) its top-right
        let m = preview_map(100.0, 50.0, 10.0, 20.0, 400.0, 400.0, 12.0).expect("a map");
        assert_eq!((m.left, m.top), (22.0, 126.0));
        assert_eq!(m.to_screen(100.0, 50.0), (398.0, 126.0));
        assert_eq!(m.to_screen(0.0, 0.0), (22.0, 314.0));
        assert_eq!(m.paper(), (22.0, 126.0, 398.0, 314.0));
        assert_eq!(preview_map(0.0, 50.0, 0.0, 0.0, 400.0, 400.0, 12.0), None);
    }

    #[test]
    fn plot_starts_from_the_current_page_setup() {
        cc_lang::with(cc_lang::Locale::En, || {
            let mut app = UiApp::default();
            app.run("file.new", &Params::default()).expect("a drawing");
            {
                let ed = app.editor.as_ref().expect("the editor");
                let mut doc = ed.eng.doc_mut();
                doc.change("test", |d| {
                    let mut patch = Map::new();
                    patch.insert("pageSetups".into(), pagesetup::to_value(&ps_with_roll()));
                    d.set_meta(&patch)
                })
                .expect("the setups");
            }
            app.run("plot.open", &Params::default()).expect("PLOT");
            // the model's current setup: its paper, its 1:2, its centre and offset; the pen stays what the dialog had
            assert_eq!(app.plot.setup, "Plan");
            assert_eq!((app.plot.paper.as_str(), app.plot.scale), ("iso-a3", Some(2.0)));
            assert!(app.plot.center);
            assert_eq!(app.plot.pen, 0.25, "the reference keeps the dialog's pen when it opens");
            // choosing the other setup puts its window and portrait paper in the dialog
            app.run("plot.setup.use", &named("Roll")).expect("the setup");
            assert_eq!((app.plot.paper.as_str(), app.plot.portrait), ("cust:Roll", true));
            assert_eq!(app.plot.win.map(|w| w.max_x), Some(10.0));
            assert_eq!((app.plot.center, app.plot.ox, app.plot.oy), (false, 3.0, -2.0));
        });
    }

    #[test]
    fn publishing_writes_one_page_per_sheet_with_its_own_paper() {
        use crate::Services;
        use std::sync::{Arc, Mutex};
        cc_lang::with(cc_lang::Locale::En, || {
            type Saved = Arc<Mutex<Vec<(String, Vec<u8>)>>>;
            let saved: Saved = Arc::new(Mutex::new(Vec::new()));
            let sink = Arc::clone(&saved);
            let services = Services {
                save: Some(Box::new(move |name, bytes| {
                    sink.lock().map_err(|e| e.to_string())?.push((name.to_string(), bytes));
                    Ok(Some(name.to_string()))
                })),
                ..Default::default()
            };
            let mut app = UiApp::new(services);
            app.run("file.new", &Params::default()).expect("a drawing");
            app.run("cmd.line", &named("LAYOUT")).expect("the first sheet");
            app.run("cmd.line", &named("LAYOUT")).expect("the second sheet");
            // each sheet its own paper (and the second portrait): the reference's PUBLISH writes each page to its size
            {
                let ed = app.editor.as_ref().expect("the editor");
                let mut doc = ed.eng.doc_mut();
                let mut list = doc.layouts.clone();
                for (i, (w, h)) in [(420.0, 297.0), (210.0, 297.0)].into_iter().enumerate() {
                    if let Some(l) = list.get_mut(i) {
                        l.paper.insert("unit".into(), json!("mm"));
                        l.paper.insert("w".into(), json!(w));
                        l.paper.insert("h".into(), json!(h));
                    }
                }
                doc.change("test", |d| d.set_layouts(list)).expect("the papers");
            }
            app.run("plot.publish", &Params::default()).expect("PUBLISH");
            let all = saved.lock().expect("the sink");
            let (name, bytes) = all.first().expect("one PDF");
            assert!(name.ends_with(".pdf"), "{name}");
            let text = String::from_utf8_lossy(bytes);
            let boxes: Vec<&str> = text.split("/MediaBox [0 0 ").skip(1).map(|s| s.split(']').next().unwrap_or("")).collect();
            assert_eq!(boxes.len(), 2, "one page per sheet");
            let size = |s: &str| {
                let mut it = s.split_whitespace();
                (it.next().unwrap_or("0").parse::<f64>().unwrap_or(0.0), it.next().unwrap_or("0").parse::<f64>().unwrap_or(0.0))
            };
            let a = size(boxes[0]);
            let b = size(boxes[1]);
            assert!((a.0 - 420.0 * 72.0 / 25.4).abs() < 0.5 && (a.1 - 297.0 * 72.0 / 25.4).abs() < 0.5, "{a:?}");
            assert!((b.0 - 210.0 * 72.0 / 25.4).abs() < 0.5 && (b.1 - 297.0 * 72.0 / 25.4).abs() < 0.5, "{b:?}");
            // a bookmark for each sheet
            assert!(text.contains("(Layout1)") && text.contains("(Layout2)"), "the bookmarks");
            assert!(text.contains("/Count 2"), "two bookmarks");
            assert!(app.plot.status.contains('2'), "the status counts both sheets: {}", app.plot.status);
        });
    }

    #[test]
    fn the_setup_commands_are_one_undo_step_each() {
        cc_lang::with(cc_lang::Locale::En, || {
            let mut app = UiApp::default();
            app.run("file.new", &Params::default()).expect("a drawing");
            app.plot.paper = "iso-a3".into();
            app.plot.style = "monochrome".into();
            app.run("plot.setup.save", &named("Plan")).expect("a setup");
            let (names, model) = {
                let ed = app.editor.as_ref().expect("the editor");
                let doc = ed.eng.doc();
                let ps = page_setups(&doc);
                (ps.setups.iter().map(|s| s.name.clone()).collect::<Vec<_>>(), ps.model.clone())
            };
            assert_eq!(names, vec!["Plan".to_string()]);
            assert_eq!(model, "Plan", "Save as makes it current");
            // a second save keeps both; use makes the first current again
            app.plot.paper = "iso-a4".into();
            app.run("plot.setup.save", &named("Small")).expect("the second");
            app.run("plot.setup.use", &named("Plan")).expect("make current");
            assert_eq!(app.plot.paper, "iso-a3");
            let (model, paper) = {
                let ed = app.editor.as_ref().expect("the editor");
                let doc = ed.eng.doc();
                let ps = page_setups(&doc);
                (ps.model.clone(), ps.setups.iter().find(|s| s.name == "Plan").map(|s| s.paper.clone()))
            };
            assert_eq!(model, "Plan");
            assert_eq!(paper.as_deref(), Some("iso-a3"));
            // update keeps the choices in the current one
            app.plot.paper = "iso-a4".into();
            app.run("plot.setup.update", &Params::default()).expect("update");
            let paper = {
                let ed = app.editor.as_ref().expect("the editor");
                page_setups(&ed.eng.doc()).setups.iter().find(|s| s.name == "Plan").map(|s| s.paper.clone())
            };
            assert_eq!(paper.as_deref(), Some("iso-a4"));
            // one undo takes the update back, not the whole list
            app.run("edit.undo", &Params::default()).expect("undo");
            let papers: Vec<String> = {
                let ed = app.editor.as_ref().expect("the editor");
                page_setups(&ed.eng.doc()).setups.iter().map(|s| s.paper.clone()).collect()
            };
            assert_eq!(papers, vec!["iso-a3".to_string(), "iso-a4".to_string()]);
        });
    }

    #[test]
    fn the_manager_makes_renames_and_deletes() {
        cc_lang::with(cc_lang::Locale::En, || {
            let mut app = UiApp::default();
            app.run("file.new", &Params::default()).expect("a drawing");
            app.run("plot.ps.new", &Params::default()).expect("a form");
            assert!(app.psdlg.form.is_some());
            app.run("plot.ps.save", &Params::default()).expect("the save");
            assert_eq!(app.psdlg.sel, "Setup");
            // rename keeps the place and the sheet map's value
            app.psdlg.sel = "Setup".into();
            app.run("plot.ps.rename", &named("Mine")).expect("the rename");
            assert_eq!(app.psdlg.sel, "Mine");
            // set current, then delete
            app.run("plot.ps.current", &Params::default()).expect("current");
            let model = {
                let ed = app.editor.as_ref().expect("the editor");
                page_setups(&ed.eng.doc()).model.clone()
            };
            assert_eq!(model, "Mine");
            app.run("plot.ps.delete", &Params::default()).expect("delete");
            let empty = {
                let ed = app.editor.as_ref().expect("the editor");
                page_setups(&ed.eng.doc()).setups.is_empty()
            };
            assert!(empty);
        });
    }

    #[test]
    fn a_custom_paper_is_added_and_a_used_one_is_kept() {
        cc_lang::with(cc_lang::Locale::En, || {
            let mut app = UiApp::default();
            app.run("file.new", &Params::default()).expect("a drawing");
            app.psdlg.paper_name = "Roll".into();
            app.psdlg.paper_w = "500".into();
            app.psdlg.paper_h = "300".into();
            app.psdlg.paper_m = ["10".into(), "20".into(), "30".into(), "40".into()];
            app.run("plot.ps.paper.add", &Params::default()).expect("the paper");
            let roll = {
                let ed = app.editor.as_ref().expect("the editor");
                page_setups(&ed.eng.doc()).papers.first().cloned()
            };
            let roll = roll.expect("the paper");
            assert_eq!((roll.name.as_str(), roll.w, roll.h), ("Roll", 500.0, 300.0));
            // a setup that uses it keeps it from being removed
            app.plot.paper = "cust:Roll".into();
            app.run("plot.setup.save", &named("On roll")).expect("the setup");
            app.run("plot.ps.paper.remove", &named("Roll")).expect("refused");
            let still = {
                let ed = app.editor.as_ref().expect("the editor");
                page_setups(&ed.eng.doc()).papers.len()
            };
            assert_eq!(still, 1);
            assert_eq!(app.psdlg.note, tv("pagesetup.paper.used", &[("name", "Roll".into())]));
        });
    }

    #[test]
    fn a_setup_paper_without_a_key_keeps_its_own_size() {
        let ps = pagesetup::clean_page_setups(Some(&json!({
            "setups": [{ "name": "Odd", "paper": "", "w": 100, "h": 200, "orient": "landscape" }]
        })));
        let mut d = PlotDlg::default();
        apply_setup(&mut d, pagesetup::find(&ps, "Odd").expect("Odd"), false, false);
        assert!(d.paper.is_empty());
        assert_eq!(d.paper_mm, Some((200.0, 100.0)), "the record keeps the long side first");
        let o = paper_options(&d, &ps).expect("its paper");
        assert_eq!((o.paper.w, o.paper.h), (200.0, 100.0), "landscape puts the long side first");
        // and it survives the trip back into a setup
        let s = dialog_setup(&d, "Odd", false, &ps).expect("the setup");
        assert_eq!((s.paper.as_str(), s.w, s.h), ("", 200.0, 100.0));
    }

    #[test]
    fn the_style_command_is_one_undo_step_and_the_dialog_follows_it() {
        cc_lang::with(cc_lang::Locale::En, || {
            let mut app = UiApp::default();
            app.run("file.new", &Params::default()).expect("a drawing");
            app.run("plot.set", &named("style=colour")).expect("the table");
            assert_eq!(app.plot.style, "colour");
            assert!(!app.plot.mono, "the colour table plots in colour");
            let assigned = {
                let ed = app.editor.as_ref().expect("the editor");
                plotstyle::style_name_for(&plot_styles(&ed.eng.doc()), None)
            };
            assert_eq!(assigned, "colour", "the model's table is in the drawing");
            app.run("edit.undo", &Params::default()).expect("undo");
            let back = {
                let ed = app.editor.as_ref().expect("the editor");
                plotstyle::style_name_for(&plot_styles(&ed.eng.doc()), None)
            };
            assert!(back.is_empty(), "one undo takes the assignment back: {back}");
            assert!(app.run("plot.set", &named("style=No such table")).is_err());
        });
    }

    #[test]
    fn manage_opens_the_manager_and_closing_it_opens_the_plot_again() {
        cc_lang::with(cc_lang::Locale::En, || {
            let mut app = UiApp::default();
            app.run("file.new", &Params::default()).expect("a drawing");
            app.run("plot.open", &Params::default()).expect("PLOT");
            app.run("plot.setup.open", &Params::default()).expect("Manage…");
            assert!(!app.plot.open && app.psdlg.open && app.psdlg.from_plot);
            app.run("plot.setup.close", &Params::default()).expect("Close");
            assert!(app.plot.open && !app.psdlg.open);
        });
    }
}
