//! `blockparams.js` + `paramblock.js`: block parameters and the parametric lists (CadCraft 0.12.1, SU.1804 / PB.1).
//!
//! A block definition may carry a [`BlockParams`] record:
//!
//! ```text
//! params  [{ name, expr, kind?, note?, min?, max?, step?, list? }]   the Parameters manager's table (expr.js formulas)
//! vis     [{ name, objects: [bpk…], states: [{ name, show: [bpk…], when? }], expr?, def? }]
//! acts    what the parameters do to the objects (stretch, move, rotate, scale, mirror, array, polar, set, label, show)
//! grips   handles on a placed block (linear, angle, flip, list)
//! tables  size tables (a row sets several parameters at once)
//! k       drawing units per parameter unit
//! ```
//!
//! An object of the block takes part in a visibility parameter by its own integer `bpk`; a placed reference keeps its
//! own values and visibility choices in [`RefBp`] (`insert.bp = { vals, vis }`). A formula is data: the language is
//! [`crate::expr`], never `eval`. The caps and every cleaning rule are the reference's; a file's parameter record is
//! hostile input and is dropped piece by piece, never made to throw.
//!
//! The reference stores the record in an unused `CADCRAFT_BPARAMS` block of POINTs with `CCBPR:` pieces (a JSON payload
//! with the definitions, their objects' keys and each reference's values). [`payload_text`] and [`apply_payload`] are
//! that side of it; the block carriage itself is `cc-io-cad`'s `layerstates_file::META_BLOCKS`.

#[allow(unused_imports)]
use crate::doc::Doc;
use crate::entity::{Entity, Geo, Obj};
use crate::expr::{self, Ast};
use crate::js;
use serde_json::Value;

/// `KINDS`.
pub const KINDS: [&str; 5] = ["number", "length", "angle", "count", "yesno"];
/// `BP_LIMITS` (a parameter's formula is `PLIM.expr`, 1000).
pub const LIMITS: BpLimits = BpLimits { params: 200, vis: 20, states: 64, objects: 100_000, name: 40, expr: 1000, label: 64 };
/// `PB_LIMITS` (the parametric lists' own caps).
pub const PB_LIMITS: PbLimits = PbLimits {
    acts: 400,
    grips: 40,
    tables: 12,
    cols: 24,
    rows: 400,
    keys: 100_000,
    list: 200,
    expr: 400,
    label: 64,
    text: 200,
    copies: 2000,
    out: 200_000,
    fields: 24,
};
/// `PLIM.note`.
pub const NOTE_MAX: usize = 200;

/// The `BP_LIMITS` table of the reference.
#[derive(Clone, Copy, Debug)]
pub struct BpLimits {
    pub params: usize,
    pub vis: usize,
    pub states: usize,
    pub objects: usize,
    pub name: usize,
    pub expr: usize,
    pub label: usize,
}
/// The `PB_LIMITS` table of the reference.
#[derive(Clone, Copy, Debug)]
pub struct PbLimits {
    pub acts: usize,
    pub grips: usize,
    pub tables: usize,
    pub cols: usize,
    pub rows: usize,
    pub keys: usize,
    pub list: usize,
    pub expr: usize,
    pub label: usize,
    pub text: usize,
    pub copies: usize,
    pub out: usize,
    pub fields: usize,
}

/// A parameter of the definition.
#[derive(Clone, Debug, PartialEq)]
pub struct Param {
    pub name: String,
    pub expr: String,
    pub kind: Option<String>,
    pub note: Option<String>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub list: Option<Vec<f64>>,
}
impl Param {
    pub fn kind_str(&self) -> &str {
        self.kind.as_deref().unwrap_or("number")
    }
}

/// One state of a visibility parameter: its name, the object keys it shows, and the formula value that picks it.
#[derive(Clone, Debug, PartialEq)]
pub struct VisState {
    pub name: String,
    pub show: Vec<i64>,
    pub when: Option<f64>,
}

/// A visibility parameter: the objects it governs and its states.
#[derive(Clone, Debug, PartialEq)]
pub struct Vis {
    pub name: String,
    pub objects: Vec<i64>,
    pub states: Vec<VisState>,
    pub expr: Option<String>,
    pub def: Option<String>,
}
impl Vis {
    fn state(&self, name: &str) -> Option<&VisState> {
        self.states.iter().find(|s| s.name == name)
    }
}

/// One action. `vals` holds the action's formula fields (cleaned to text), in the reference's field order.
#[derive(Clone, Debug, PartialEq)]
pub struct Act {
    pub t: String,
    pub keys: Option<Vec<i64>>,
    pub when: Option<String>,
    pub vals: Obj,
    pub key: Option<i64>,
    pub f: Option<Obj>,
    pub text: Option<String>,
}
/// One grip.
#[derive(Clone, Debug, PartialEq)]
pub struct Grip {
    pub t: String,
    pub name: Option<String>,
    pub param: Option<String>,
    pub table: Option<String>,
    pub vis: Option<String>,
    pub x: String,
    pub y: String,
    pub vals: Obj,
}
/// One row of a size table: its name and one formula per column.
#[derive(Clone, Debug, PartialEq)]
pub struct TableRow {
    pub name: String,
    pub vals: Vec<String>,
}
/// A size table.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub name: String,
    pub cols: Vec<String>,
    pub rows: Vec<TableRow>,
}

/// A block's parameters.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockParams {
    pub params: Vec<Param>,
    pub vis: Vec<Vis>,
    pub acts: Vec<Act>,
    pub grips: Vec<Grip>,
    pub tables: Vec<Table>,
    pub k: Option<f64>,
}

/// A placed reference's own values and visibility choices (`insert.bp`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RefBp {
    pub vals: Obj,
    pub vis: Obj,
}
impl RefBp {
    pub fn is_empty(&self) -> bool {
        self.vals.is_empty() && self.vis.is_empty()
    }
}

/// `emptyBp`.
pub fn empty_bp() -> BlockParams {
    BlockParams::default()
}

/// `hasBp`: a definition's parameters or visibility parameters exist (the parametric lists alone do not count).
pub fn has_bp(bp: Option<&BlockParams>) -> bool {
    bp.is_some_and(|b| !b.params.is_empty() || !b.vis.is_empty())
}

/// `hasDyn`/`isParametric`: the shape follows the parameters.
pub fn has_dyn(bp: Option<&BlockParams>) -> bool {
    bp.is_some_and(|b| !b.acts.is_empty() || !b.grips.is_empty() || !b.tables.is_empty())
}

/// `takesBp`: a block not from a DWG's own dynamic data, and not an xref.
pub fn takes_bp(block: &crate::doc::Block) -> bool {
    block.dyn_.is_none() && block.xref.is_none()
}

// -------------------------------------------------------------------------------------------------------- cleaning

/// The reference's `text`: control characters removed, trimmed, at most `max` UTF-16 units.
pub fn text(s: &str, max: usize) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if ch <= '\u{1f}' || ch == '\u{7f}' {
            continue;
        }
        if out.encode_utf16().count() >= max {
            break;
        }
        out.push(ch);
    }
    js::trim(&out).to_string()
}

#[allow(clippy::cast_possible_truncation)]
fn is_key(v: &Value) -> Option<i64> {
    v.as_f64().filter(|x| x.is_finite() && x.fract() == 0.0 && *x >= 0.0 && *x <= 1e9).map(|x| x as i64)
}
fn key_ok(k: i64) -> bool {
    (0..=1_000_000_000).contains(&k)
}
fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && x.abs() < 1e12)
}

/// `cleanValueSet`: { min?, max?, step?, list? }.
pub fn clean_value_set(v: &Value, out: &mut Param) {
    let Some(o) = v.as_object() else { return };
    if let Some(min) = fin(o.get("min")) {
        out.min = Some(min);
    }
    if let Some(max) = fin(o.get("max"))
        && out.min.is_none_or(|m| max >= m)
    {
        out.max = Some(max);
    }
    if let Some(step) = fin(o.get("step")).filter(|s| *s > 0.0) {
        out.step = Some(step);
    }
    if let Some(a) = o.get("list").and_then(Value::as_array) {
        let mut list: Vec<f64> = Vec::new();
        for x in a {
            if let Some(v) = fin(Some(x))
                && !list.iter().any(|y| (y - v).abs() <= f64::EPSILON * js::max(1.0, v.abs()))
            {
                list.push(v);
            }
        }
        list.truncate(PB_LIMITS.list);
        if !list.is_empty() {
            out.list = Some(list);
        }
    }
}

/// `nameProblem`: why a name cannot be a parameter, or None (the reference's message text).
pub fn name_problem(name: &str, params: &[Param], me: Option<usize>) -> Option<String> {
    if !expr::name_ok(name) {
        return Some("A name starts with a letter or _ and has only letters, digits and _ (40 at most).".into());
    }
    if expr::reserved(name) || expr::reserved(&name.to_lowercase()) {
        return Some(format!("\"{name}\" is a function, constant or unit name."));
    }
    if matches!(name, "__proto__" | "constructor" | "prototype") {
        return Some(format!("\"{name}\" is reserved."));
    }
    if params.iter().enumerate().any(|(i, p)| p.name == name && Some(i) != me) {
        return Some(format!("There is already a parameter called \"{name}\"."));
    }
    None
}

fn formula_ok(src: &str, names: Option<&[String]>) -> bool {
    !js::trim(src).is_empty() && src.encode_utf16().count() <= PB_LIMITS.expr && expr::parse(src, names).is_ok()
}

/// Untrusted `bp` → a clean copy, or None when it holds nothing. Never throws.
pub fn clean_bp(raw: &Value) -> Option<BlockParams> {
    let raw = raw.as_object()?;
    let mut out = BlockParams::default();
    let mut names: Vec<String> = Vec::new();
    if let Some(list) = raw.get("params").and_then(Value::as_array) {
        for p in list.iter().take(LIMITS.params) {
            let Some(po) = p.as_object() else { continue };
            let Some(name) = po.get("name").and_then(Value::as_str) else { continue };
            let Some(expr_src) = po.get("expr").and_then(Value::as_str) else { continue };
            if name_problem(name, &out.params, None).is_some() || expr_src.encode_utf16().count() > LIMITS.expr || !expr::parses(expr_src) {
                continue;
            }
            let mut q = Param {
                name: name.to_string(),
                expr: expr_src.to_string(),
                kind: None,
                note: None,
                min: None,
                max: None,
                step: None,
                list: None,
            };
            if let Some(k) = po.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k) && *k != "number") {
                q.kind = Some(k.to_string());
            }
            if let Some(n) = po.get("note").and_then(Value::as_str).filter(|n| !n.is_empty()) {
                q.note = Some(text(n, NOTE_MAX));
            }
            clean_value_set(&Value::Object(po.clone()), &mut q);
            names.push(q.name.clone());
            out.params.push(q);
        }
    }
    let mut lower: Vec<String> = Vec::new();
    if let Some(list) = raw.get("vis").and_then(Value::as_array) {
        for v in list.iter().take(LIMITS.vis) {
            let Some(vo) = v.as_object() else { continue };
            let name = text(vo.get("name").and_then(Value::as_str).unwrap_or(""), LIMITS.label);
            if name.is_empty() || lower.contains(&name.to_lowercase()) {
                continue;
            }
            let mut objects: Vec<i64> = Vec::new();
            if let Some(a) = vo.get("objects").and_then(Value::as_array) {
                for x in a {
                    if let Some(k) = is_key(x)
                        && !objects.contains(&k)
                    {
                        objects.push(k);
                    }
                }
            }
            objects.truncate(LIMITS.objects);
            let own: Vec<i64> = objects.clone();
            let mut states: Vec<VisState> = Vec::new();
            let mut seen: Vec<String> = Vec::new();
            if let Some(sl) = vo.get("states").and_then(Value::as_array) {
                for s in sl.iter().take(LIMITS.states) {
                    let Some(so) = s.as_object() else { continue };
                    let sn = text(so.get("name").and_then(Value::as_str).unwrap_or(""), LIMITS.label);
                    if sn.is_empty() || seen.contains(&sn.to_lowercase()) {
                        continue;
                    }
                    seen.push(sn.to_lowercase());
                    let mut show: Vec<i64> = Vec::new();
                    if let Some(a) = so.get("show").and_then(Value::as_array) {
                        for x in a {
                            if let Some(k) = is_key(x)
                                && own.contains(&k)
                                && !show.contains(&k)
                            {
                                show.push(k);
                            }
                        }
                    }
                    states.push(VisState { name: sn, show, when: so.get("when").and_then(Value::as_f64).filter(|w| w.is_finite()) });
                }
            }
            if states.is_empty() {
                continue;
            }
            lower.push(name.to_lowercase());
            let mut q = Vis { name, objects, states, expr: None, def: None };
            if let Some(e) = vo.get("expr").and_then(Value::as_str).map(js::trim).filter(|e| !e.is_empty())
                && e.encode_utf16().count() <= LIMITS.expr
                && expr::parses(e)
            {
                q.expr = Some(e.to_string());
            }
            if let Some(d) = vo.get("def").and_then(Value::as_str)
                && q.states.iter().any(|s| s.name == d)
            {
                q.def = Some(d.to_string());
            }
            out.vis.push(q);
        }
    }
    let vis_names: Vec<String> = out.vis.iter().map(|v| v.name.clone()).collect();
    let dyn_ = clean_dyn(raw, &names, &vis_names);
    out.acts = dyn_.acts;
    out.grips = dyn_.grips;
    out.tables = dyn_.tables;
    if let Some(k) = fin(raw.get("k")).filter(|k| *k > 0.0 && *k != 1.0)
        && (!out.acts.is_empty() || !out.grips.is_empty())
    {
        out.k = Some(k);
    }
    has_bp(Some(&out)).then_some(out)
}

/// `cleanRef`: an untrusted `insert.bp`, or None.
pub fn clean_ref(raw: &Value, bp: Option<&BlockParams>) -> Option<RefBp> {
    let raw = raw.as_object()?;
    let mut out = RefBp::default();
    if let Some(v) = raw.get("vals").and_then(Value::as_object) {
        for (k, x) in v.iter().take(LIMITS.params) {
            let Some(s) = x.as_str() else { continue };
            if s.encode_utf16().count() <= LIMITS.expr && expr::parses(s) && bp.is_none_or(|b| b.params.iter().any(|p| p.name == *k)) {
                out.vals.insert(k.clone(), Value::String(s.to_string()));
            }
        }
    }
    if let Some(v) = raw.get("vis").and_then(Value::as_object) {
        for (k, x) in v.iter().take(LIMITS.vis) {
            let Some(s) = x.as_str() else { continue };
            if s.encode_utf16().count() > LIMITS.label {
                continue;
            }
            let ok = bp.is_none_or(|b| b.vis.iter().any(|v| v.name == *k && v.states.iter().any(|q| q.name == s)));
            if ok {
                out.vis.insert(k.clone(), Value::String(s.to_string()));
            }
        }
    }
    (!out.is_empty()).then_some(out)
}

// -------------------------------------------------------------------------------------------------------- the parametric lists

struct Dyn {
    acts: Vec<Act>,
    grips: Vec<Grip>,
    tables: Vec<Table>,
}

const ACT_TYPES: [&str; 10] = ["stretch", "move", "rotate", "scale", "mirror", "array", "polar", "set", "label", "show"];
const GRIP_TYPES: [&str; 4] = ["linear", "angle", "flip", "list"];

/// The formula fields each action needs (and may have).
fn act_fields(t: &str) -> (&'static [&'static str], &'static [&'static str]) {
    match t {
        "stretch" => (&["x0", "y0", "x1", "y1", "dx", "dy"], &[]),
        "move" => (&["dx", "dy"], &[]),
        "rotate" => (&["a", "cx", "cy"], &[]),
        "scale" => (&["s", "cx", "cy"], &[]),
        "mirror" => (&["x0", "y0", "x1", "y1"], &[]),
        "array" => (&["n", "dx", "dy"], &["rows", "rdx", "rdy"]),
        "polar" => (&["n", "cx", "cy", "a"], &[]),
        _ => (&[], &[]),
    }
}
fn field_ok(name: &str) -> bool {
    let b = name.as_bytes();
    !b.is_empty()
        && b.len() <= 12
        && b.first().is_some_and(|c| c.is_ascii_lowercase())
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn label_names(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        let tail = rest.get(i.saturating_add(1)..).unwrap_or("");
        let name: String = tail.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let n = name.len();
        let close = tail.get(n..).is_some_and(|t| t.starts_with('}') || t.starts_with(':'));
        let valid = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        if valid && close {
            out.push(name);
        }
        rest = tail.get(n..).unwrap_or("");
    }
    out
}

/// `cleanDyn`: only what is sound survives (never throws). Formulas must name the block's own parameters.
fn clean_dyn(raw: &Obj, names: &[String], vis_names: &[String]) -> Dyn {
    let mut out = Dyn { acts: Vec::new(), grips: Vec::new(), tables: Vec::new() };
    let nm: Vec<String> = names.to_vec();
    let f = |v: Option<&Value>| -> Option<String> {
        match v {
            Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite() && x.abs() < 1e12).map(expr::format_number),
            Some(Value::String(s)) if formula_ok(s, Some(&nm)) => Some(js::trim(s).to_string()),
            _ => None,
        }
    };
    if let Some(list) = raw.get("acts").and_then(Value::as_array) {
        for a in list.iter().take(PB_LIMITS.acts) {
            let Some(ao) = a.as_object() else { continue };
            let Some(t) = ao.get("t").and_then(Value::as_str).filter(|t| ACT_TYPES.contains(t)) else { continue };
            let mut q = Act { t: t.to_string(), keys: None, when: None, vals: Obj::new(), key: None, f: None, text: None };
            if let Some(ks) = ao.get("keys").and_then(Value::as_array) {
                let mut keys: Vec<i64> = Vec::new();
                for x in ks {
                    if let Some(k) = is_key(x)
                        && !keys.contains(&k)
                    {
                        keys.push(k);
                    }
                }
                keys.truncate(PB_LIMITS.keys);
                if !keys.is_empty() {
                    q.keys = Some(keys);
                }
            }
            if ao.contains_key("when") {
                let Some(w) = f(ao.get("when")) else { continue };
                q.when = Some(w);
            }
            let (need, may) = act_fields(t);
            let mut all = Vec::new();
            all.extend_from_slice(need);
            all.extend_from_slice(may);
            let mut ok = true;
            for &k in need {
                match f(ao.get(k)) {
                    Some(v) => {
                        q.vals.insert(k.to_string(), Value::String(v));
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if !ok {
                continue;
            }
            for &k in may {
                if let Some(v) = f(ao.get(k)) {
                    q.vals.insert(k.to_string(), Value::String(v));
                }
            }
            if t == "set" || t == "label" {
                let Some(k) = ao.get("key").and_then(is_key) else { continue };
                q.key = Some(k);
                q.keys = None;
            }
            if t == "set" {
                let Some(fo) = ao.get("f").and_then(Value::as_object) else { continue };
                let mut fields = Obj::new();
                for (k, v) in fo.iter().take(PB_LIMITS.fields) {
                    if field_ok(k)
                        && let Some(x) = f(Some(v))
                    {
                        fields.insert(k.clone(), Value::String(x));
                    }
                }
                if fields.is_empty() {
                    continue;
                }
                q.f = Some(fields);
            }
            if t == "label" {
                let Some(s) = ao.get("text").and_then(Value::as_str).map(|s| text(s, PB_LIMITS.text)).filter(|s| !s.is_empty()) else {
                    continue;
                };
                if label_names(&s).iter().any(|n| !nm.contains(n)) {
                    continue;
                }
                q.text = Some(s);
            }
            if t == "show" && q.when.is_none() {
                continue;
            }
            out.acts.push(q);
        }
    }
    let mut tables: Vec<Table> = Vec::new();
    if let Some(list) = raw.get("tables").and_then(Value::as_array) {
        for tb in list.iter().take(PB_LIMITS.tables) {
            let Some(to) = tb.as_object() else { continue };
            let name = text(to.get("name").and_then(Value::as_str).unwrap_or(""), PB_LIMITS.label);
            if name.is_empty() || tables.iter().any(|x| x.name.to_lowercase() == name.to_lowercase()) {
                continue;
            }
            let raw_cols: Vec<String> = to
                .get("cols")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            let mut cols: Vec<String> = Vec::new();
            for c in &raw_cols {
                if nm.contains(c) && !cols.contains(c) {
                    cols.push(c.clone());
                }
            }
            cols.truncate(PB_LIMITS.cols);
            if cols.is_empty() {
                continue;
            }
            let mut rows: Vec<TableRow> = Vec::new();
            if let Some(rl) = to.get("rows").and_then(Value::as_array) {
                for r in rl.iter().take(PB_LIMITS.rows) {
                    let Some(ro) = r.as_object() else { continue };
                    let rn = text(ro.get("name").and_then(Value::as_str).unwrap_or(""), PB_LIMITS.label);
                    if rn.is_empty() || rows.iter().any(|x| x.name.to_lowercase() == rn.to_lowercase()) {
                        continue;
                    }
                    let Some(vals) = ro.get("vals").and_then(Value::as_array) else { continue };
                    let mut by_col: Vec<(String, Option<String>)> = Vec::new();
                    for (i, c) in raw_cols.iter().enumerate() {
                        if cols.contains(c) {
                            by_col.push((c.clone(), f(vals.get(i))));
                        }
                    }
                    if cols.iter().any(|c| by_col.iter().find(|(k, _)| k == c).is_none_or(|(_, v)| v.is_none())) {
                        continue;
                    }
                    let row_vals: Vec<String> =
                        cols.iter().map(|c| by_col.iter().find(|(k, _)| k == c).and_then(|(_, v)| v.clone()).unwrap_or_default()).collect();
                    rows.push(TableRow { name: rn, vals: row_vals });
                }
            }
            if !rows.is_empty() {
                tables.push(Table { name, cols, rows });
            }
        }
    }
    out.tables = tables;
    if let Some(list) = raw.get("grips").and_then(Value::as_array) {
        for g in list.iter().take(PB_LIMITS.grips) {
            let Some(go) = g.as_object() else { continue };
            let Some(t) = go.get("t").and_then(Value::as_str).filter(|t| GRIP_TYPES.contains(t)) else { continue };
            let (Some(x), Some(y)) = (f(go.get("x")), f(go.get("y"))) else { continue };
            let mut q = Grip { t: t.to_string(), name: None, param: None, table: None, vis: None, x, y, vals: Obj::new() };
            if let Some(n) = go.get("name").and_then(Value::as_str).map(|n| text(n, PB_LIMITS.label)).filter(|n| !n.is_empty()) {
                q.name = Some(n);
            }
            if t == "list" {
                if let Some(tb) = go.get("table").and_then(Value::as_str).filter(|tb| out.tables.iter().any(|x| x.name == *tb)) {
                    q.table = Some(tb.to_string());
                } else if let Some(v) = go.get("vis").and_then(Value::as_str).filter(|v| vis_names.iter().any(|x| x == v)) {
                    q.vis = Some(v.to_string());
                } else if let Some(p) = go.get("param").and_then(Value::as_str).filter(|p| nm.iter().any(|x| x == p)) {
                    q.param = Some(p.to_string());
                } else {
                    continue;
                }
            } else {
                let Some(p) = go.get("param").and_then(Value::as_str).filter(|p| nm.iter().any(|x| x == p)) else { continue };
                q.param = Some(p.to_string());
            }
            if t == "linear" {
                let ax = fin(go.get("ax")).unwrap_or(1.0);
                let ay = fin(go.get("ay")).unwrap_or(0.0);
                let l = js::hypot(ax, ay);
                if l <= 1e-9 {
                    continue;
                }
                q.vals.insert("ax".into(), Value::from(ax / l));
                q.vals.insert("ay".into(), Value::from(ay / l));
                if let Some(m) = fin(go.get("m")).filter(|m| *m != 0.0 && *m != 1.0) {
                    q.vals.insert("m".into(), Value::from(m));
                } else if let Some(m) = go.get("m").and_then(Value::as_str).filter(|m| formula_ok(m, Some(&nm))) {
                    q.vals.insert("m".into(), Value::String(js::trim(m).to_string()));
                }
            }
            if t == "angle" {
                let (Some(cx), Some(cy)) = (f(go.get("cx")), f(go.get("cy"))) else { continue };
                q.vals.insert("cx".into(), Value::String(cx));
                q.vals.insert("cy".into(), Value::String(cy));
                for k in ["a0", "s"] {
                    if let Some(v) = f(go.get(k)) {
                        q.vals.insert(k.to_string(), Value::String(v));
                    }
                }
            }
            out.grips.push(q);
        }
    }
    out
}

// -------------------------------------------------------------------------------------------------------- values

/// The values and errors of one parameter set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eval {
    pub values: Vec<(String, f64)>,
    pub errors: Vec<(String, String)>,
}
impl expr::Values for Eval {
    fn get(&self, name: &str) -> Option<f64> {
        Eval::value(self, name)
    }
}
impl Eval {
    pub fn value(&self, name: &str) -> Option<f64> {
        self.values.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
    }
    pub fn has(&self, name: &str) -> bool {
        self.values.iter().any(|(k, _)| k == name)
    }
    pub fn error(&self, name: &str) -> Option<&str> {
        self.errors.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub fn names(&self) -> Vec<String> {
        self.values.iter().map(|(k, _)| k.clone()).collect()
    }
}

/// `evalParams`: every parameter's value for one reference, and why a value does not fit.
pub fn eval_params(bp: &BlockParams, vals: Option<&RefBp>) -> Eval {
    let names: Vec<String> = bp.params.iter().map(|p| p.name.clone()).collect();
    let over: Vec<(String, String)> = vals
        .map(|r| r.vals.iter().filter_map(|(k, v)| v.as_str().filter(|s| expr::parses(s)).map(|s| (k.clone(), s.to_string()))).collect())
        .unwrap_or_default();
    let mut parsed: Vec<Option<Ast>> = Vec::new();
    let mut uses: Vec<Vec<String>> = Vec::new();
    let mut errors: Vec<(String, String)> = Vec::new();
    // `pset`: a reference's own value replaces that parameter's formula, and nothing else (untrusted text that does not
    // read is ignored, as `parse(vals[name]).ok` does)
    let srcs: Vec<&str> =
        bp.params.iter().map(|p| over.iter().find(|(k, _)| *k == p.name).map_or(p.expr.as_str(), |(_, s)| s.as_str())).collect();
    for (p, src) in bp.params.iter().zip(&srcs) {
        match expr::parse(src, Some(&names)) {
            Ok(r) => {
                parsed.push(Some(r.ast));
                uses.push(r.uses);
            }
            Err(e) => {
                parsed.push(None);
                uses.push(Vec::new());
                errors.push((p.name.clone(), e.message));
            }
        }
    }
    // dependency order (DFS); a cycle marks every variable on it
    let mut order: Vec<usize> = Vec::new();
    let mut state: Vec<u8> = vec![0; bp.params.len()];
    let mut stack: Vec<usize> = Vec::new();
    for i in 0..bp.params.len() {
        visit(i, &bp.params, &uses, &mut state, &mut stack, &mut order, &mut errors);
    }
    let mut values: Vec<(String, f64)> = Vec::new();
    for i in order {
        let Some(p) = bp.params.get(i) else { continue };
        if errors.iter().any(|(k, _)| *k == p.name) {
            continue;
        }
        let missing: Vec<String> =
            uses.get(i).map(|u| u.iter().filter(|d| !values.iter().any(|(k, _)| k == *d)).cloned().collect()).unwrap_or_default();
        if !missing.is_empty() {
            let msg = if missing.len() == 1 {
                format!("It uses {}, which has no value.", missing.join(", "))
            } else {
                format!("It uses {}, which have no value.", missing.join(", "))
            };
            errors.push((p.name.clone(), msg));
            continue;
        }
        if let Some(ast) = parsed.get(i).and_then(Option::as_ref) {
            match expr::evaluate(ast, &values) {
                Ok(v) => values.push((p.name.clone(), v)),
                Err(e) => errors.push((p.name.clone(), e.message)),
            }
        }
    }
    // a value that does not fit its kind
    for p in &bp.params {
        if let Some(v) = values.iter().find(|(k, _)| *k == p.name).map(|(_, v)| *v)
            && let Some(bad) = kind_problem(p.kind.as_deref(), v)
            && !errors.iter().any(|(k, _)| *k == p.name)
        {
            errors.push((p.name.clone(), bad));
        }
    }
    Eval { values, errors }
}

fn visit(
    i: usize,
    params: &[Param],
    uses: &[Vec<String>],
    state: &mut [u8],
    stack: &mut Vec<usize>,
    order: &mut Vec<usize>,
    errors: &mut Vec<(String, String)>,
) {
    match state.get(i).copied().unwrap_or(2) {
        2 => return,
        1 => {
            let at = stack.iter().position(|x| *x == i).unwrap_or(0);
            let looped: Vec<String> = stack.iter().skip(at).filter_map(|j| params.get(*j)).map(|p| p.name.clone()).collect();
            let list = looped.join(", ");
            let msg = if looped.len() == 1 { format!("{list} uses itself.") } else { format!("{list} use each other.") };
            for j in stack.iter().skip(at) {
                if let Some(p) = params.get(*j)
                    && !errors.iter().any(|(k, _)| *k == p.name)
                {
                    errors.push((p.name.clone(), msg.clone()));
                }
            }
            return;
        }
        _ => {}
    }
    if let Some(s) = state.get_mut(i) {
        *s = 1;
    }
    stack.push(i);
    if let Some(u) = uses.get(i) {
        for d in u {
            if let Some(j) = params.iter().position(|p| p.name == *d) {
                visit(j, params, uses, state, stack, order, errors);
            }
        }
    }
    stack.pop();
    if let Some(s) = state.get_mut(i) {
        *s = 2;
    }
    if !order.contains(&i) {
        order.push(i);
    }
}

/// Why a value does not fit a kind, or None (keys the UI translates: blockparams.err.*).
pub fn kind_problem(kind: Option<&str>, v: f64) -> Option<String> {
    match kind {
        Some("count") if !(v.fract() == 0.0 && v >= 0.0 && v.is_finite()) => Some("blockparams.err.count".into()),
        Some("yesno") if v != 0.0 && v != 1.0 => Some("blockparams.err.yesno".into()),
        Some("length") if v.abs() >= 1e12 || v.abs().is_nan() => Some("blockparams.err.range".into()),
        _ => None,
    }
}

// -------------------------------------------------------------------------------------------------------- visibility

/// The state one visibility parameter shows, and the reference's message when its formula has none.
pub fn state_of(vis: &Vis, ev: &Eval, chosen: Option<&Obj>) -> (String, Option<String>) {
    let fallback = || vis.def.clone().or_else(|| vis.states.first().map(|s| s.name.clone())).unwrap_or_default();
    if let Some(src) = &vis.expr {
        let names = ev.names();
        let parsed = match expr::parse(src, Some(&names)) {
            Ok(p) => p,
            Err(e) => return (fallback(), Some(e.message)),
        };
        let miss: Vec<String> = parsed.uses.iter().filter(|u| !ev.has(u)).cloned().collect();
        if !miss.is_empty() {
            return (fallback(), Some(format!("The formula uses {}, which has no value.", miss.join(", "))));
        }
        let n = match expr::evaluate(&parsed.ast, ev) {
            Ok(v) => v,
            Err(e) => return (fallback(), Some(e.message)),
        };
        if let Some(s) = vis.states.iter().find(|s| s.when.is_some_and(|w| (w - n).abs() < 1e-9)) {
            return (s.name.clone(), None);
        }
        if !vis.states.iter().any(|s| s.when.is_some()) {
            let r = js::round(n);
            if (n - r).abs() < 1e-9 {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let idx = (r as i64).saturating_sub(1).max(0) as usize;
                if let Some(s) = vis.states.get(idx) {
                    return (s.name.clone(), None);
                }
            }
        }
        return (fallback(), Some(format!("The formula gave {}, which is no state; the default shows.", expr::format_number(n))));
    }
    let pick = chosen
        .and_then(|c| c.get(&vis.name))
        .and_then(Value::as_str)
        .filter(|n| vis.states.iter().any(|s| s.name == *n))
        .map(str::to_string);
    (pick.or_else(|| vis.def.clone()).unwrap_or_else(fallback), None)
}

/// Everything a reference shows: values, errors, each visibility parameter's state, and the hidden object keys.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resolved {
    pub values: Vec<(String, f64)>,
    pub errors: Vec<(String, String)>,
    pub states: Vec<(String, String)>,
    pub hidden: Vec<i64>,
    pub problems: Vec<(String, String)>,
}
impl Resolved {
    pub fn value(&self, name: &str) -> Option<f64> {
        self.values.iter().find(|(k, _)| k == name).map(|(_, v)| *v)
    }
    pub fn state(&self, vis: &str) -> Option<&str> {
        self.states.iter().find(|(k, _)| k == vis).map(|(_, v)| v.as_str())
    }
    pub fn is_hidden(&self, key: i64) -> bool {
        self.hidden.contains(&key)
    }
}

/// `resolveBp`.
pub fn resolve_bp(bp: &BlockParams, reference: Option<&RefBp>) -> Resolved {
    let ev = eval_params(bp, reference);
    let mut states = Vec::new();
    let mut hidden: Vec<i64> = Vec::new();
    let mut problems = Vec::new();
    for v in &bp.vis {
        let (state, problem) = state_of(v, &ev, reference.map(|r| &r.vis));
        let show = v.state(&state).map(|s| s.show.clone()).unwrap_or_default();
        states.push((v.name.clone(), state));
        if let Some(p) = problem {
            problems.push((v.name.clone(), p));
        }
        for k in &v.objects {
            if !show.contains(k) && !hidden.contains(k) {
                hidden.push(*k);
            }
        }
    }
    Resolved { values: ev.values, errors: ev.errors, states, hidden, problems }
}

// -------------------------------------------------------------------------------------------------------- value sets

/// The nearest value a value set allows.
pub fn fit_value(p: &Param, v: f64) -> f64 {
    if !v.is_finite() {
        return v;
    }
    let mut v = v;
    if let Some(list) = &p.list
        && !list.is_empty()
    {
        let mut best = list.first().copied().unwrap_or(v);
        for x in list {
            if (x - v).abs() < (best - v).abs() {
                best = *x;
            }
        }
        return best;
    }
    if let Some(step) = p.step.filter(|s| *s > 0.0) {
        let o = p.min.unwrap_or(0.0);
        v = o + ((v - o) / step).round() * step;
        v = round_sig(v, 12);
    }
    if let Some(min) = p.min
        && v < min
    {
        v = min;
    }
    if let Some(max) = p.max
        && v > max
    {
        v = max;
        if let Some(step) = p.step.filter(|s| *s > 0.0) {
            let o = p.min.unwrap_or(0.0);
            let n = ((max - o) / step + 1e-9).floor();
            v = round_sig(o + n * step, 12);
        }
    }
    if p.kind.as_deref() == Some("count") {
        v = js::max(0.0, js::round(v));
    }
    if p.kind.as_deref() == Some("yesno") {
        v = if v != 0.0 { 1.0 } else { 0.0 };
    }
    v
}

fn round_sig(x: f64, _p: usize) -> f64 {
    // `Number(v.toPrecision(12))`: the reference's own rounding before a step snaps a value
    expr::format_number(x).parse::<f64>().unwrap_or(x)
}

/// Why a value is outside a value set, or None: 'min' | 'max' | 'step' | 'list'.
pub fn value_set_problem(p: &Param, v: f64) -> Option<&'static str> {
    if !v.is_finite() {
        return None;
    }
    let tol = 1e-9 * js::max(1.0, v.abs());
    if let Some(list) = &p.list
        && !list.is_empty()
    {
        return (!list.iter().any(|x| (x - v).abs() <= tol)).then_some("list");
    }
    if let Some(min) = p.min
        && v < min - tol
    {
        return Some("min");
    }
    if let Some(max) = p.max
        && v > max + tol
    {
        return Some("max");
    }
    if let Some(step) = p.step.filter(|s| *s > 0.0) {
        let o = p.min.unwrap_or(0.0);
        let q = (v - o) / step;
        if (q - q.round()).abs() > 1e-6 {
            return Some("step");
        }
    }
    None
}

/// A value set in words a message can carry: `300 – 2400, ± 50` | `6, 8, 10`.
pub fn value_set_text(p: &Param) -> String {
    if let Some(list) = &p.list
        && !list.is_empty()
    {
        return list.iter().map(|v| expr::format_number(*v)).collect::<Vec<_>>().join(", ");
    }
    let mut parts = Vec::new();
    if p.min.is_some() || p.max.is_some() {
        let lo = p.min.map_or_else(|| "…".to_string(), expr::format_number);
        let hi = p.max.map_or_else(|| "…".to_string(), expr::format_number);
        parts.push(format!("{lo} – {hi}"));
    }
    if let Some(step) = p.step {
        parts.push(format!("± {}", expr::format_number(step)));
    }
    parts.join(", ")
}

/// The same, written back for a field.
pub fn value_set_input(p: &Param) -> String {
    if let Some(list) = &p.list
        && !list.is_empty()
    {
        return list.iter().map(|v| expr::format_number(*v)).collect::<Vec<_>>().join(", ");
    }
    if p.min.is_none() && p.max.is_none() {
        return p.step.map_or_else(String::new, |s| format!("step {}", expr::format_number(s)));
    }
    let lo = p.min.map_or_else(String::new, expr::format_number);
    let hi = p.max.map_or_else(String::new, expr::format_number);
    let step = p.step.map_or_else(String::new, |s| format!(" step {}", expr::format_number(s)));
    format!("{lo}..{hi}{step}")
}

/// A value set as people type it → (min, max, step, list), Err when it does not read.
#[allow(clippy::result_unit_err)]
pub fn parse_value_set(src: &str) -> Result<Param, ()> {
    let s = js::trim(src);
    let mut out = Param { name: String::new(), expr: String::new(), kind: None, note: None, min: None, max: None, step: None, list: None };
    if s.is_empty() || matches!(s.to_lowercase().as_str(), "-" | "any" | "none") {
        return Ok(out);
    }
    let num = |x: &str| expr::literal(js::trim(x)).filter(|v| v.is_finite());
    // `step 5` (the reference's second pattern) comes before the range, which has no `..`
    if let Some(rest) = s.strip_prefix("step ").or_else(|| s.strip_prefix("step\t")) {
        let v = num(rest).ok_or(())?;
        if v <= 0.0 {
            return Err(());
        }
        out.step = Some(v);
        return Ok(out);
    }
    if let Some((range, step)) = split_step(s) {
        let (lo, hi) = range.split_once("..").ok_or(())?;
        for (k, x) in [("min", lo.trim()), ("max", hi.trim())] {
            if x.is_empty() {
                continue;
            }
            let v = num(x).ok_or(())?;
            if k == "min" { out.min = Some(v) } else { out.max = Some(v) }
        }
        if let Some(st) = step {
            let v = num(st).ok_or(())?;
            if v <= 0.0 {
                return Err(());
            }
            out.step = Some(v);
        }
        if let (Some(lo), Some(hi)) = (out.min, out.max)
            && hi < lo
        {
            return Err(());
        }
        return Ok(out);
    }
    let mut list = Vec::new();
    for x in s.split([',', ';']) {
        list.push(num(x).ok_or(())?);
    }
    if list.is_empty() {
        return Err(());
    }
    out.list = Some(list);
    Ok(out)
}

fn split_step(s: &str) -> Option<(&str, Option<&str>)> {
    let lower = s.to_lowercase();
    if let Some(i) = lower.find(" step ") {
        let step = s.get(i.saturating_add(6)..)?;
        return Some((s.get(..i)?, Some(step)));
    }
    if s.to_lowercase().starts_with("step ") {
        return Some(("", Some(s.get(5..)?)));
    }
    if s.contains("..") {
        return Some((s, None));
    }
    None
}

// -------------------------------------------------------------------------------------------------------- size tables

fn value_of(src: &str, values: &Eval) -> f64 {
    expr::compute(src, &values.values).map_or(f64::NAN, |(v, _)| v)
}

/// The row a set of values matches (every column equal), or None ("custom").
pub fn table_row<'a>(table: &'a Table, values: &Eval) -> Option<&'a TableRow> {
    table.rows.iter().find(|r| {
        table.cols.iter().enumerate().all(|(i, c)| {
            let want = r.vals.get(i).map_or(f64::NAN, |s| value_of(s, values));
            let have = values.value(c).unwrap_or(f64::NAN);
            want.is_finite() && have.is_finite() && (want - have).abs() <= 1e-9 * js::max(js::max(1.0, want.abs()), have.abs())
        })
    })
}

/// What choosing a row sets: (parameter, formula text) per column.
pub fn table_values(table: &Table, row: &str) -> Option<Vec<(String, String)>> {
    let r = table.rows.iter().find(|x| x.name == row)?;
    Some(table.cols.iter().enumerate().map(|(i, c)| (c.clone(), r.vals.get(i).cloned().unwrap_or_default())).collect())
}

/// The row a reference shows now (its name), or None when its values match no row.
pub fn ref_table_row(bp: &BlockParams, reference: Option<&RefBp>, table: &str) -> Option<String> {
    let tb = bp.tables.iter().find(|t| t.name == table)?;
    let ev = eval_params(bp, reference);
    table_row(tb, &ev).map(|r| r.name.clone())
}

/// Choose a size table's row for a reference: every column's parameter takes the row's value.
pub fn ref_set_table(reference: Option<&RefBp>, bp: &BlockParams, table: &str, row: &str) -> Edit<Option<RefBp>> {
    let Some(tb) = bp.tables.iter().find(|t| t.name == table) else { return Edit::fail("blockparams.err.notable") };
    let Some(vals) = table_values(tb, row) else { return Edit::fail("blockparams.err.notable") };
    let mut cur = reference.cloned();
    for (name, src) in vals {
        let r = ref_set_value(cur.as_ref(), bp, &name, &src);
        if !r.ok {
            return r;
        }
        cur = r.value.unwrap_or(None);
    }
    Edit::good(cur)
}

// -------------------------------------------------------------------------------------------------------- a reference

/// The answer of an edit: `ok`, or why not (an error key/message, and what uses it when one does).
#[derive(Clone, Debug, PartialEq)]
pub struct Edit<T> {
    pub ok: bool,
    pub error: Option<String>,
    pub by: Vec<String>,
    pub value: Option<T>,
    pub n: usize,
}
impl<T> Edit<T> {
    fn good(value: T) -> Self {
        Edit { ok: true, error: None, by: Vec::new(), value: Some(value), n: 0 }
    }
    fn fail(error: &str) -> Self {
        Edit { ok: false, error: Some(error.to_string()), by: Vec::new(), value: None, n: 0 }
    }
}
fn tidy_ref(r: RefBp) -> Option<RefBp> {
    (!r.is_empty()).then_some(r)
}

/// Set a reference's own value of a parameter (`expr` text; empty = the definition's).
pub fn ref_set_value(reference: Option<&RefBp>, bp: &BlockParams, name: &str, expr_src: &str) -> Edit<Option<RefBp>> {
    let Some(def) = bp.params.iter().find(|p| p.name == name) else { return Edit::fail("blockparams.err.noparam") };
    let mut out = reference.cloned().unwrap_or_default();
    let e = js::trim(expr_src);
    if e.is_empty() || e == def.expr {
        out.vals.remove(name);
    } else {
        let names: Vec<String> = bp.params.iter().map(|p| p.name.clone()).collect();
        match expr::parse(e, Some(&names)) {
            Ok(_) => {
                out.vals.insert(name.to_string(), Value::String(e.to_string()));
            }
            Err(err) => return Edit::fail(&err.message),
        }
    }
    let ev = eval_params(bp, Some(&out));
    if let Some(why) = ev.error(name) {
        return Edit::fail(why);
    }
    if let Some(v) = ev.value(name)
        && let Some(why) = value_set_problem(def, v)
    {
        return Edit::fail(&format!("blockparams.err.set.{why}:{}", value_set_text(def)));
    }
    Edit::good(tidy_ref(out))
}

/// Set which state a reference shows for a visibility parameter.
pub fn ref_set_state(reference: Option<&RefBp>, bp: &BlockParams, vis_name: &str, state: &str) -> Edit<Option<RefBp>> {
    let Some(v) = bp.vis.iter().find(|v| v.name == vis_name) else { return Edit::fail("blockparams.err.nostate0") };
    if !v.states.iter().any(|s| s.name == state) {
        return Edit::fail("blockparams.err.nostate0");
    }
    let mut out = reference.cloned().unwrap_or_default();
    let default = v.def.clone().or_else(|| v.states.first().map(|s| s.name.clone())).unwrap_or_default();
    if state == default {
        out.vis.remove(vis_name);
    } else {
        out.vis.insert(vis_name.to_string(), Value::String(state.to_string()));
    }
    Edit::good(tidy_ref(out))
}

/// A reference's value of a parameter as plain text for a field: its own formula, else the definition's.
pub fn ref_value_text<'a>(bp: &'a BlockParams, reference: Option<&'a RefBp>, name: &str) -> &'a str {
    reference
        .and_then(|r| r.vals.get(name))
        .and_then(Value::as_str)
        .or_else(|| bp.params.iter().find(|p| p.name == name).map(|p| p.expr.as_str()))
        .unwrap_or("")
}

// -------------------------------------------------------------------------------------------------------- editing

/// Add or change a parameter. → ok, or the reference's error (`error`).
pub fn set_param(bp: &mut BlockParams, name: &str, expr_src: &str, kind: Option<&str>) -> Edit<()> {
    if let Some(k) = kind
        && !KINDS.contains(&k)
    {
        return Edit::fail("blockparams.err.kind");
    }
    let at = bp.params.iter().position(|p| p.name == name);
    if name_problem(name, &bp.params, at).is_some() {
        return Edit::fail("blockparams.err.name");
    }
    // `setVar`: the formula may name every other parameter and itself
    let mut names: Vec<String> = bp.params.iter().filter(|p| p.name != name).map(|p| p.name.clone()).collect();
    names.push(name.to_string());
    let e = js::trim(expr_src);
    if e.is_empty() {
        return Edit::fail("expr.value_missing_before");
    }
    match expr::parse(e, Some(&names)) {
        Ok(_) => {}
        Err(err) => return Edit::fail(&err.message),
    }
    let mut q = Param { name: name.to_string(), expr: e.to_string(), kind: None, note: None, min: None, max: None, step: None, list: None };
    if let Some(old) = at.and_then(|i| bp.params.get(i)) {
        q.min = old.min;
        q.max = old.max;
        q.step = old.step;
        q.list = old.list.clone();
        q.note = old.note.clone();
    }
    if let Some(k) = kind.filter(|k| *k != "number") {
        q.kind = Some(k.to_string());
    }
    let trial = q;
    if let Some(i) = at {
        if let Some(slot) = bp.params.get_mut(i) {
            *slot = trial;
        }
    } else {
        bp.params.push(trial);
    }
    let ev = eval_params(bp, None);
    if let Some(why) = ev.error(name) {
        return Edit::fail(why);
    }
    Edit::good(())
}

/// Remove a parameter; refused while another parameter or a visibility formula uses it.
pub fn remove_param(bp: &mut BlockParams, name: &str) -> Edit<()> {
    let used_vis: Vec<String> = bp
        .vis
        .iter()
        .filter(|v| v.expr.as_ref().is_some_and(|e| expr::parse(e, None).is_ok_and(|r| r.uses.iter().any(|u| u == name))))
        .map(|v| v.name.clone())
        .collect();
    if !used_vis.is_empty() {
        return Edit { ok: false, error: Some("blockparams.err.usedby".into()), by: used_vis, value: None, n: 0 };
    }
    if dyn_uses(bp).iter().any(|u| u == name) {
        return Edit::fail("blockparams.err.usedbydyn");
    }
    let used_params: Vec<String> = bp
        .params
        .iter()
        .filter(|p| p.name != name && expr::parse(&p.expr, None).is_ok_and(|r| r.uses.iter().any(|u| u == name)))
        .map(|p| p.name.clone())
        .collect();
    if !used_params.is_empty() {
        return Edit { ok: false, error: Some("param.is_used_by".into()), by: used_params, value: None, n: 0 };
    }
    let before = bp.params.len();
    bp.params.retain(|p| p.name != name);
    if bp.params.len() == before {
        return Edit::fail("blockparams.err.noparam");
    }
    Edit::good(())
}

/// Where a parameter is used: other parameters and visibility formulas.
pub fn param_uses(bp: &BlockParams, name: &str) -> (Vec<String>, Vec<String>) {
    let params = bp
        .params
        .iter()
        .filter(|p| p.name != name && expr::parse(&p.expr, None).is_ok_and(|r| r.uses.iter().any(|u| u == name)))
        .map(|p| p.name.clone())
        .collect();
    let vis = bp
        .vis
        .iter()
        .filter(|v| v.expr.as_ref().is_some_and(|e| expr::parse(e, None).is_ok_and(|r| r.uses.iter().any(|u| u == name))))
        .map(|v| v.name.clone())
        .collect();
    (params, vis)
}

/// Everything the parametric lists name directly (used to refuse removing a parameter they work with).
pub fn dyn_uses(bp: &BlockParams) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        if !out.iter().any(|x| x == n) {
            out.push(n.to_string());
        }
    };
    for g in &bp.grips {
        if let Some(p) = &g.param {
            add(p);
        }
        for k in ["x", "y", "cx", "cy", "a0", "s"] {
            if let Some(s) = g.vals.get(k).and_then(Value::as_str)
                && let Ok(r) = expr::parse(s, None)
            {
                for n in r.uses {
                    add(&n);
                }
            }
        }
        if let Some(s) = g.vals.get("m").and_then(Value::as_str)
            && let Ok(r) = expr::parse(s, None)
        {
            for n in r.uses {
                add(&n);
            }
        }
    }
    for tb in &bp.tables {
        for c in &tb.cols {
            add(c);
        }
        for r in &tb.rows {
            for v in &r.vals {
                if let Ok(p) = expr::parse(v, None) {
                    for n in p.uses {
                        add(&n);
                    }
                }
            }
        }
    }
    out
}

/// A new visibility parameter with its first state.
pub fn add_vis(bp: &mut BlockParams, name: &str, first: &str) -> Edit<()> {
    let n = text(name, LIMITS.label);
    if n.is_empty() {
        return Edit::fail("blockparams.err.name");
    }
    if bp.vis.len() >= LIMITS.vis {
        return Edit::fail("blockparams.err.limit");
    }
    if bp.vis.iter().any(|v| v.name.to_lowercase() == n.to_lowercase()) {
        return Edit::fail("blockparams.err.dupvis");
    }
    let sn = {
        let s = text(first, LIMITS.label);
        if s.is_empty() { "State 1".to_string() } else { s }
    };
    bp.vis.push(Vis {
        name: n,
        objects: Vec::new(),
        states: vec![VisState { name: sn, show: Vec::new(), when: None }],
        expr: None,
        def: None,
    });
    Edit::good(())
}
/// Remove a visibility parameter.
pub fn remove_vis(bp: &mut BlockParams, name: &str) -> Edit<()> {
    let before = bp.vis.len();
    bp.vis.retain(|v| v.name != name);
    if bp.vis.len() == before { Edit::fail("blockparams.err.novis") } else { Edit::good(()) }
}
/// Rename a visibility parameter.
pub fn rename_vis(bp: &mut BlockParams, from: &str, to: &str) -> Edit<()> {
    let n = text(to, LIMITS.label);
    if n.is_empty() {
        return Edit::fail("blockparams.err.name");
    }
    let Some(i) = bp.vis.iter().position(|v| v.name == from) else { return Edit::fail("blockparams.err.novis") };
    if bp.vis.iter().enumerate().any(|(j, v)| j != i && v.name.to_lowercase() == n.to_lowercase()) {
        return Edit::fail("blockparams.err.dupvis");
    }
    if let Some(v) = bp.vis.get_mut(i) {
        v.name = n;
    }
    Edit::good(())
}
/// Set (or with "" clear) the formula of a visibility parameter.
pub fn set_vis_expr(bp: &mut BlockParams, name: &str, expr_src: &str) -> Edit<()> {
    let Some(i) = bp.vis.iter().position(|v| v.name == name) else { return Edit::fail("blockparams.err.novis") };
    let e = js::trim(expr_src);
    if e.is_empty() {
        if let Some(v) = bp.vis.get_mut(i) {
            v.expr = None;
        }
        return Edit::good(());
    }
    if e.encode_utf16().count() > LIMITS.expr {
        return Edit::fail("blockparams.err.long");
    }
    let names: Vec<String> = bp.params.iter().map(|p| p.name.clone()).collect();
    match expr::parse(e, Some(&names)) {
        Ok(_) => {}
        Err(err) => return Edit::fail(&err.message),
    }
    if let Some(v) = bp.vis.get_mut(i) {
        v.expr = Some(e.to_string());
    }
    Edit::good(())
}
/// Set the default state of a visibility parameter.
pub fn set_vis_default(bp: &mut BlockParams, name: &str, state: &str) -> Edit<()> {
    let Some(v) = bp.vis.iter_mut().find(|v| v.name == name) else { return Edit::fail("blockparams.err.nostate0") };
    if !v.states.iter().any(|s| s.name == state) {
        return Edit::fail("blockparams.err.nostate0");
    }
    v.def = Some(state.to_string());
    Edit::good(())
}
/// How a new state is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StateFill {
    None,
    All,
    Copy,
}
/// Add a state, optionally copying another.
pub fn add_state(bp: &mut BlockParams, vis_name: &str, name: &str, how: StateFill, from: Option<&str>, when: Option<f64>) -> Edit<()> {
    let Some(i) = bp.vis.iter().position(|v| v.name == vis_name) else { return Edit::fail("blockparams.err.novis") };
    let n = text(name, LIMITS.label);
    if n.is_empty() {
        return Edit::fail("blockparams.err.name");
    }
    let Some(v) = bp.vis.get_mut(i) else { return Edit::fail("blockparams.err.novis") };
    if v.states.len() >= LIMITS.states {
        return Edit::fail("blockparams.err.limit");
    }
    if v.states.iter().any(|s| s.name.to_lowercase() == n.to_lowercase()) {
        return Edit::fail("blockparams.err.dupstate");
    }
    let show = match how {
        StateFill::All => v.objects.clone(),
        StateFill::Copy => from.and_then(|f| v.states.iter().find(|s| s.name == f)).map(|s| s.show.clone()).unwrap_or_default(),
        StateFill::None => Vec::new(),
    };
    v.states.push(VisState { name: n, show, when });
    Edit::good(())
}
/// Rename a state (the default follows it).
pub fn rename_state(bp: &mut BlockParams, vis_name: &str, from: &str, to: &str) -> Edit<()> {
    let n = text(to, LIMITS.label);
    if n.is_empty() {
        return Edit::fail("blockparams.err.name");
    }
    let Some(v) = bp.vis.iter_mut().find(|v| v.name == vis_name) else { return Edit::fail("blockparams.err.nostate0") };
    let Some(i) = v.states.iter().position(|s| s.name == from) else { return Edit::fail("blockparams.err.nostate0") };
    if v.states.iter().enumerate().any(|(j, s)| j != i && s.name.to_lowercase() == n.to_lowercase()) {
        return Edit::fail("blockparams.err.dupstate");
    }
    if let Some(s) = v.states.get_mut(i) {
        s.name = n.clone();
    }
    if v.def.as_deref() == Some(from) {
        v.def = Some(n);
    }
    Edit::good(())
}
/// Delete a state (the last one stays).
pub fn remove_state(bp: &mut BlockParams, vis_name: &str, name: &str) -> Edit<()> {
    let Some(v) = bp.vis.iter_mut().find(|v| v.name == vis_name) else { return Edit::fail("blockparams.err.nostate0") };
    let Some(i) = v.states.iter().position(|s| s.name == name) else { return Edit::fail("blockparams.err.nostate0") };
    if v.states.len() < 2 {
        return Edit::fail("blockparams.err.laststate");
    }
    v.states.remove(i);
    if v.def.as_deref() == Some(name) {
        v.def = None;
    }
    Edit::good(())
}
/// Set (or clear) the formula value that shows a state.
pub fn set_state_when(bp: &mut BlockParams, vis_name: &str, name: &str, when: Option<f64>) -> Edit<()> {
    let Some(v) = bp.vis.iter_mut().find(|v| v.name == vis_name) else { return Edit::fail("blockparams.err.nostate0") };
    let Some(s) = v.states.iter_mut().find(|s| s.name == name) else { return Edit::fail("blockparams.err.nostate0") };
    s.when = when.filter(|w| w.is_finite());
    Edit::good(())
}

/// Put objects under a visibility parameter in one state.
pub fn assign_objects(bp: &mut BlockParams, vis_name: &str, state: &str, keys: &[i64], show: bool) -> Edit<()> {
    let Some(v) = bp.vis.iter_mut().find(|v| v.name == vis_name) else { return Edit::fail("blockparams.err.nostate0") };
    let Some(si) = v.states.iter().position(|s| s.name == state) else { return Edit::fail("blockparams.err.nostate0") };
    let ks: Vec<i64> = keys.iter().copied().filter(|k| key_ok(*k)).collect();
    if v.objects.len().saturating_add(ks.len()) > LIMITS.objects {
        return Edit::fail("blockparams.err.limit");
    }
    for k in &ks {
        if !v.objects.contains(k) {
            v.objects.push(*k);
        }
    }
    if let Some(st) = v.states.get_mut(si) {
        for k in &ks {
            if show {
                if !st.show.contains(k) {
                    st.show.push(*k);
                }
            } else {
                st.show.retain(|x| x != k);
            }
        }
    }
    Edit { ok: true, error: None, by: Vec::new(), value: None, n: ks.len() }
}
/// Take objects out of a visibility parameter altogether.
pub fn release_objects(bp: &mut BlockParams, vis_name: &str, keys: &[i64]) -> Edit<()> {
    let Some(v) = bp.vis.iter_mut().find(|v| v.name == vis_name) else { return Edit::fail("blockparams.err.novis") };
    v.objects.retain(|k| !keys.contains(k));
    for s in &mut v.states {
        s.show.retain(|k| !keys.contains(k));
    }
    Edit::good(())
}
/// Drop keys no object of the block carries any more.
pub fn prune_bp(bp: &mut BlockParams, entities: &[Entity]) {
    let have: Vec<i64> = entities.iter().filter_map(bpk).collect();
    for v in &mut bp.vis {
        v.objects.retain(|k| have.contains(k));
        for s in &mut v.states {
            s.show.retain(|k| have.contains(k));
        }
    }
}
/// The next free `bpk`.
pub fn next_key(entities: &[Entity], bp: Option<&BlockParams>) -> i64 {
    let mut m = 0i64;
    for e in entities {
        if let Some(k) = bpk(e) {
            m = m.max(k.saturating_add(1));
        }
    }
    if let Some(bp) = bp {
        for v in &bp.vis {
            for k in &v.objects {
                m = m.max(k.saturating_add(1));
            }
        }
    }
    m
}
/// An object's `bpk` (an integer key a visibility parameter uses).
pub fn bpk(e: &Entity) -> Option<i64> {
    e.extra.get("bpk").and_then(is_key)
}

/// A definition's parametric lists as their raw JSON (for the editing checks).
fn dyn_obj(bp: &BlockParams) -> Obj {
    let mut o = Obj::new();
    if !bp.acts.is_empty() {
        o.insert("acts".into(), Value::Array(bp.acts.iter().map(act_to_value).collect()));
    }
    if !bp.grips.is_empty() {
        o.insert("grips".into(), Value::Array(bp.grips.iter().map(grip_to_value).collect()));
    }
    if !bp.tables.is_empty() {
        o.insert("tables".into(), Value::Array(bp.tables.iter().map(table_to_value).collect()));
    }
    if let Some(k) = bp.k {
        o.insert("k".into(), crate::entity::num(k));
    }
    o
}

/// Replace one of the parametric lists ('acts' | 'grips' | 'tables') with `list`; refused (nothing kept) when any entry
/// is not sound, or when a grip's table or a table's column no longer exists.
pub fn set_dyn_list(bp: &mut BlockParams, which: &str, list: Vec<Value>) -> Edit<()> {
    if !matches!(which, "acts" | "grips" | "tables") {
        return Edit::fail("blockparams.err.dyn");
    }
    let mut raw = dyn_obj(bp);
    raw.insert(which.to_string(), Value::Array(list.clone()));
    let names: Vec<String> = bp.params.iter().map(|p| p.name.clone()).collect();
    let vis_names: Vec<String> = bp.vis.iter().map(|v| v.name.clone()).collect();
    let c = clean_dyn(&raw, &names, &vis_names);
    let kept = match which {
        "acts" => c.acts.len(),
        "grips" => c.grips.len(),
        _ => c.tables.len(),
    };
    if kept != list.len() {
        return Edit::fail(&format!("blockparams.err.dyn.{which}"));
    }
    bp.acts = c.acts;
    bp.grips = c.grips;
    bp.tables = c.tables;
    Edit::good(())
}
/// Add an action.
pub fn add_act(bp: &mut BlockParams, act: Value) -> Edit<()> {
    let mut list: Vec<Value> = bp.acts.iter().map(act_to_value).collect();
    list.push(act);
    set_dyn_list(bp, "acts", list)
}
/// Remove an action by its place in the list.
pub fn remove_act(bp: &mut BlockParams, i: usize) -> Edit<()> {
    if i >= bp.acts.len() {
        return Edit::fail("blockparams.err.dyn");
    }
    let list: Vec<Value> = bp.acts.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, a)| act_to_value(a)).collect();
    set_dyn_list(bp, "acts", list)
}
/// Add a grip.
pub fn add_grip(bp: &mut BlockParams, grip: Value) -> Edit<()> {
    let mut list: Vec<Value> = bp.grips.iter().map(grip_to_value).collect();
    list.push(grip);
    set_dyn_list(bp, "grips", list)
}
/// Remove a grip by its place in the list.
pub fn remove_grip(bp: &mut BlockParams, i: usize) -> Edit<()> {
    if i >= bp.grips.len() {
        return Edit::fail("blockparams.err.dyn");
    }
    let list: Vec<Value> = bp.grips.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, g)| grip_to_value(g)).collect();
    set_dyn_list(bp, "grips", list)
}
/// Add a size table, or replace the one of that name.
pub fn set_table(bp: &mut BlockParams, table: Value) -> Edit<()> {
    let name = text(table.get("name").and_then(Value::as_str).unwrap_or(""), LIMITS.label);
    if name.is_empty() {
        return Edit::fail("blockparams.err.name");
    }
    let mut list: Vec<Value> = bp.tables.iter().filter(|t| t.name.to_lowercase() != name.to_lowercase()).map(table_to_value).collect();
    let mut q = table;
    if let Some(o) = q.as_object_mut() {
        o.insert("name".into(), Value::String(name));
    }
    list.push(q);
    set_dyn_list(bp, "tables", list)
}
/// Remove a size table (and with it the grips that list its rows).
pub fn remove_table(bp: &mut BlockParams, name: &str) -> Edit<()> {
    if !bp.tables.iter().any(|t| t.name == name) {
        return Edit::fail("blockparams.err.notable");
    }
    let list: Vec<Value> = bp.tables.iter().filter(|t| t.name != name).map(table_to_value).collect();
    set_dyn_list(bp, "tables", list)
}

/// Set (or with `{}` clear) the values a parameter may take. The definition's own value must fit.
pub fn set_value_set(bp: &mut BlockParams, name: &str, set: &Param) -> Edit<()> {
    let Some(i) = bp.params.iter().position(|p| p.name == name) else { return Edit::fail("blockparams.err.noparam") };
    let Some(mut trial) = bp.params.get(i).cloned() else { return Edit::fail("blockparams.err.noparam") };
    trial.min = set.min;
    trial.max = set.max;
    trial.step = set.step;
    trial.list = set.list.clone();
    let ev = eval_params(bp, None);
    if let Some(v) = ev.value(name)
        && let Some(why) = value_set_problem(&trial, v)
    {
        return Edit::fail(&format!("blockparams.err.set.{why}:{}", value_set_text(&trial)));
    }
    if let Some(slot) = bp.params.get_mut(i) {
        *slot = trial;
    }
    Edit::good(())
}

/// One action, grip or table in a line of plain text.
pub fn describe_dyn(which: &str, act: Option<&Act>, grip: Option<&Grip>, table: Option<&Table>) -> String {
    match which {
        "tables" => match table {
            Some(t) => {
                format!("{}: {} ({})", t.name, t.cols.join(", "), t.rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>().join(", "))
            }
            None => String::new(),
        },
        "grips" => match grip {
            Some(g) => {
                let what = g.param.as_deref().or(g.table.as_deref()).or(g.vis.as_deref()).unwrap_or("");
                format!("{} {} @ {}, {}", g.t, what, formula_text(g.vals.get("x")), formula_text(g.vals.get("y")))
            }
            None => String::new(),
        },
        _ => match act {
            Some(a) => {
                let mut rest: Vec<String> = Vec::new();
                for (k, v) in &a.vals {
                    rest.push(format!("{k} = {}", formula_text(Some(v))));
                }
                if let Some(f) = &a.f {
                    for (k, v) in f {
                        rest.push(format!("{k} = {}", formula_text(Some(v))));
                    }
                }
                let n = if a.t == "set" || a.t == "label" { Some(1) } else { a.keys.as_ref().map(Vec::len) };
                format!("{}{}: {}", a.t, n.map_or_else(String::new, |n| format!(" [{n}]")), rest.join("; "))
            }
            None => String::new(),
        },
    }
}
fn formula_text(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(v) => js::to_js_string(v),
        None => String::new(),
    }
}

// -------------------------------------------------------------------------------------------------------- the file side

/// The reference's block name.
pub const BPARAMS_BLOCK: &str = "CADCRAFT_BPARAMS";
/// Is this the parameters block?
pub fn is_bparams_block(name: &str) -> bool {
    name.to_ascii_uppercase() == BPARAMS_BLOCK
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-6 * js::max(js::max(1.0, a.abs()), b.abs())
}

/// `bparamsPayload(doc)`: the payload text, or None when no block has parameters.
pub fn payload_text(doc: &Doc) -> Option<String> {
    let mut blocks: Vec<Value> = Vec::new();
    let mut with: Vec<String> = Vec::new();
    for b in doc.blocks.values() {
        let Some(bp) = b.bp.as_ref().filter(|_| takes_bp(b)) else { continue };
        if !has_bp(Some(bp)) {
            continue;
        }
        let keys = b.entities.iter().enumerate().filter_map(|(i, e)| bpk(e).map(|k| (i, k, e.typ().to_string()))).collect::<Vec<_>>();
        let mut bo = Obj::new();
        bo.insert("name".into(), Value::String(b.name.clone()));
        // clean_bp's shape is the reference's; a definition came from it, so to_value of the model is used
        bo.insert("bp".into(), crate::blockparams::to_value(bp));
        let ka: Vec<Value> = keys
            .iter()
            .map(|(i, k, t)| {
                Value::Array(vec![Value::from(u64::try_from(*i).unwrap_or(u64::MAX)), Value::from(*k), Value::String(t.clone())])
            })
            .collect();
        bo.insert("keys".into(), Value::Array(ka));
        blocks.push(Value::Object(bo));
        with.push(b.name.clone());
    }
    if blocks.is_empty() {
        return None;
    }
    let mut refs: Vec<Value> = Vec::new();
    let spaces: Vec<(String, Vec<&Entity>)> = {
        let mut v: Vec<(String, Vec<&Entity>)> = vec![(String::new(), doc.space_entities(crate::doc::MODEL).collect())];
        for l in &doc.layouts {
            v.push((l.name.clone(), doc.space_entities(l.space).collect()));
        }
        v
    };
    for (sp, list) in spaces {
        let mut seen: Vec<(String, u32)> = Vec::new();
        for e in list {
            let Geo::Insert(i) = &e.geo else { continue };
            if !with.contains(&i.block) {
                continue;
            }
            let idx = match seen.iter_mut().find(|(b, _)| *b == i.block) {
                Some((_, n)) => {
                    *n = n.saturating_add(1);
                    n.saturating_sub(1)
                }
                None => {
                    seen.push((i.block.clone(), 1));
                    0
                }
            };
            if let Some(bp) = i.bp.as_ref()
                && refs.len() < 200_000
            {
                let mut ro = Obj::new();
                ro.insert("sp".into(), Value::String(sp.clone()));
                ro.insert("block".into(), Value::String(i.block.clone()));
                ro.insert("i".into(), Value::from(u64::from(idx)));
                ro.insert("x".into(), Value::from(i.x));
                ro.insert("y".into(), Value::from(i.y));
                ro.insert("bp".into(), ref_value(bp));
                refs.push(Value::Object(ro));
            }
        }
    }
    let mut o = Obj::new();
    o.insert("format".into(), Value::String("cadcraft-bparams".into()));
    o.insert("version".into(), Value::from(1u64));
    o.insert("blocks".into(), Value::Array(blocks));
    o.insert("refs".into(), Value::Array(refs));
    let text = serde_json::to_string(&Value::Object(o)).ok()?;
    // ASCII only, as the reference writes it, so a DXF and a DWG carry the same bytes
    let mut ascii = String::with_capacity(text.len());
    for ch in text.chars() {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let c = ch as u32;
        if (0x20..=0x7e).contains(&c) {
            ascii.push(ch);
        } else {
            use core::fmt::Write as _;
            let _ = write!(ascii, "\\u{c:04x}");
        }
    }
    Some(ascii)
}

/// How much of a payload was put back, and how much no longer lined up with the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub blocks: usize,
    pub keys: usize,
    pub refs: usize,
    pub dropped: usize,
}

/// `applyBparams`: put the definitions, their objects' keys and the references' values back (untrusted data).
pub fn apply_payload(doc: &mut Doc, data: &Value) -> Applied {
    let mut out = Applied::default();
    let Some(o) = data.as_object() else { return out };
    let Some(list) = o.get("blocks").and_then(Value::as_array) else { return out };
    // a DXF R12 file holds block names in capitals: a name not found as written is looked up without regard to case
    let mut upper: Vec<(String, Option<String>)> = Vec::new();
    for n in doc.blocks.keys() {
        let u = n.to_uppercase();
        if let Some(slot) = upper.iter_mut().find(|(k, _)| *k == u) {
            *slot = (u, None);
        } else {
            upper.push((u, Some(n.clone())));
        }
    }
    let mut done: Vec<(String, BlockParams)> = Vec::new();
    let mut real: Vec<(String, String)> = Vec::new();
    for rb in list {
        let Some(ro) = rb.as_object() else {
            out.dropped = out.dropped.saturating_add(1);
            continue;
        };
        let name = ro.get("name").and_then(Value::as_str).unwrap_or("");
        let found = doc.blocks.get(name).map(|b| b.name.clone()).or_else(|| {
            let u = name.to_uppercase();
            upper.iter().find(|(k, v)| *k == u && v.is_some()).and_then(|(_, v)| v.clone())
        });
        let bp = found.as_deref().and_then(|n| doc.blocks.get(n)).filter(|b| takes_bp(b)).and_then(|_| ro.get("bp")).and_then(clean_bp);
        let Some(bp) = bp else {
            out.dropped = out.dropped.saturating_add(1);
            continue;
        };
        let Some(real_name) = found else { continue };
        if let Some(b) = doc.blocks.get_mut(&real_name) {
            b.bp = Some(bp.clone());
        }
        out.blocks = out.blocks.saturating_add(1);
        if let Some(ks) = ro.get("keys").and_then(Value::as_array)
            && let Some(b) = doc.blocks.get_mut(&real_name)
        {
            for k in ks {
                let Some(a) = k.as_array() else {
                    out.dropped = out.dropped.saturating_add(1);
                    continue;
                };
                let i = a.first().and_then(Value::as_u64).and_then(|u| usize::try_from(u).ok());
                let key = a.get(1).and_then(is_key);
                let ty = a.get(2).and_then(Value::as_str).unwrap_or("");
                match (i, key, b.entities.get_mut(i.unwrap_or(usize::MAX))) {
                    (Some(ix), Some(k), Some(e)) if e.typ() == ty => {
                        e.extra.insert("bpk".into(), Value::from(k));
                        out.keys = out.keys.saturating_add(1);
                        let _ = ix;
                    }
                    _ => out.dropped = out.dropped.saturating_add(1),
                }
            }
        }
        done.push((real_name.clone(), bp));
        real.push((name.to_string(), real_name));
    }
    // the spaces' inserts, by space name and place among that block's references
    let spaces: Vec<(String, crate::doc::SpaceId)> = {
        let mut v = vec![(String::new(), crate::doc::MODEL)];
        for l in &doc.layouts {
            v.push((l.name.clone(), l.space));
        }
        v
    };
    if let Some(rs) = o.get("refs").and_then(Value::as_array) {
        for r in rs.iter().take(200_000) {
            let Some(ro) = r.as_object() else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let block = ro.get("block").and_then(Value::as_str).unwrap_or("");
            let sp = ro.get("sp").and_then(Value::as_str).unwrap_or("");
            let Some((_, bp)) = done.iter().find(|(n, _)| n == block) else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let Some((_, space)) = spaces.iter().find(|(n, _)| n == sp) else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let Some(idx) = ro.get("i").and_then(Value::as_u64).and_then(|u| usize::try_from(u).ok()) else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let real_name = real.iter().find(|(n, _)| n == block).map(|(_, r)| r.clone()).unwrap_or_else(|| block.to_string());
            let ids: Vec<u64> = doc
                .space_entities(*space)
                .filter(|e| matches!(&e.geo, Geo::Insert(i) if i.block == real_name))
                .filter_map(|e| e.id)
                .collect();
            let Some(id) = ids.get(idx).copied() else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let Some(x) = ro.get("x").and_then(Value::as_f64) else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let Some(y) = ro.get("y").and_then(Value::as_f64) else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let Some(ent) = doc.get(id).cloned() else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let Geo::Insert(ins) = &ent.geo else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            if !near(ins.x, x) || !near(ins.y, y) {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            }
            let refb = ro.get("bp").and_then(|v| clean_ref(v, Some(bp)));
            let Some(refb) = refb else {
                out.dropped = out.dropped.saturating_add(1);
                continue;
            };
            let mut next = ent.clone();
            if let Geo::Insert(i) = &mut next.geo {
                i.bp = Some(refb);
            }
            match doc.change("BPARAMS", |d| d.update_in(id, next, *space)) {
                Ok(Some(_)) => out.refs = out.refs.saturating_add(1),
                _ => out.dropped = out.dropped.saturating_add(1),
            }
        }
    }
    out
}

/// A reference's own values as JSON (`insert.bp`).
pub fn ref_value(r: &RefBp) -> Value {
    Value::Object(ref_obj(r))
}

/// A reference's own values as an object (for an entity's JSON).
pub fn ref_obj(r: &RefBp) -> Obj {
    let mut o = Obj::new();
    if !r.vals.is_empty() {
        o.insert("vals".into(), Value::Object(r.vals.clone()));
    }
    if !r.vis.is_empty() {
        o.insert("vis".into(), Value::Object(r.vis.clone()));
    }
    o
}

/// The model's own JSON shape (a definition for the file payload and `Block::to_value`).
pub fn to_value(bp: &BlockParams) -> Value {
    let mut o = Obj::new();
    let params: Vec<Value> = bp
        .params
        .iter()
        .map(|p| {
            let mut po = Obj::new();
            po.insert("name".into(), Value::String(p.name.clone()));
            po.insert("expr".into(), Value::String(p.expr.clone()));
            if let Some(k) = &p.kind {
                po.insert("kind".into(), Value::String(k.clone()));
            }
            if let Some(n) = &p.note {
                po.insert("note".into(), Value::String(n.clone()));
            }
            if let Some(v) = p.min {
                po.insert("min".into(), crate::entity::num(v));
            }
            if let Some(v) = p.max {
                po.insert("max".into(), crate::entity::num(v));
            }
            if let Some(v) = p.step {
                po.insert("step".into(), crate::entity::num(v));
            }
            if let Some(l) = &p.list {
                po.insert("list".into(), Value::Array(l.iter().map(|v| crate::entity::num(*v)).collect()));
            }
            Value::Object(po)
        })
        .collect();
    o.insert("params".into(), Value::Array(params));
    let vis: Vec<Value> = bp
        .vis
        .iter()
        .map(|v| {
            let mut vo = Obj::new();
            vo.insert("name".into(), Value::String(v.name.clone()));
            vo.insert("objects".into(), Value::Array(v.objects.iter().map(|k| Value::from(*k)).collect()));
            let states: Vec<Value> = v
                .states
                .iter()
                .map(|s| {
                    let mut so = Obj::new();
                    so.insert("name".into(), Value::String(s.name.clone()));
                    so.insert("show".into(), Value::Array(s.show.iter().map(|k| Value::from(*k)).collect()));
                    if let Some(w) = s.when {
                        so.insert("when".into(), crate::entity::num(w));
                    }
                    Value::Object(so)
                })
                .collect();
            vo.insert("states".into(), Value::Array(states));
            if let Some(e) = &v.expr {
                vo.insert("expr".into(), Value::String(e.clone()));
            }
            if let Some(d) = &v.def {
                vo.insert("def".into(), Value::String(d.clone()));
            }
            Value::Object(vo)
        })
        .collect();
    o.insert("vis".into(), Value::Array(vis));
    if !bp.acts.is_empty() {
        o.insert("acts".into(), Value::Array(bp.acts.iter().map(act_to_value).collect()));
    }
    if !bp.grips.is_empty() {
        o.insert("grips".into(), Value::Array(bp.grips.iter().map(grip_to_value).collect()));
    }
    if !bp.tables.is_empty() {
        o.insert("tables".into(), Value::Array(bp.tables.iter().map(table_to_value).collect()));
    }
    if let Some(k) = bp.k {
        o.insert("k".into(), crate::entity::num(k));
    }
    Value::Object(o)
}

fn act_to_value(a: &Act) -> Value {
    let mut o = Obj::new();
    o.insert("t".into(), Value::String(a.t.clone()));
    if let Some(keys) = &a.keys {
        o.insert("keys".into(), Value::Array(keys.iter().map(|k| Value::from(*k)).collect()));
    }
    if let Some(w) = &a.when {
        o.insert("when".into(), Value::String(w.clone()));
    }
    for (k, v) in &a.vals {
        o.insert(k.clone(), v.clone());
    }
    if let Some(k) = a.key {
        o.insert("key".into(), Value::from(k));
    }
    if let Some(f) = &a.f {
        o.insert("f".into(), Value::Object(f.clone()));
    }
    if let Some(t) = &a.text {
        o.insert("text".into(), Value::String(t.clone()));
    }
    Value::Object(o)
}
fn grip_to_value(g: &Grip) -> Value {
    let mut o = Obj::new();
    o.insert("t".into(), Value::String(g.t.clone()));
    if let Some(n) = &g.name {
        o.insert("name".into(), Value::String(n.clone()));
    }
    if let Some(p) = &g.param {
        o.insert("param".into(), Value::String(p.clone()));
    }
    if let Some(t) = &g.table {
        o.insert("table".into(), Value::String(t.clone()));
    }
    if let Some(v) = &g.vis {
        o.insert("vis".into(), Value::String(v.clone()));
    }
    o.insert("x".into(), Value::String(g.x.clone()));
    o.insert("y".into(), Value::String(g.y.clone()));
    for (k, v) in &g.vals {
        o.insert(k.clone(), v.clone());
    }
    Value::Object(o)
}
fn table_to_value(t: &Table) -> Value {
    let mut o = Obj::new();
    o.insert("name".into(), Value::String(t.name.clone()));
    o.insert("cols".into(), Value::Array(t.cols.iter().map(|c| Value::String(c.clone())).collect()));
    let rows: Vec<Value> = t
        .rows
        .iter()
        .map(|r| {
            let mut ro = Obj::new();
            ro.insert("name".into(), Value::String(r.name.clone()));
            ro.insert("vals".into(), Value::Array(r.vals.iter().map(|v| Value::String(v.clone())).collect()));
            Value::Object(ro)
        })
        .collect();
    o.insert("rows".into(), Value::Array(rows));
    Value::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bp(v: Value) -> BlockParams {
        clean_bp(&v).expect("a block with parameters")
    }
    fn fails(e: &Edit<()>) -> &str {
        e.error.as_deref().unwrap_or("")
    }

    #[test]
    fn a_file_is_cleaned_field_by_field() {
        // pinned by running blockparams.js under node on this record
        let c = bp(json!({
            "params": [
                { "name": "W", "expr": "300" },
                { "name": "D", "expr": "W * 2", "kind": "length", "min": 100, "max": 9000, "step": 50, "note": "  depth\u{1} " },
                { "name": "N", "expr": "3", "kind": "count" },
                { "name": "Y", "expr": "1", "kind": "yesno" },
                { "name": "bad name", "expr": "1" },
                { "name": "W", "expr": "4" },
                { "name": "E", "expr": "1 +" },
                { "name": "L", "expr": "5", "list": [1, 2, 2, 3, 4, 5, 6] },
                { "name": "M", "expr": "5", "min": 10, "max": 1, "step": -2 }
            ],
            "vis": [
                { "name": "Type", "objects": [1, 2, 2, -1, 3.5, 10000000000.0],
                  "states": [{ "name": "A", "show": [1, 2, 7], "when": 1 }, { "name": "a", "show": [2] }, { "name": "B", "show": [2, 3] }],
                  "expr": "W", "def": "B" },
                { "name": "empty", "states": [] },
                { "name": "case", "states": [{ "name": "x", "show": [] }] }
            ],
            "acts": [
                { "t": "stretch", "x0": 0, "y0": 0, "x1": "W", "y1": 100, "dx": "W-300", "dy": 0, "keys": [1, 2] },
                { "t": "move", "dx": 10, "dy": 20 },
                { "t": "rotate", "a": 90, "cx": 0, "cy": 0 },
                { "t": "array", "n": "N", "dx": 10, "dy": 0, "rows": 2, "rdx": 0, "rdy": 5 },
                { "t": "set", "key": 3, "f": { "x1": "W", "y1": 5, "zz": 3 } },
                { "t": "label", "key": 4, "text": "W {W} x {D:1}" },
                { "t": "show", "when": "Y" },
                { "t": "bogus" }
            ],
            "k": 2
        }));
        let names: Vec<&str> = c.params.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["W", "D", "N", "Y", "L"], "an unusable name, a duplicate and a bad formula are dropped");
        assert_eq!(c.params[1].kind.as_deref(), Some("length"));
        assert_eq!(c.params[1].note.as_deref(), Some("depth"), "control characters stripped and trimmed");
        assert_eq!((c.params[1].min, c.params[1].max, c.params[1].step), (Some(100.0), Some(9000.0), Some(50.0)));
        assert_eq!(c.params[4].list, Some(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]));
        assert_eq!(c.params[2].kind.as_deref(), Some("count"));
        assert_eq!(c.params[3].kind.as_deref(), Some("yesno"));
        let v = &c.vis[0];
        assert_eq!(v.objects, vec![1, 2], "a key is an integer from 0 to 1e9, once");
        let states: Vec<&str> = v.states.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(states, ["A", "B"], "state names are case-insensitively unique");
        assert_eq!(v.states[0].show, vec![1, 2], "a state shows only objects of its parameter");
        assert_eq!(v.states[0].when, Some(1.0));
        assert_eq!(v.expr.as_deref(), Some("W"));
        assert_eq!(v.def.as_deref(), Some("B"));
        assert_eq!(c.vis.len(), 2, "a visibility parameter without states is dropped");
        assert_eq!(c.k, Some(2.0), "k needs an action or a grip");
        assert_eq!(c.acts.len(), 7, "an unknown action type is dropped");
        assert_eq!(c.acts[0].vals.get("x0").and_then(Value::as_str), Some("0"), "a numeric field becomes formula text");
        assert_eq!(
            c.acts[4].f.as_ref().and_then(|f| f.get("zz")).and_then(Value::as_str),
            Some("3"),
            "a set field only has to look like one"
        );
        assert_eq!(c.acts[5].text.as_deref(), Some("W {W} x {D:1}"));
        // a label naming something that is not a parameter drops its action
        let no_label = bp(json!({ "params": [{ "name": "W", "expr": "1" }], "acts": [{ "t": "label", "key": 1, "text": "W {Nope}" }] }));
        assert!(no_label.acts.is_empty());
        assert!(clean_bp(&json!({})).is_none());
        assert!(clean_bp(&json!([])).is_none());
        assert!(clean_bp(&json!(null)).is_none());
        assert!(clean_bp(&json!({ "params": [], "vis": [] })).is_none());
    }

    #[test]
    fn the_caps_are_the_reference_caps() {
        let params: Vec<Value> = (0..205).map(|i| json!({ "name": format!("P{i}"), "expr": "1" })).collect();
        assert_eq!(bp(json!({ "params": params })).params.len(), 200);
        let vis: Vec<Value> =
            (0..25).map(|i| json!({ "name": format!("V{i}"), "objects": [], "states": [{ "name": "a", "show": [] }] })).collect();
        assert_eq!(bp(json!({ "vis": vis })).vis.len(), 20);
        let objects: Vec<i64> = (0..100_005).collect();
        let v = bp(json!({ "vis": [{ "name": "V", "objects": objects, "states": [{ "name": "a", "show": [] }] }] }));
        assert_eq!(v.vis[0].objects.len(), 100_000);
        let long = format!("1{}", "+1".repeat(550));
        assert!(clean_bp(&json!({ "params": [{ "name": "A", "expr": long }] })).is_none(), "the formula cap is 1000 UTF-16 units");
    }

    #[test]
    fn an_instance_is_cleaned_against_its_definition() {
        let def = bp(json!({ "params": [{ "name": "W", "expr": "300" }],
            "vis": [{ "name": "Type", "objects": [1], "states": [{ "name": "A", "show": [1] }, { "name": "B", "show": [] }] }] }));
        let r = clean_ref(&json!({ "vals": { "W": "300", "X": "2", "D": "bad +" }, "vis": { "Type": "A", "nope": "x" } }), Some(&def))
            .expect("a reference");
        assert_eq!(r.vals.len(), 1, "a value of no parameter and a formula that does not read are dropped");
        assert_eq!(r.vals.get("W").and_then(Value::as_str), Some("300"));
        assert_eq!(r.vis.len(), 1);
        let r2 = clean_ref(&json!({ "vals": { "W": "300" } }), None).expect("cleaned without a definition");
        assert_eq!(r2.vals.len(), 1);
        assert!(clean_ref(&json!({ "vals": {} }), None).is_none());
    }

    #[test]
    fn values_follow_their_dependencies_and_report_cycles() {
        let def = bp(json!({ "params": [
            { "name": "A", "expr": "B * 2" }, { "name": "B", "expr": "C + 1" }, { "name": "C", "expr": "3" },
            { "name": "Cycle1", "expr": "Cycle2" }, { "name": "Cycle2", "expr": "Cycle1" },
            { "name": "Self", "expr": "Self + 1" }, { "name": "Bad", "expr": "Nope + 1" }, { "name": "Div", "expr": "1 / 0" },
            { "name": "K", "expr": "2.5", "kind": "count" }, { "name": "YN", "expr": "2", "kind": "yesno" },
            { "name": "Len", "expr": "1e13", "kind": "length" }
        ] }));
        let ev = eval_params(&def, None);
        assert_eq!(ev.value("A"), Some(8.0));
        assert_eq!(ev.value("B"), Some(4.0));
        assert_eq!(ev.value("C"), Some(3.0));
        assert_eq!(ev.error("Bad"), Some("There is no parameter called \"Nope\"."));
        assert_eq!(ev.error("Cycle1"), Some("Cycle1, Cycle2 use each other."));
        assert_eq!(ev.error("Cycle2"), Some("Cycle1, Cycle2 use each other."));
        assert_eq!(ev.error("Self"), Some("Self uses itself."));
        assert_eq!(ev.error("Div"), Some("The expression divides by zero."));
        assert_eq!(ev.error("K"), Some("blockparams.err.count"), "a value that does not fit its kind is named with a UI key");
        assert_eq!(ev.error("YN"), Some("blockparams.err.yesno"));
        assert_eq!(ev.error("Len"), Some("blockparams.err.range"));
        // a reference's own value is a formula over the definition's values
        let mut r = RefBp::default();
        r.vals.insert("B".into(), Value::String("C * 10".into()));
        let ev = eval_params(&def, Some(&r));
        assert_eq!(ev.value("B"), Some(30.0));
        assert_eq!(ev.value("A"), Some(60.0));
        let mut r = RefBp::default();
        r.vals.insert("B".into(), Value::String("1 / 0".into()));
        assert_eq!(eval_params(&def, Some(&r)).error("B"), Some("The expression divides by zero."));
    }

    #[test]
    fn a_visibility_formula_picks_a_state_by_value_then_by_place() {
        let def = bp(json!({ "params": [{ "name": "N", "expr": "2" }], "vis": [
            { "name": "V1", "objects": [], "states": [{ "name": "a", "show": [], "when": 1 }, { "name": "b", "show": [], "when": 2 }], "expr": "N" },
            { "name": "V2", "objects": [], "states": [{ "name": "x", "show": [] }, { "name": "y", "show": [] }], "expr": "N" },
            { "name": "V3", "objects": [], "states": [{ "name": "x", "show": [] }, { "name": "y", "show": [] }], "expr": "3" },
            { "name": "V4", "objects": [], "states": [{ "name": "x", "show": [] }, { "name": "y", "show": [] }], "expr": "1.5" },
            { "name": "V5", "objects": [], "states": [{ "name": "x", "show": [] }, { "name": "y", "show": [] }], "def": "y" }
        ] }));
        let r = resolve_bp(&def, None);
        assert_eq!(r.state("V1"), Some("b"), "the state whose `when` equals the result");
        assert_eq!(r.state("V2"), Some("y"), "with no `when`, the 1-based place of the result");
        assert_eq!(r.state("V3"), Some("x"), "no state at that place falls back to the first");
        assert_eq!(r.state("V4"), Some("x"), "a fraction is no place either");
        assert_eq!(r.state("V5"), Some("y"), "the default when nothing chooses");
        assert_eq!(
            r.problems,
            vec![
                ("V3".to_string(), "The formula gave 3, which is no state; the default shows.".to_string()),
                ("V4".to_string(), "The formula gave 1.5, which is no state; the default shows.".to_string())
            ]
        );
        let mut chosen = Obj::new();
        chosen.insert("V5".into(), Value::String("x".into()));
        let r = RefBp { vis: chosen, ..RefBp::default() };
        assert_eq!(resolve_bp(&def, Some(&r)).state("V5"), Some("x"), "a reference's own choice beats the default");
    }

    #[test]
    fn values_a_parameter_may_take() {
        let p = Param {
            name: "W".into(),
            expr: "300".into(),
            kind: None,
            note: None,
            min: Some(100.0),
            max: Some(900.0),
            step: Some(50.0),
            list: None,
        };
        assert_eq!(value_set_problem(&p, 0.0), Some("min"));
        assert_eq!(value_set_problem(&p, 120.0), Some("step"));
        assert_eq!(value_set_problem(&p, 925.0), Some("max"));
        assert_eq!(value_set_problem(&p, 900.0), None);
        assert_eq!(fit_value(&p, 117.0), 100.0);
        assert_eq!(fit_value(&p, 999.0), 900.0);
        let l = Param { list: Some(vec![1.0, 2.0, 3.0]), ..p.clone() };
        assert_eq!(fit_value(&l, 2.6), 3.0);
        assert_eq!(value_set_text(&Param { min: Some(300.0), max: Some(2400.0), step: Some(50.0), ..p.clone() }), "300 – 2400, ± 50");
        assert_eq!(value_set_text(&l), "1, 2, 3");
        assert_eq!(value_set_input(&Param { min: Some(300.0), max: Some(2400.0), step: Some(50.0), ..p.clone() }), "300..2400 step 50");
        assert_eq!(value_set_input(&Param { min: None, max: None, step: Some(5.0), ..p.clone() }), "step 5");
        for (src, min, max, step, list) in [
            ("", None, None, None, None),
            ("-", None, None, None, None),
            ("300..2400", Some(300.0), Some(2400.0), None, None),
            ("300..2400 step 50", Some(300.0), Some(2400.0), Some(50.0), None),
            ("..2400", None, Some(2400.0), None, None),
            ("300..", Some(300.0), None, None, None),
            ("step 5", None, None, Some(5.0), None),
            ("6, 8, 10", None, None, None, Some(vec![6.0, 8.0, 10.0])),
            ("6;8;10", None, None, None, Some(vec![6.0, 8.0, 10.0])),
        ] {
            let got = parse_value_set(src).expect(src);
            assert_eq!((got.min, got.max, got.step, got.list), (min, max, step, list), "{src}");
        }
        for bad in ["a..b", "10..5", "5..10 step 0", "1, x"] {
            assert!(parse_value_set(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_reference_takes_a_value_or_a_state_the_definition_allows() {
        let def = bp(
            json!({ "params": [{ "name": "W", "expr": "300", "min": 100, "max": 900, "step": 50 }, { "name": "N", "expr": "3", "kind": "count" }] }),
        );
        let r = ref_set_value(None, &def, "W", "400");
        assert!(r.ok);
        assert_eq!(r.value.flatten().and_then(|b| b.vals.get("W").and_then(Value::as_str).map(str::to_string)), Some("400".into()));
        assert!(ref_set_value(None, &def, "W", "300").value.flatten().is_none(), "the definition's own value leaves nothing");
        assert_eq!(ref_set_value(None, &def, "W", "925").error.as_deref(), Some("blockparams.err.set.max:100 – 900, ± 50"));
        assert_eq!(ref_set_value(None, &def, "W", "N * 2").error.as_deref(), Some("blockparams.err.set.min:100 – 900, ± 50"));
        assert_eq!(ref_set_value(None, &def, "N", "2.5").error.as_deref(), Some("blockparams.err.count"));
        assert_eq!(ref_set_value(None, &def, "X", "1").error.as_deref(), Some("blockparams.err.noparam"));
        assert_eq!(ref_set_value(None, &def, "W", "bad +").error.as_deref(), Some("There is no parameter called \"bad\"."));
    }

    #[test]
    fn a_size_table_row_sets_several_parameters() {
        let def = bp(json!({ "params": [{ "name": "W", "expr": "300" }, { "name": "N", "expr": "3" }],
            "tables": [{ "name": "Sizes", "cols": ["W", "N"],
                "rows": [{ "name": "Small", "vals": ["200", "2"] }, { "name": "Big", "vals": ["800", "4"] }] }],
            "grips": [{ "t": "list", "x": 0, "y": 0, "table": "Sizes" }] }));
        assert_eq!(ref_table_row(&def, None, "Sizes"), None, "the definition's values match no row");
        let mut r = RefBp::default();
        r.vals.insert("W".into(), Value::String("800".into()));
        r.vals.insert("N".into(), Value::String("4".into()));
        assert_eq!(ref_table_row(&def, Some(&r), "Sizes").as_deref(), Some("Big"));
        assert_eq!(table_values(&def.tables[0], "Small"), Some(vec![("W".into(), "200".into()), ("N".into(), "2".into())]));
        let set = ref_set_table(None, &def, "Sizes", "Big");
        assert!(set.ok);
        assert_eq!(set.value.flatten().and_then(|b| b.vals.get("W").and_then(Value::as_str).map(str::to_string)), Some("800".into()));
    }

    #[test]
    fn the_acts_and_tables_are_bounded() {
        let many: Vec<Value> = (0..450).map(|_| json!({ "t": "move", "dx": 1, "dy": 0 })).collect();
        assert_eq!(bp(json!({ "params": [{ "name": "W", "expr": "1" }], "acts": many })).acts.len(), 400);
        let grips: Vec<Value> = (0..50).map(|_| json!({ "t": "flip", "x": 0, "y": 0, "param": "W" })).collect();
        assert_eq!(bp(json!({ "params": [{ "name": "W", "expr": "1" }], "grips": grips })).grips.len(), 40);
        let tables: Vec<Value> =
            (0..15).map(|i| json!({ "name": format!("T{i}"), "cols": ["W"], "rows": [{ "name": "r", "vals": ["1"] }] })).collect();
        assert_eq!(bp(json!({ "params": [{ "name": "W", "expr": "1" }], "tables": tables })).tables.len(), 12);
    }

    #[test]
    fn editing_refuses_what_the_reference_refuses() {
        let mut def = bp(json!({ "params": [{ "name": "W", "expr": "300" }, { "name": "D", "expr": "W * 2" }] }));
        assert!(set_param(&mut def, "W", "1", None).ok, "a known name edits that parameter");
        assert_eq!(def.params[0].expr, "1");
        assert_eq!(fails(&set_param(&mut def, "mm", "1", None)), "blockparams.err.name", "a reserved name");
        assert_eq!(fails(&set_param(&mut def, "X", "bad +", None)), "There is no parameter called \"bad\".");
        assert!(set_param(&mut def, "X", "1", Some("length")).ok);
        assert_eq!(fails(&set_param(&mut def, "X", "1", Some("bogus"))), "blockparams.err.kind");
        assert_eq!(fails(&remove_param(&mut def, "W")), "param.is_used_by");
        assert_eq!(fails(&remove_param(&mut def, "Nope")), "blockparams.err.noparam");
        assert!(add_vis(&mut def, "Type", "").ok);
        assert_eq!(def.vis[0].states[0].name, "State 1");
        assert_eq!(fails(&add_vis(&mut def, "type", "")), "blockparams.err.dupvis");
        assert!(add_state(&mut def, "Type", "B", StateFill::All, None, Some(2.0)).ok);
        assert!(remove_state(&mut def, "Type", "B").ok);
        assert_eq!(fails(&remove_state(&mut def, "Type", "State 1")), "blockparams.err.laststate");
        assert_eq!(fails(&set_vis_expr(&mut def, "Type", "Nope + 1")), "There is no parameter called \"Nope\".");
        assert!(set_vis_expr(&mut def, "Type", "W").ok);
        let n = next_key(&[], Some(&def));
        assert_eq!(n, 0);
        let mut def2 = def.clone();
        def2.vis[0].objects.push(7);
        assert_eq!(next_key(&[], Some(&def2)), 8);
    }

    #[test]
    fn the_record_travels_in_its_own_payload() {
        let mut d = Doc::new();
        let mut b = crate::doc::Block::new("DOOR", cc_geom::P2::new(0.0, 0.0), Vec::new());
        let mut e = Entity::from_value(&json!({ "type": "line", "x1": 0, "y1": 0, "x2": 10, "y2": 0 }));
        e.extra.insert("bpk".into(), Value::from(5));
        b.entities = vec![e].into();
        b.bp = Some(bp(json!({ "params": [{ "name": "W", "expr": "300" }] })));
        d.change("test", |d| d.define_block(&b).map(|_| ())).expect("define");
        d.change("test", |d| {
            d.add(Entity::from_value(&json!({ "type": "insert", "block": "DOOR", "x": 1, "y": 2, "bp": { "vals": { "W": "400" } } })))
                .map(|_| ())
        })
        .expect("insert");
        let text = payload_text(&d).expect("a payload");
        assert!(text.starts_with("{\"format\":\"cadcraft-bparams\",\"version\":1,"));
        let data: Value = serde_json::from_str(&text).expect("JSON");
        let applied = apply_payload(&mut d, &data);
        assert_eq!((applied.blocks, applied.keys, applied.refs), (1, 1, 1), "the reference's value came back");
        // a moved reference no longer lines up: the insertion point is the file's guard
        let id = d.entities().find_map(|e| e.id).expect("an insert");
        d.change("test", |d| {
            d.update_in(id, Entity::from_value(&json!({ "type": "insert", "block": "DOOR", "x": 99, "y": 2 })), 0).map(|_| ())
        })
        .expect("move");
        let applied = apply_payload(&mut d, &data);
        assert_eq!(applied.refs, 0, "a reference another program moved drops its values");
    }
}
