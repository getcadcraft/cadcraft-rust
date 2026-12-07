//! `plotstyle.js` + `stb.js` + `ctb.js` — plot style tables (CadCraft 0.6 DC.14, 0.12.1 ORS3.2): what an object of
//! each colour prints as (a CTB, `.ctb`), or a named list of styles a layer or an object plots with (an STB, `.stb`).
//!
//! ```text
//! table = { name, description, pens: { [aci 1–255]: pen } }             a colour table (only pens differing from default)
//! table = { name, named: true, description, styles: [{ name, description, ...pen }] }   a named table
//! pen   = { color: null | '#rrggbb' (null = the object's own), gray: bool, screen: 0–100 (ink intensity),
//!           lw: null | mm (null = the object's own), lt: null | a linetype name, cap/join: null | 'butt' | …,
//!           fill: null | one of FILLS }
//! table also: lwList?: [mm…] (a printed lineweight goes to the nearest), ltScale?: number (non-ISO dashes)
//! ```
//!
//! Built-in tables (never stored, names reserved): `colour` (as drawn), `monochrome` (every colour black), `grayscale`
//! (every colour as its gray). The drawing keeps its own tables and which one the model plots with in
//! `meta.plotStyles = { tables, model, layouts }`. A name a file gives with `.ctb` is matched without it; a table the
//! drawing does not have plots as drawn, and an unknown *named style* prints with the table's first style (Normal).
//!
//! FILES. `.ctb` / `.stb` are read as the reference reads them: a short text header, then a zlib-compressed `key=value`
//! / `name { … }` body with an `aci_table` (colour) or a `plot_style` block (named). The writer was not ported (a plot
//! style table is not written back yet); the reader is `ctb.js` / `stb.js` field for field, including their guesses
//! (`notes`: the colour comes from `0x??RRGGBB`, lineweight 0 is the object's own, a gray pen is written as its gray).

use std::collections::BTreeMap;

use cc_cad::color::{aci_hex, nearest_aci};
use cc_cad::js;
use serde_json::{Map, Value, json};

use crate::pagesetup::{bare_style, name_ok};

/// The built-in tables (0.12.1 `BUILTIN`).
pub const BUILTIN: [&str; 3] = ["colour", "monochrome", "grayscale"];
/// The lineweights a pen can set, mm (0.12.1 `LINEWEIGHTS`).
pub const LINEWEIGHTS: [f64; 24] =
    [0.0, 0.05, 0.09, 0.13, 0.15, 0.18, 0.2, 0.25, 0.3, 0.35, 0.4, 0.5, 0.53, 0.6, 0.7, 0.8, 0.9, 1.0, 1.06, 1.2, 1.4, 1.58, 2.0, 2.11];
/// Lineweights a table's own list keeps (0.12.1 `MAX_LW_LIST`).
pub const MAX_LW_LIST: usize = 40;
/// Tables a drawing keeps (0.12.1 `MAX_TABLES`).
pub const MAX_TABLES: usize = 50;
/// Named styles a named table keeps (`stb.js` `MAX_STYLES`).
pub const MAX_STYLES: usize = 255;
/// Line end styles (plotstyle.js `CAPS`).
pub const CAPS: [&str; 3] = ["butt", "square", "round"];
/// Line join styles (plotstyle.js `JOINS`).
pub const JOINS: [&str; 3] = ["miter", "bevel", "round"];
/// What a solid fill can print as (plotstyle.js `FILLS`).
pub const FILLS: [&str; 8] = ["solid", "horizontal", "vertical", "slant-right", "slant-left", "crosshatch", "diamonds", "dots"];
/// The one style a named table always has (stb.js `NORMAL`).
pub const NORMAL: &str = "Normal";
/// The xdata application an object names its named plot style in (stb.js `PSTYLE_APP`).
pub const PSTYLE_APP: &str = "CADCRAFT_PSTYLE";

/// One colour's pen (plotstyle.js `DEFAULT_PEN`).
#[derive(Clone, Debug, PartialEq)]
pub struct Pen {
    /// None = the object's own colour
    pub color: Option<String>,
    pub gray: bool,
    /// 0 = no ink, 100 = full
    pub screen: u8,
    /// None = the object's own lineweight
    pub lw: Option<f64>,
    pub lt: Option<String>,
    pub cap: Option<String>,
    pub join: Option<String>,
    pub fill: Option<String>,
}
impl Default for Pen {
    fn default() -> Pen {
        Pen { color: None, gray: false, screen: 100, lw: None, lt: None, cap: None, join: None, fill: None }
    }
}
impl Pen {
    fn is_default(&self) -> bool {
        *self == Pen::default()
    }
}

/// One named style of a named table (the pen plus the name a layer or object says).
#[derive(Clone, Debug, PartialEq)]
pub struct NamedStyle {
    pub name: String,
    pub description: String,
    pub pen: Pen,
}

/// A plot style table: colour-dependent or named.
#[derive(Clone, Debug, PartialEq)]
pub struct PlotStyleTable {
    pub name: String,
    pub named: bool,
    pub description: String,
    /// the colour table's pens; only the ones that differ from the default are kept
    pub pens: BTreeMap<u8, Pen>,
    /// the named table's styles, "Normal" first
    pub styles: Vec<NamedStyle>,
    pub lw_list: Vec<f64>,
    pub lt_scale: Option<f64>,
}
impl PlotStyleTable {
    pub fn empty(name: &str, named: bool) -> PlotStyleTable {
        PlotStyleTable {
            name: name.to_string(),
            named,
            description: String::new(),
            pens: BTreeMap::new(),
            styles: Vec::new(),
            lw_list: Vec::new(),
            lt_scale: None,
        }
    }
}

/// The drawing's tables and which one the model and each sheet plot with (`cleanPlotStyles`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlotStyles {
    pub tables: Vec<PlotStyleTable>,
    pub model: String,
    /// sheet name → table name (the reference keeps this on each layout; here it rides the record)
    pub layouts: BTreeMap<String, String>,
}

/// What a pen prints one object as (`applyPen`).
#[derive(Clone, Debug, PartialEq)]
pub struct AppliedPen {
    pub color: String,
    pub lw: f64,
    pub cap: Option<String>,
    pub join: Option<String>,
}

// -------------------------------------------------------------------------------------------------------------------
// Cleaning

fn r3(v: f64) -> f64 {
    if v.is_finite() { js::round(v * 1000.0) / 1000.0 } else { v }
}

fn num_of(v: Option<&Value>) -> Option<f64> {
    match v? {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
        Value::String(s) => {
            let x = js::str_to_number(s);
            x.is_finite().then_some(x)
        }
        _ => None,
    }
}

fn text_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => js::to_js_string(other),
    }
}

/// A description (or a name a person typed): control characters become spaces, 255 characters at most.
fn description_of(v: Option<&Value>) -> String {
    let mut out = String::new();
    for ch in text_of(v).chars() {
        out.push(if ch.is_control() { ' ' } else { ch });
        if out.chars().count() >= 255 {
            break;
        }
    }
    out
}

fn hex_re(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.get(1..).is_some_and(|h| h.chars().all(|c| c.is_ascii_hexdigit()))
}

/// `cleanPen(p)`.
pub fn clean_pen(p: Option<&Value>) -> Pen {
    let Some(o) = p.and_then(Value::as_object) else { return Pen::default() };
    let color = o.get("color").and_then(Value::as_str).filter(|s| hex_re(s)).map(str::to_lowercase);
    let screen = num_of(o.get("screen")).map_or(100.0, |s| js::max(0.0, js::min(100.0, js::round(s))));
    let lw = num_of(o.get("lw")).filter(|v| (0.0..=2.11).contains(v)).map(r3);
    let lt = o
        .get("lt")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| {
            let n = s.chars().count();
            (1..=64).contains(&n) && !s.chars().any(char::is_control)
        })
        .map(str::to_string);
    let cap = o.get("cap").and_then(Value::as_str).filter(|s| CAPS.contains(s)).map(str::to_string);
    let join = o.get("join").and_then(Value::as_str).filter(|s| JOINS.contains(s)).map(str::to_string);
    let fill = o.get("fill").and_then(Value::as_str).filter(|s| FILLS.contains(s) && *s != "solid").map(str::to_string);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let screen = screen as u8;
    Pen { color, gray: o.get("gray") == Some(&Value::Bool(true)), screen, lw, lt, cap, join, fill }
}

/// The `lwList` / `ltScale` a table may carry, cleaned.
fn list_and_scale(o: &Map<String, Value>) -> (Vec<f64>, Option<f64>) {
    let mut lw: Vec<f64> = o
        .get("lwList")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |a| a.iter().filter_map(Value::as_f64).filter(|v| (0.0..=2.11).contains(v)).map(r3).collect());
    lw.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    lw.dedup();
    lw.truncate(MAX_LW_LIST);
    let lt = num_of(o.get("ltScale")).filter(|v| *v > 0.0 && *v <= 100.0 && *v != 1.0);
    (lw, lt)
}

/// `cleanNamedStyles(obj, name)`.
pub fn clean_named_styles(o: &Map<String, Value>, name: &str) -> PlotStyleTable {
    let mut styles: Vec<NamedStyle> = Vec::new();
    for s in o.get("styles").and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().take(MAX_STYLES) {
        let Some(so) = s.as_object() else { continue };
        let nm = text_of(so.get("name")).trim().to_string();
        if !name_ok(&nm) || styles.iter().any(|x| x.name.eq_ignore_ascii_case(&nm)) {
            continue;
        }
        styles.push(NamedStyle { name: nm, description: description_of(so.get("description")), pen: clean_pen(Some(s)) });
    }
    let at = styles.iter().position(|x| x.name.eq_ignore_ascii_case(NORMAL));
    match at {
        Some(0) => {}
        Some(i) => {
            let s = styles.remove(i);
            styles.insert(0, s);
        }
        None => styles.insert(0, NamedStyle { name: NORMAL.into(), description: String::new(), pen: Pen::default() }),
    }
    let (lw_list, lt_scale) = list_and_scale(o);
    PlotStyleTable {
        name: name.to_string(),
        named: true,
        description: description_of(o.get("description")),
        pens: BTreeMap::new(),
        styles,
        lw_list,
        lt_scale,
    }
}

/// `cleanTable(obj)`: a table, or the reason it cannot be one (`shape`, `name`, `reserved`).
pub fn clean_table(v: Option<&Value>) -> Result<PlotStyleTable, &'static str> {
    let Some(o) = v.and_then(Value::as_object) else { return Err("shape") };
    let name = bare_style(&text_of(o.get("name")));
    if !name_ok(&name) {
        return Err("name");
    }
    if BUILTIN.iter().any(|b| b.eq_ignore_ascii_case(&name)) {
        return Err("reserved");
    }
    if o.get("named") == Some(&Value::Bool(true)) {
        return Ok(clean_named_styles(o, &name));
    }
    let mut pens: BTreeMap<u8, Pen> = BTreeMap::new();
    if let Some(src) = o.get("pens").and_then(Value::as_object) {
        for (k, v) in src {
            let n = js::str_to_number(k);
            if !n.is_finite() || n < 1.0 || n > 255.0 || js::round(n) != n {
                continue;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let a = n as u8;
            let p = clean_pen(Some(v));
            if !p.is_default() {
                pens.insert(a, p);
            }
        }
    }
    let (lw_list, lt_scale) = list_and_scale(o);
    Ok(PlotStyleTable {
        name,
        named: false,
        description: description_of(o.get("description")),
        pens,
        styles: Vec::new(),
        lw_list,
        lt_scale,
    })
}

/// A table name a layout or the model may name: without its extension and a valid name.
fn table_name(v: Option<&Value>) -> String {
    let b = bare_style(&text_of(v));
    if name_ok(&b) { b } else { String::new() }
}

/// `cleanPlotStyles(obj)`: the drawing's tables, the model's and the sheets' choices.
pub fn clean_plot_styles(v: Option<&Value>) -> PlotStyles {
    let mut out = PlotStyles::default();
    let Some(o) = v.and_then(Value::as_object) else { return out };
    for t in o.get("tables").and_then(Value::as_array).map_or(&[][..], Vec::as_slice).iter().take(MAX_TABLES) {
        if let Ok(table) = clean_table(Some(t))
            && !out.tables.iter().any(|x| x.name.eq_ignore_ascii_case(&table.name))
        {
            out.tables.push(table);
        }
    }
    out.model = table_name(o.get("model"));
    if let Some(l) = o.get("layouts").and_then(Value::as_object) {
        for (k, v) in l.iter().take(1000) {
            let n = table_name(Some(v));
            if k.chars().count() <= 255 && !n.is_empty() {
                out.layouts.insert(k.clone(), n);
            }
        }
    }
    out
}

/// Does the record hold nothing to save? (`isEmpty` of the plot styles)
pub fn is_empty(ps: &PlotStyles) -> bool {
    ps.tables.is_empty() && ps.model.is_empty() && ps.layouts.is_empty()
}

/// `toValue` of the tables (the drawing's own copy).
pub fn to_value(ps: &PlotStyles) -> Value {
    let mut o = Map::new();
    o.insert("tables".into(), Value::Array(ps.tables.iter().map(table_value).collect()));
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

pub fn pen_value(p: &Pen) -> Value {
    json!({
        "color": p.color,
        "gray": p.gray,
        "screen": p.screen,
        "lw": p.lw,
        "lt": p.lt,
        "cap": p.cap,
        "join": p.join,
        "fill": p.fill,
    })
}

fn table_value(t: &PlotStyleTable) -> Value {
    let mut o = Map::new();
    o.insert("name".into(), json!(t.name));
    if t.named {
        o.insert("named".into(), json!(true));
    }
    o.insert("description".into(), json!(t.description));
    if t.named {
        let styles = t
            .styles
            .iter()
            .map(|s| {
                let mut m = Map::new();
                m.insert("name".into(), json!(s.name));
                m.insert("description".into(), json!(s.description));
                if let Value::Object(p) = pen_value(&s.pen) {
                    m.extend(p);
                }
                Value::Object(m)
            })
            .collect();
        o.insert("styles".into(), Value::Array(styles));
    } else {
        let mut pens = Map::new();
        for (a, p) in &t.pens {
            pens.insert(a.to_string(), pen_value(p));
        }
        o.insert("pens".into(), Value::Object(pens));
    }
    if !t.lw_list.is_empty() {
        o.insert("lwList".into(), Value::Array(t.lw_list.iter().map(|w| json!(w)).collect()));
    }
    if let Some(s) = t.lt_scale {
        o.insert("ltScale".into(), json!(s));
    }
    Value::Object(o)
}

// -------------------------------------------------------------------------------------------------------------------
// Built-ins and lookup

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// `builtinTable(name)`: the built-in table of that name, or None.
pub fn builtin_table(name: &str) -> Option<PlotStyleTable> {
    let n = BUILTIN.iter().find(|b| same(b, &bare_style(name)))?;
    let mut t = PlotStyleTable::empty(n, false);
    if *n == "monochrome" || *n == "grayscale" {
        for a in 1..=255u8 {
            t.pens.insert(a, Pen { color: (*n == "monochrome").then(|| "#000000".to_string()), gray: *n == "grayscale", ..Pen::default() });
        }
    }
    Some(t)
}

/// `tableNames(ps)`: the built-ins first, then the drawing's (`{ name, builtin }`).
pub fn table_names(ps: &PlotStyles) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = BUILTIN.iter().map(|n| ((*n).to_string(), true)).collect();
    out.extend(ps.tables.iter().map(|t| (t.name.clone(), false)));
    out
}

/// `findTable(ps, name)`: a built-in or the drawing's table, the extension and case ignored.
pub fn find_table(ps: &PlotStyles, name: &str) -> Option<PlotStyleTable> {
    if bare_style(name).is_empty() {
        return None;
    }
    builtin_table(name).or_else(|| ps.tables.iter().find(|t| same(&t.name, &bare_style(name))).cloned())
}

/// `styleNameFor(ps, layout)`: the table the model (None) or a sheet plots with ('' = none chosen).
pub fn style_name_for(ps: &PlotStyles, layout: Option<&str>) -> String {
    match layout {
        Some(l) => ps.layouts.get(l).cloned().unwrap_or_default(),
        None => ps.model.clone(),
    }
}

/// Make a table the model's (None) or a sheet's choice; an unknown name changes nothing.
pub fn assign(ps: &PlotStyles, layout: Option<&str>, name: &str) -> Option<PlotStyles> {
    let n = bare_style(name);
    let mut out = ps.clone();
    if n.is_empty() {
        match layout {
            Some(l) => {
                out.layouts.remove(l);
            }
            None => out.model.clear(),
        }
        return Some(out);
    }
    let canonical = find_table(ps, &n)?.name;
    match layout {
        Some(l) => {
            out.layouts.insert(l.to_string(), canonical);
        }
        None => out.model = canonical,
    }
    Some(out)
}

// -------------------------------------------------------------------------------------------------------------------
// Colours → pens

/// `aciOf(hex)`: the standard colour a printed colour is (7 for 'ink' and for anything unreadable).
pub fn aci_of(hex: &str) -> u8 {
    if hex.is_empty() || hex == "ink" {
        return 7;
    }
    let k = hex.to_lowercase();
    // the smallest ACI wins: the reference builds its map from 255 down to 1, so 1 overwrites 10 (both are #ff0000)
    for i in 1..=255u32 {
        let h = aci_hex(f64::from(i));
        if h != "ink" && h == k {
            #[allow(clippy::cast_possible_truncation)]
            return i as u8;
        }
    }
    if hex_re(&k) {
        #[allow(clippy::cast_possible_truncation)]
        return nearest_aci(&k) as u8;
    }
    7
}

/// `penOf(table, aci)`: the pen with every key filled in.
pub fn pen_of(table: &PlotStyleTable, aci: u8) -> Pen {
    table.pens.get(&aci).cloned().unwrap_or_default()
}

fn rgb(hex: &str) -> Option<[f64; 3]> {
    if !hex_re(hex) {
        return None;
    }
    let g = |i: usize| -> f64 {
        hex.get(i..i.saturating_add(2)).map_or(0.0, |s| {
            let mut v = 0.0;
            for ch in s.chars() {
                v = v * 16.0 + f64::from(ch.to_digit(16).unwrap_or(0));
            }
            v
        })
    };
    Some([g(1), g(3), g(5)])
}

fn hex_of(c: [f64; 3]) -> String {
    let mut out = String::from("#");
    for v in c {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let i = js::round(js::max(0.0, js::min(255.0, v))) as u8;
        out.push_str(&format!("{i:02x}"));
    }
    out
}

/// `snapLw(table, lw)`: a printed lineweight gone to the nearest of the table's own list.
pub fn snap_lw(table: Option<&PlotStyleTable>, lw: f64) -> f64 {
    let Some(l) = table.map(|t| &t.lw_list).filter(|l| !l.is_empty() && lw >= 0.0) else { return lw };
    let mut best = l.first().copied().unwrap_or(lw);
    for w in l {
        if (w - lw).abs() < (best - lw).abs() {
            best = *w;
        }
    }
    best
}

/// `applyPenWith(table, pen, color, lw)`: one stroke as it prints.
pub fn apply_pen_with(table: Option<&PlotStyleTable>, p: Option<&Pen>, color: &str, lw: f64) -> AppliedPen {
    let base = if color.is_empty() || color == "ink" { "#000000".to_string() } else { color.to_lowercase() };
    let Some(p) = p.filter(|_| table.is_some()) else {
        return AppliedPen { color: base, lw, cap: None, join: None };
    };
    let mut c = p.color.as_deref().filter(|x| hex_re(x)).map(str::to_lowercase).unwrap_or_else(|| base.clone());
    let mut v = rgb(&c).unwrap_or([0.0, 0.0, 0.0]);
    if p.gray {
        let y = 0.299 * v[0] + 0.587 * v[1] + 0.114 * v[2];
        v = [y, y, y];
    }
    let s = js::min(100.0, f64::from(p.screen)) / 100.0;
    if s < 1.0 {
        v = [255.0 - (255.0 - v[0]) * s, 255.0 - (255.0 - v[1]) * s, 255.0 - (255.0 - v[2]) * s];
    }
    c = hex_of(v);
    AppliedPen { color: c, lw: snap_lw(table, p.lw.filter(|w| *w >= 0.0).unwrap_or(lw)), cap: p.cap.clone(), join: p.join.clone() }
}

/// `applyPen(table, color, lw)`: one stroke as the table prints it (no table = as drawn, 'ink' black).
pub fn apply_pen(table: Option<&PlotStyleTable>, color: &str, lw: f64) -> AppliedPen {
    match table {
        Some(t) => apply_pen_with(Some(t), Some(&pen_of(t, aci_of(color))), color, lw),
        None => apply_pen_with(None, None, color, lw),
    }
}

/// `penStyleOf(table, color)`: the linetype and fill style a pen gives its colour's objects (None = its own).
pub fn pen_style_of(table: Option<&PlotStyleTable>, color: &str) -> (Option<String>, Option<String>) {
    let Some(t) = table else { return (None, None) };
    let p = pen_of(t, aci_of(color));
    (p.lt, p.fill.filter(|f| f != "solid"))
}

/// `styleOf(table, name)`: the named style's pen; an unknown name prints with the first style (Normal).
pub fn style_of(table: &PlotStyleTable, name: &str) -> Pen {
    if !table.named {
        return Pen::default();
    }
    let n = name.trim();
    table
        .styles
        .iter()
        .find(|s| !n.is_empty() && s.name.eq_ignore_ascii_case(n))
        .or_else(|| table.styles.first())
        .map(|s| s.pen.clone())
        .unwrap_or_default()
}

/// `styleNames(table)`.
pub fn style_names(table: &PlotStyleTable) -> Vec<&str> {
    if table.named { table.styles.iter().map(|s| s.name.as_str()).collect() } else { Vec::new() }
}

/// `setPens(table, acis, patch)`.
pub fn set_pens(table: &PlotStyleTable, acis: &[u8], patch: &Pen) -> PlotStyleTable {
    let mut out = table.clone();
    for a in acis {
        let mut p = pen_of(&out, *a);
        p.color = patch.color.clone();
        p.gray = patch.gray;
        p.screen = patch.screen;
        p.lw = patch.lw;
        p.lt = patch.lt.clone();
        p.cap = patch.cap.clone();
        p.join = patch.join.clone();
        p.fill = patch.fill.clone();
        if p.is_default() {
            out.pens.remove(a);
        } else {
            out.pens.insert(*a, p);
        }
    }
    out
}

// -------------------------------------------------------------------------------------------------------------------
// The object's and the layer's named style (stb.js)

/// `objectStyle(e)`: the named plot style an object names in `CADCRAFT_PSTYLE` xdata ('' = its layer's).
pub fn object_style(e: &cc_cad::entity::Entity) -> Option<String> {
    let x = e.get("xd")?.get(PSTYLE_APP)?;
    let first = x.as_array()?.first()?;
    let name = first.as_array()?.get(1)?.as_str()?.trim();
    (!name.is_empty()).then(|| name.chars().take(64).collect())
}

/// The named plot style a layer names (`layer.pstyle`); '' = Normal / the layer's colour.
pub fn layer_style(layer: &cc_cad::doc::Layer) -> String {
    layer
        .extra
        .get("pstyle")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("ByLayer"))
        .unwrap_or("")
        .to_string()
}

/// The pen a named table gives an object: its own style's, else its layer's, else none (the object's own look).
///
/// A style the table does not have is Normal: the reference's `namedEntities` then yields the object unchanged, and the
/// layer's style (which `namedDoc` already applied) prints it — so an unknown object style falls back to the layer's.
pub fn named_pen(table: &PlotStyleTable, object: &str, layer: &str) -> Option<Pen> {
    if !table.named {
        return None;
    }
    fn pen_of_named(table: &PlotStyleTable, n: &str) -> Option<Pen> {
        if n.is_empty() || n.eq_ignore_ascii_case(NORMAL) {
            return None;
        }
        let known = table.styles.iter().any(|s| s.name.eq_ignore_ascii_case(n));
        let p = style_of(table, n);
        (known && p != Pen::default()).then_some(p)
    }
    pen_of_named(table, object).or_else(|| pen_of_named(table, layer))
}

// -------------------------------------------------------------------------------------------------------------------
// Files (.ctb / .stb), read as ctb.js / stb.js read them

/// `key=value` lines and `name { … }` blocks → a tree.
#[derive(Clone, Debug, Default)]
pub struct BlockTree {
    pub values: Vec<(String, String)>,
    pub blocks: Vec<(String, BlockTree)>,
}
impl BlockTree {
    pub fn value(&self, k: &str) -> Option<&str> {
        self.values.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str())
    }
    pub fn block(&self, k: &str) -> Option<&BlockTree> {
        self.blocks.iter().find(|(kk, _)| kk == k).map(|(_, v)| v)
    }
    fn set(&mut self, k: String, v: String) {
        match self.values.iter_mut().find(|(kk, _)| *kk == k) {
            Some(slot) => slot.1 = v,
            None => self.values.push((k, v)),
        }
    }
}

/// `parseBlocks(text)`: the table text → its value/block tree (8 nested blocks at most).
pub fn parse_blocks(text: &str) -> BlockTree {
    let mut root = BlockTree::default();
    let mut stack: Vec<(String, BlockTree)> = Vec::new();
    for raw in text.split(['\n', '\0']) {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        if line == "}" {
            if let Some((name, tree)) = stack.pop() {
                match stack.last_mut() {
                    Some((_, parent)) => parent.blocks.push((name, tree)),
                    None => root.blocks.push((name, tree)),
                }
            }
            continue;
        }
        if let Some(name) = line.strip_suffix('{') {
            let name = name.trim();
            if !name.is_empty() && !name.contains(['=', '{', '}']) && stack.len() < 8 {
                stack.push((name.to_string(), BlockTree::default()));
                continue;
            }
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim().to_string();
            let mut v = v.trim().to_string();
            if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
                v = v.get(1..v.len().saturating_sub(1)).unwrap_or("").to_string();
            }
            let frame = match stack.last_mut() {
                Some((_, t)) => t,
                None => &mut root,
            };
            frame.set(k, v);
        }
    }
    // a damaged file that ends inside a block: its blocks are kept where they were
    while let Some((name, tree)) = stack.pop() {
        match stack.last_mut() {
            Some((_, parent)) => parent.blocks.push((name, tree)),
            None => root.blocks.push((name, tree)),
        }
    }
    root
}

/// The latin-1 text of some bytes (every byte is one character, as `TextDecoder('latin1')`).
fn latin1(b: &[u8]) -> String {
    b.iter().map(|c| char::from(*c)).collect()
}

const MAX_BYTES: usize = 8 * 1024 * 1024;
const MAX_TEXT: usize = 16 * 1024 * 1024;

/// The table's text: a zlib stream somewhere after the header, else the body as it is (`ctb.js` `bodyText`).
fn body_text(b: &[u8]) -> Option<String> {
    let head = latin1(b.get(..b.len().min(200_000)).unwrap_or(b));
    if head.contains("aci_table") || head.contains("plot_style") {
        return Some(latin1(b));
    }
    let end = b.len().saturating_sub(2).min(600);
    for i in 8..end {
        if b.get(i) != Some(&0x78) {
            continue;
        }
        if !b.get(i.saturating_add(1)).is_some_and(|c| matches!(c, 0x01 | 0x5e | 0x9c | 0xda)) {
            continue;
        }
        if let Some(rest) = b.get(i..)
            && let Ok(out) = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(rest, MAX_TEXT)
        {
            let t = latin1(&out);
            if t.contains("aci_table") || t.contains("plot_style") {
                return Some(t);
            }
        }
    }
    None
}

fn num_text(s: &str) -> Option<f64> {
    let v = js::str_to_number(s);
    v.is_finite().then_some(v)
}

fn hex2(n: u32) -> String {
    format!("{:02x}", n & 0xff)
}

/// `c >>> 0` for the colour a table file wrote as a signed 32-bit number.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn u32_of(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc() % 4_294_967_296.0;
    let m = if m < 0.0 { m + 4_294_967_296.0 } else { m };
    m as u32
}

/// `penFromValues(v, lw)`: the pen fields a table block holds.
pub fn pen_from_values(v: &BlockTree, lw: &BlockTree) -> Pen {
    let mut p = Pen::default();
    if let Some(c) = v.value("color").and_then(num_text) {
        let u = u32_of(c);
        if u != 0xffff_ffff && (u >> 24) != 0xc3 {
            p.color = Some(format!("#{}{}{}", hex2(u >> 16), hex2(u >> 8), hex2(u)));
        }
    }
    if let Some(s) = v.value("screen").and_then(num_text)
        && (0.0..100.0).contains(&s)
    {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let s = js::round(s) as u8;
        if s < 100 {
            p.screen = s;
        }
    }
    if let Some(i) = v.value("lineweight").and_then(num_text)
        && i > 0.0
        && js::round(i) == i
    {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let k = i as usize;
        if let Some(mm) = lw.values.get(k).and_then(|(_, s)| num_text(s))
            && mm >= 0.0
        {
            p.lw = Some(r3(mm));
        }
    }
    let cap = v.value("end_style").and_then(num_text);
    p.cap = match cap {
        Some(0.0) => Some("butt".into()),
        Some(1.0) => Some("square".into()),
        Some(2.0) => Some("round".into()),
        _ => None,
    };
    let join = v.value("join_style").and_then(num_text);
    p.join = match join {
        Some(0.0) => Some("miter".into()),
        Some(1.0) => Some("bevel".into()),
        Some(2.0) => Some("round".into()),
        _ => None,
    };
    p
}

/// What reading a table file made: the table and what the reader guessed (`notes`, the reference's codes).
pub struct ReadTable {
    pub table: PlotStyleTable,
    pub notes: Vec<&'static str>,
}

/// `readStb(bytes)`: a named table (`.stb`).
pub fn read_stb(b: &[u8]) -> Result<ReadTable, &'static str> {
    if b.len() < 20 {
        return Err("not_stb");
    }
    if b.len() > MAX_BYTES {
        return Err("big");
    }
    let Some(text) = body_text(b) else { return Err("not_stb") };
    let tree = parse_blocks(&text);
    let Some(ps) = tree.block("plot_style") else {
        return Err(if tree.block("aci_table").is_some() { "colour" } else { "not_stb" });
    };
    let lw = tree.block("lineweight_table").cloned().unwrap_or_default();
    let mut styles: Vec<Value> = Vec::new();
    let mut ordered: Vec<(&String, &BlockTree)> = ps.blocks.iter().map(|(k, v)| (k, v)).collect();
    ordered.sort_by(|a, b| {
        num_text(a.0).unwrap_or(f64::NAN).partial_cmp(&num_text(b.0).unwrap_or(f64::NAN)).unwrap_or(core::cmp::Ordering::Equal)
    });
    for (k, blk) in ordered {
        if !num_text(k).is_some_and(|n| js::round(n) == n) {
            continue;
        }
        let name = blk.value("name").or_else(|| blk.value("localized_name")).unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        let pen = pen_from_values(blk, &lw);
        let mut m = Map::new();
        m.insert("name".into(), json!(name));
        m.insert("description".into(), json!(blk.value("description").unwrap_or("").chars().take(255).collect::<String>()));
        if let Value::Object(p) = pen_value(&pen) {
            m.extend(p);
        }
        styles.push(Value::Object(m));
    }
    if styles.is_empty() {
        return Err("not_stb");
    }
    let src = json!({ "name": "stb", "named": true, "description": tree.value("description").unwrap_or(""), "styles": styles });
    let table = clean_table(Some(&src)).map_err(|_| "not_stb")?;
    Ok(ReadTable { table, notes: vec!["colour_order", "lineweight_zero", "not_read"] })
}

/// `readCtb(bytes)`: a colour table (`.ctb`).
pub fn read_ctb(b: &[u8]) -> Result<ReadTable, &'static str> {
    if b.len() < 20 {
        return Err("not_ctb");
    }
    if b.len() > MAX_BYTES {
        return Err("big");
    }
    let Some(text) = body_text(b) else { return Err("not_ctb") };
    let tree = parse_blocks(&text);
    let Some(aci) = tree.block("aci_table") else {
        return Err(if tree.block("plot_style").is_some() { "named" } else { "not_ctb" });
    };
    let lw = tree.block("lineweight_table").cloned().unwrap_or_default();
    let mut pens = Map::new();
    let mut ordered: Vec<(&String, &BlockTree)> = aci.blocks.iter().map(|(k, v)| (k, v)).collect();
    ordered.sort_by(|a, b| {
        num_text(a.0).unwrap_or(f64::NAN).partial_cmp(&num_text(b.0).unwrap_or(f64::NAN)).unwrap_or(core::cmp::Ordering::Equal)
    });
    for (k, blk) in ordered {
        let Some(n) = num_text(k).filter(|n| (0.0..=254.0).contains(n) && js::round(*n) == *n) else { continue };
        let pen = pen_from_values(blk, &lw);
        if pen == Pen::default() {
            continue;
        }
        let a = js::round(n);
        pens.insert(js::num_to_string(a + 1.0), pen_value(&pen));
    }
    let src = json!({ "name": "ctb", "description": tree.value("description").unwrap_or("").chars().take(200).collect::<String>(), "pens": pens });
    let table = clean_table(Some(&src)).map_err(|e| if e == "big" { "big" } else { "not_ctb" })?;
    Ok(ReadTable { table, notes: vec!["colour_order", "lineweight_zero", "not_read"] })
}

/// `readTableBytes(bytes)`: a named table, else a colour table (`{ kind: 'named' | 'colour' }`).
pub fn read_table_bytes(b: &[u8]) -> Result<(ReadTable, &'static str), &'static str> {
    match read_stb(b) {
        Ok(r) => Ok((r, "named")),
        Err(e) if e == "big" => Err(e),
        Err(_) => read_ctb(b).map(|r| (r, "colour")),
    }
}
