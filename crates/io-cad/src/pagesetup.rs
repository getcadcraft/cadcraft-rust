//! `pagesetup.js` — named page setups (CadCraft 0.12.1, ORS3.1), the record and what reads one out of a drawing file.
//!
//! A page setup is a named set of plot choices kept with the drawing: paper, orientation, what to plot, scale, offset,
//! plot style table and pen. The drawing keeps the list in `doc.meta.pageSetups` and the sheet (or the model) that uses
//! one is named in [`PageSetups::layouts`] (the model's is `model`). `PAGESETUP` makes, changes, deletes, copies and
//! sets them; the dialog is the window's.
//!
//! ```text
//! setup = { name, paper: key | '', w, h (mm, the paper's long side first), orient: 'landscape' | 'portrait',
//!           area: 'layout' | 'extents' | 'display' | 'window', window?: {minX,minY,maxX,maxY},
//!           scale: null (fit) | n (1:n in model units), center: bool, ox, oy (mm, the offset when not centred),
//!           style: plot style table name ('' = none chosen), pen: mm, fromFile?: true }
//! paper definition (a person's own, with margins, mm) = { name, w, h, margins: {left,bottom,right,top} }  key 'cust:<name>'
//! ```
//!
//! Everything here is the reference's rules, pinned by running `app/pagesetup.js` under node: a name is up to 64
//! characters and no control or `<>:"/\|?*` character; a custom paper is 10–20 000 mm a side and its margins are
//! below half the short side; a setup whose paper key is unknown is refused (it needs its own `w`/`h`); `w`/`h` are
//! stored long side first whatever the orientation; a window with no area, and `window` with an empty rectangle,
//! fall back to `extents`; a scale of 0 or 10⁹ and more is "fit"; a pen outside 0.01–5 mm is 0.25. At most 200 setups
//! and 100 papers, and names are compared without case (a second one of a name is dropped).

use std::collections::BTreeMap;

use cc_cad::js;
use serde_json::{Map, Value, json};

use crate::plot::paper_by_key;

/// Setups a drawing keeps (0.12.1 `MAX_SETUPS`).
pub const MAX_SETUPS: usize = 200;
/// Papers a drawing keeps (0.12.1 `MAX_PAPERS`).
pub const MAX_PAPERS: usize = 100;
/// What a setup can plot (0.12.1 `AREAS`).
pub const AREAS: [&str; 4] = ["layout", "extents", "display", "window"];
/// The pen widths the dialog offers, mm (0.12.1 `PEN_LIST`, plot.js `PEN_WIDTHS`).
pub const PEN_LIST: [f64; 6] = [0.13, 0.18, 0.25, 0.35, 0.5, 0.7];
/// mm round a model plot (0.12.1 `DEFAULT_MARGIN`, plot.js `MARGIN`).
pub const DEFAULT_MARGIN: f64 = 5.0;

/// A paper's margins, mm.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Margins {
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
    pub top: f64,
}

/// A model window a setup plots (`area: 'window'`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// One named page setup.
#[derive(Clone, Debug, PartialEq)]
pub struct PageSetup {
    pub name: String,
    /// a standard paper's key (`iso-a4`…), or `cust:<name>`, or `''` for a size of its own
    pub paper: String,
    /// mm, the paper's long side first (the reference's order, whatever the orientation)
    pub w: f64,
    pub h: f64,
    /// `"landscape"` | `"portrait"`
    pub orient: String,
    /// one of [`AREAS`]
    pub area: String,
    pub window: Option<Window>,
    /// null = fit
    pub scale: Option<f64>,
    pub center: bool,
    pub ox: f64,
    pub oy: f64,
    /// plot style table name; `''` = none chosen
    pub style: String,
    pub pen: f64,
    /// a setup read out of another program's plot settings
    pub from_file: bool,
}

/// A person's own paper size, with margins (mm).
#[derive(Clone, Debug, PartialEq)]
pub struct CustomPaper {
    pub name: String,
    pub w: f64,
    pub h: f64,
    pub margins: Margins,
}

/// The drawing's page setups: the named list, its own papers, the model's setup and each sheet's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageSetups {
    pub setups: Vec<PageSetup>,
    pub papers: Vec<CustomPaper>,
    /// the model's setup ('' = none current)
    pub model: String,
    /// sheet name → setup name (the reference keeps this on each layout; here it rides the record so it is saved in
    /// the drawing's own block, see `layerstates_file::META_BLOCKS`)
    pub layouts: BTreeMap<String, String>,
}

impl PageSetups {
    pub fn is_empty(&self) -> bool {
        self.setups.is_empty() && self.papers.is_empty()
    }
}

/// Does the record hold nothing to save? (`isEmptyPs`)
pub fn is_empty(ps: &PageSetups) -> bool {
    ps.is_empty()
}

/// The paper a setup plots on, orientated as the setup says: mm, with margins (`paperFor`).
#[derive(Clone, Debug, PartialEq)]
pub struct SheetPaper {
    pub key: String,
    pub unit: String,
    pub w: f64,
    pub h: f64,
    pub x0: f64,
    pub y0: f64,
    pub margins: Margins,
}

/// What plot.js's `modelSheet` takes for a setup apart from the area (`sheetOptions`): paper, 1:n (None = fit),
/// margins and the offset from the sheet's centre when the plot is not centred.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetOptions {
    pub paper: SheetPaper,
    pub n: Option<f64>,
    pub margins: Margins,
    pub offset: Option<(f64, f64)>,
}

// -------------------------------------------------------------------------------------------------------------------
// Numbers, names

/// `Number(v)` for the fields a setup has: a finite number, or a string that reads as one (JSON has no other kind
/// that means a number; an array or an object is not one).
pub fn num_of(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
        Value::String(s) => {
            let x = js::str_to_number(s);
            x.is_finite().then_some(x)
        }
        _ => None,
    }
}

fn r3(v: f64) -> f64 {
    if v.is_finite() { js::round(v * 1000.0) / 1000.0 } else { v }
}

/// `/^[^\u0000-\u001f<>:"/\\|?*]{1,64}$/`: a setup or paper name a file path and a dialog can both take.
pub fn name_ok(name: &str) -> bool {
    let n = name.chars().count();
    (1..=64).contains(&n) && !name.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => js::to_js_string(other),
    }
}

// -------------------------------------------------------------------------------------------------------------------
// Cleaning (a file's or a drawing's values are untrusted)

/// `cleanPaper(d)`: a custom paper size, or None.
pub fn clean_paper(d: Option<&Value>) -> Option<CustomPaper> {
    let d = d?.as_object()?;
    let name = text_of(d.get("name")).trim().to_string();
    let w = num_of(d.get("w")).unwrap_or(f64::NAN);
    let h = num_of(d.get("h")).unwrap_or(f64::NAN);
    if !name_ok(&name) || !(10.0..=20_000.0).contains(&w) || !(10.0..=20_000.0).contains(&h) {
        return None;
    }
    let empty = Map::new();
    let m = d.get("margins").and_then(Value::as_object).unwrap_or(&empty);
    let mg = |k: &str| -> f64 {
        let v = num_of(m.get(k)).unwrap_or(0.0);
        if v >= 0.0 && v < js::min(w, h) / 2.0 { r3(v) } else { 0.0 }
    };
    Some(CustomPaper {
        name,
        w: r3(js::max(w, h)),
        h: r3(js::min(w, h)),
        margins: Margins { left: mg("left"), bottom: mg("bottom"), right: mg("right"), top: mg("top") },
    })
}

/// `cleanSetup(o)`: one setup, or None when a name or a paper size is unusable.
pub fn clean_setup(o: Option<&Value>) -> Option<PageSetup> {
    let o = o?.as_object()?;
    let name = text_of(o.get("name")).trim().to_string();
    if !name_ok(&name) {
        return None;
    }
    let w = num_of(o.get("w")).unwrap_or(f64::NAN);
    let h = num_of(o.get("h")).unwrap_or(f64::NAN);
    let raw_key = text_of(o.get("paper"));
    // a key another program wrote as a file name is matched without its extension (plotstyle.js `bare`)
    let key = if paper_by_key(&raw_key).is_some() || raw_key.starts_with("cust:") {
        raw_key.clone()
    } else {
        let b = bare_style(&raw_key);
        if paper_by_key(&b).is_some() { b } else { String::new() }
    };
    let std = paper_by_key(&key);
    let (ww, hh) = match std {
        Some(p) => {
            let k = if p.unit == "in" { 25.4 } else { 1.0 };
            (p.w * k, p.h * k)
        }
        None => (w, h),
    };
    if !(10.0..=20_000.0).contains(&ww) || !(10.0..=20_000.0).contains(&hh) {
        return None;
    }
    let area = text_of(o.get("area"));
    let area = if AREAS.contains(&area.as_str()) { area } else { "extents".into() };
    let win = o.get("window").and_then(Value::as_object).and_then(|w| {
        let g = |k: &str| num_of(w.get(k));
        let (min_x, min_y, max_x, max_y) = (g("minX")?, g("minY")?, g("maxX")?, g("maxY")?);
        (max_x > min_x && max_y > min_y).then_some(Window { min_x, min_y, max_x, max_y })
    });
    let scale = num_of(o.get("scale")).filter(|s| *s > 0.0 && *s < 1e9);
    let style = text_of(o.get("style"));
    let style = if name_ok(style.trim()) { style.trim().to_string() } else { String::new() };
    let pen = num_of(o.get("pen")).filter(|p| *p >= 0.01 && *p <= 5.0).map_or(0.25, r3);
    Some(PageSetup {
        name,
        paper: key,
        w: r3(js::max(ww, hh)),
        h: r3(js::min(ww, hh)),
        orient: if text_of(o.get("orient")) == "portrait" { "portrait".into() } else { "landscape".into() },
        area: if area == "window" && win.is_none() { "extents".into() } else { area },
        window: win,
        scale,
        center: o.get("center") != Some(&Value::Bool(false)),
        ox: r3(num_of(o.get("ox")).unwrap_or(0.0)),
        oy: r3(num_of(o.get("oy")).unwrap_or(0.0)),
        style,
        pen,
        from_file: o.get("fromFile").is_some_and(|v| js::truthy(Some(v))),
    })
}

/// `cleanPageSetups(obj)`: a drawing's or a file's list, capped and checked; never fails.
pub fn clean_page_setups(obj: Option<&Value>) -> PageSetups {
    let mut out = PageSetups::default();
    let Some(o) = obj.and_then(Value::as_object) else { return out };
    for p in o.get("papers").and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().take(MAX_PAPERS) {
        if let Some(c) = clean_paper(Some(p))
            && !out.papers.iter().any(|x| x.name.eq_ignore_ascii_case(&c.name))
        {
            out.papers.push(c);
        }
    }
    for s in o.get("setups").and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().take(MAX_SETUPS) {
        if let Some(c) = clean_setup(Some(s))
            && !out.setups.iter().any(|x| x.name.eq_ignore_ascii_case(&c.name))
        {
            out.setups.push(c);
        }
    }
    let m = text_of(o.get("model")).trim().to_string();
    out.model = if out.setups.iter().any(|s| s.name == m) { m } else { String::new() };
    if let Some(l) = o.get("layouts").and_then(Value::as_object) {
        for (k, v) in l.iter().take(1000) {
            let v = text_of(Some(v)).trim().to_string();
            if k.chars().count() <= 255 && out.setups.iter().any(|s| s.name == v) {
                out.layouts.insert(k.clone(), v);
            }
        }
    }
    out
}

/// The record as the drawing's meta holds it (`toValue`; `layouts` is where the reference keeps each sheet's setup).
pub fn to_value(ps: &PageSetups) -> Value {
    let mut o = Map::new();
    o.insert("setups".into(), Value::Array(ps.setups.iter().map(setup_value).collect()));
    o.insert("papers".into(), Value::Array(ps.papers.iter().map(paper_value).collect()));
    o.insert("model".into(), json!(ps.model));
    if !ps.layouts.is_empty() {
        let mut l = Map::new();
        for (k, v) in &ps.layouts {
            l.insert(k.clone(), json!(v));
        }
        o.insert("layouts".into(), Value::Object(l));
    }
    Value::Object(o)
}

fn setup_value(s: &PageSetup) -> Value {
    let mut o = Map::new();
    o.insert("name".into(), json!(s.name));
    o.insert("paper".into(), json!(s.paper));
    o.insert("w".into(), json!(s.w));
    o.insert("h".into(), json!(s.h));
    o.insert("orient".into(), json!(s.orient));
    o.insert("area".into(), json!(s.area));
    if let Some(w) = s.window {
        o.insert("window".into(), json!({ "minX": w.min_x, "minY": w.min_y, "maxX": w.max_x, "maxY": w.max_y }));
    }
    o.insert(
        "scale".into(),
        match s.scale {
            Some(n) => json!(n),
            None => Value::Null,
        },
    );
    o.insert("center".into(), json!(s.center));
    o.insert("ox".into(), json!(s.ox));
    o.insert("oy".into(), json!(s.oy));
    o.insert("style".into(), json!(s.style));
    o.insert("pen".into(), json!(s.pen));
    if s.from_file {
        o.insert("fromFile".into(), json!(true));
    }
    Value::Object(o)
}

fn paper_value(p: &CustomPaper) -> Value {
    json!({
        "name": p.name,
        "w": p.w,
        "h": p.h,
        "margins": { "left": p.margins.left, "bottom": p.margins.bottom, "right": p.margins.right, "top": p.margins.top },
    })
}

// -------------------------------------------------------------------------------------------------------------------
// The list

/// The setups, in the drawing's order.
pub fn list(ps: &PageSetups) -> &[PageSetup] {
    &ps.setups
}

/// A setup by name (trimmed, without case), or None.
pub fn find<'a>(ps: &'a PageSetups, name: &str) -> Option<&'a PageSetup> {
    let n = name.trim();
    if n.is_empty() {
        return None;
    }
    ps.setups.iter().find(|s| s.name.eq_ignore_ascii_case(n))
}

/// A new list with `setup` added, or in place of `replace` (a rename keeps its place).
pub fn upsert(ps: &PageSetups, setup: &Value, replace: Option<&str>) -> Result<PageSetups, &'static str> {
    let Some(c) = clean_setup(Some(setup)) else { return Err("bad") };
    let mut out = ps.clone();
    let at = replace.and_then(|r| out.setups.iter().position(|s| s.name.eq_ignore_ascii_case(r.trim())));
    let clash = out.setups.iter().enumerate().any(|(i, s)| Some(i) != at && s.name.eq_ignore_ascii_case(&c.name));
    if clash {
        return Err("taken");
    }
    match at {
        Some(i) => {
            if let Some(slot) = out.setups.get_mut(i) {
                *slot = c.clone();
            }
        }
        None => {
            if out.setups.len() >= MAX_SETUPS {
                return Err("many");
            }
            out.setups.push(c.clone());
        }
    }
    if let Some(r) = replace {
        let old = r.trim();
        if out.model.eq_ignore_ascii_case(old) {
            out.model = c.name.clone();
        }
        // a rename keeps the sheet map pointing at the setup's new name too (the reference remaps each sheet's
        // `layout.pageSetup` when the manager saves under another name)
        for v in out.layouts.values_mut() {
            if v.eq_ignore_ascii_case(old) {
                *v = c.name.clone();
            }
        }
    }
    Ok(out)
}

/// A new list without the setup named `name` (a sheet or the model that used it loses it).
pub fn remove(ps: &PageSetups, name: &str) -> PageSetups {
    let n = name.trim();
    let mut out = ps.clone();
    out.setups.retain(|s| !s.name.eq_ignore_ascii_case(n));
    if out.model.eq_ignore_ascii_case(n) {
        out.model.clear();
    }
    out.layouts.retain(|_, v| !v.eq_ignore_ascii_case(n));
    out
}

/// Setups (and their own papers) of another drawing added here; a name already here gets " (2)".
pub fn copy_from(ps: &PageSetups, other: &PageSetups, names: Option<&[String]>) -> (PageSetups, Vec<String>) {
    let mut out = ps.clone();
    let mut added = Vec::new();
    let want = names.map(|n| n.iter().map(|s| s.trim().to_lowercase()).collect::<Vec<_>>());
    for s in &other.setups {
        if let Some(w) = &want
            && !w.iter().any(|n| *n == s.name.to_lowercase())
        {
            continue;
        }
        let mut name = s.name.clone();
        let mut k = 2usize;
        while find(&out, &name).is_some() {
            let base = s.name.chars().take(58).collect::<String>();
            name = format!("{base} ({k})");
            k = k.saturating_add(1);
        }
        if let Some(rest) = s.paper.strip_prefix("cust:")
            && let Some(pd) = other.papers.iter().find(|p| p.name.eq_ignore_ascii_case(rest))
            && !out.papers.iter().any(|p| p.name.eq_ignore_ascii_case(&pd.name))
        {
            out.papers.push(pd.clone());
        }
        let mut v = setup_value(s);
        if let Some(o) = v.as_object_mut() {
            o.insert("name".into(), json!(name));
        }
        if let Ok(next) = upsert(&out, &v, None) {
            out = next;
            added.push(name);
        }
    }
    (out, added)
}

/// A new paper size on the list; a name already there (a standard paper's or one of the drawing's) is refused.
pub fn add_paper(ps: &PageSetups, def: &Value) -> Result<PageSetups, &'static str> {
    let Some(c) = clean_paper(Some(def)) else { return Err("bad") };
    let mut out = ps.clone();
    let names_a_standard = crate::plot::PAPERS.iter().any(|p| p.label.to_lowercase() == c.name.to_lowercase());
    if names_a_standard || out.papers.iter().any(|p| p.name.eq_ignore_ascii_case(&c.name)) {
        return Err("taken");
    }
    if out.papers.len() >= MAX_PAPERS {
        return Err("many");
    }
    out.papers.push(c);
    Ok(out)
}

/// A new list without the paper named `name`.
pub fn remove_paper(ps: &PageSetups, name: &str) -> PageSetups {
    let mut out = ps.clone();
    out.papers.retain(|p| !p.name.eq_ignore_ascii_case(name.trim()));
    out
}

// -------------------------------------------------------------------------------------------------------------------
// Papers

/// The paper a setup plots on (`paperFor`): the standard or the drawing's own, orientation applied. A portrait setup
/// turns the paper a quarter, and its margins turn with it (left ← bottom, …).
pub fn paper_for(ps: &PageSetups, setup: &PageSetup) -> SheetPaper {
    let def = if setup.paper.is_empty() {
        None
    } else if let Some(p) = paper_by_key(&setup.paper) {
        let k = if p.unit == "in" { 25.4 } else { 1.0 };
        Some((p.w * k, p.h * k, Margins { left: DEFAULT_MARGIN, bottom: DEFAULT_MARGIN, right: DEFAULT_MARGIN, top: DEFAULT_MARGIN }))
    } else {
        setup
            .paper
            .strip_prefix("cust:")
            .and_then(|n| ps.papers.iter().find(|p| p.name.eq_ignore_ascii_case(n)))
            .map(|p| (p.w, p.h, p.margins))
    };
    let (a, b, mg) = match def {
        Some((w, h, m)) => (w, h, m),
        None => (setup.w, setup.h, Margins { left: DEFAULT_MARGIN, bottom: DEFAULT_MARGIN, right: DEFAULT_MARGIN, top: DEFAULT_MARGIN }),
    };
    let (long, short) = (js::max(a, b), js::min(a, b));
    let land = setup.orient != "portrait";
    // turned a quarter: the margins turn with the paper
    let m = if land { mg } else { Margins { left: mg.bottom, bottom: mg.right, right: mg.top, top: mg.left } };
    SheetPaper {
        key: setup.paper.clone(),
        unit: "mm".into(),
        w: if land { long } else { short },
        h: if land { short } else { long },
        x0: 0.0,
        y0: 0.0,
        margins: m,
    }
}

/// What `model_sheet` takes for a setup apart from the area (`sheetOptions`).
pub fn sheet_options(ps: &PageSetups, setup: &PageSetup) -> SheetOptions {
    let paper = paper_for(ps, setup);
    SheetOptions { n: setup.scale, margins: paper.margins, offset: if setup.center { None } else { Some((setup.ox, setup.oy)) }, paper }
}

// -------------------------------------------------------------------------------------------------------------------
// Which setup is current where

/// The setup the model (`layout` None) or a sheet plots with ('' = none).
pub fn current_name(ps: &PageSetups, layout: Option<&str>) -> String {
    match layout {
        Some(l) => ps.layouts.get(l).cloned().unwrap_or_default(),
        None => ps.model.clone(),
    }
}

/// The current setup the model (None) or a sheet plots with.
pub fn current<'a>(ps: &'a PageSetups, layout: Option<&str>) -> Option<&'a PageSetup> {
    let n = current_name(ps, layout);
    find(ps, &n)
}

/// Make `name` ('' = none) the current setup of the model or of a sheet; an unknown name changes nothing.
pub fn assign(ps: &PageSetups, layout: Option<&str>, name: &str) -> Option<PageSetups> {
    let n = name.trim();
    let mut out = ps.clone();
    if !n.is_empty() {
        let s = find(ps, n)?;
        match layout {
            Some(l) => {
                out.layouts.insert(l.to_string(), s.name.clone());
            }
            None => out.model = s.name.clone(),
        }
    } else {
        match layout {
            Some(l) => {
                out.layouts.remove(l);
            }
            None => out.model.clear(),
        }
    }
    Some(out)
}

/// A sheet name a setup is assigned to, dropped when the sheet is gone (the reference drops `layout.pageSetup`).
pub fn keep_layouts(ps: &PageSetups, sheets: &[String]) -> PageSetups {
    let mut out = ps.clone();
    out.layouts.retain(|k, _| sheets.iter().any(|s| s == k));
    out
}

/// `bare(name)`: a table name another program wrote as a file name, without its `.ctb` / `.stb`.
pub fn bare_style(name: &str) -> String {
    let n = name.trim();
    let lower = n.to_lowercase();
    if lower.ends_with(".ctb") || lower.ends_with(".stb") {
        n.get(..n.len().saturating_sub(4)).unwrap_or("").trim().to_string()
    } else {
        n.to_string()
    }
}
