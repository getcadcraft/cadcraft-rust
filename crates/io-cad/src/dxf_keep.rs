//! `dxf-keep.js`: what an opened DXF holds that CadCraft does not model, kept from Open to Save.
//! Written from the public DXF reference (group codes: handles 5 / 105, owner 330, reactors 102 `{ ACAD_REACTORS`,
//! extension dictionaries 102 `{ ACAD_XDICTIONARY`, pointers 330-369 / 390 / 480 / 481).
//!
//! - [`scan_keep`]: `pairs` (the file's `[(code, value)…]`) → [`Keep`]: the groups of every entity, object, class,
//!   table record and header variable CadCraft does not model.
//! - [`plan_keep`]: what can be written back into a drawing of a version, with owners that exist.
//! - [`emit_raw`]: one kept record as groups: handles kept, pointers renamed through `m`, strings coded for the version.
//!
//! What stays: entities of types the reader has no handler for (MESH, SURFACE family, HELIX, LIGHT, SUN, TOLERANCE,
//! MLINE, LEADER, ARC_DIMENSION, proxies, underlays …), each in the block or sheet it was in; objects of the OBJECTS
//! section it has no use for (dictionaries, XRECORD, DICTIONARYVAR, visual and material and table and multileader
//! styles, extension dictionaries of entities and blocks …), reached through the root dictionary and their owners;
//! CLASS records; linetypes with shapes or text; named VPORTs; tables CadCraft has no use for; header variables it does
//! not write. A handle is kept as it was; a pointer to one of CadCraft's own records (a layer, a block record, a
//! layout, the root dictionary) is renamed to what the new file calls it. What goes: records of a type newer than the
//! version saved (MULTILEADER style in 2004 …), and anything whose owner no longer exists.

use std::collections::{HashMap, HashSet};

use cc_cad::js;
use cc_io_dwg::value::{Obj, V};

use crate::dxf_binary::{GroupType, double_text, group_type};
use crate::dxfver::DxfVersion;
use crate::jsv;

/// Groups one opened file may hold (`MAX_PAIRS` in the JS).
pub const MAX_PAIRS: usize = 6_000_000;

/// A group: its code and its value (numbers kept as numbers, everything else as the string it was).
pub type Pair = (i64, V);

/// One kept record (an entity, a table record, an object, a linetype, a VPORT).
#[derive(Clone, Debug, PartialEq)]
pub struct Rec {
    pub t: String,
    pub g: Vec<Pair>,
}

/// Where a kept entity was: the model, a sheet (by name), or a plain block (by name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    Model,
    Layout(Option<String>),
    Block(String),
}

/// A kept entity and the BlockTableRecord/sheet it lived in.
#[derive(Clone, Debug, PartialEq)]
pub struct Ent {
    pub t: String,
    pub g: Vec<Pair>,
    pub where_: Where,
}

/// A kept header variable: its name and its groups (without the 9).
#[derive(Clone, Debug, PartialEq)]
pub struct Var {
    pub n: String,
    pub g: Vec<Pair>,
}

/// A table CadCraft has no use for: its TABLE groups and its records.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub g: Vec<Pair>,
    pub recs: Vec<Rec>,
}

/// A section of the opened file's own, its groups as they were.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: String,
    pub g: Vec<Pair>,
}

/// `scanKeep`'s result: what the opened file held that the drawing does not model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keep {
    /// the root (named-object) dictionary's handle
    pub root_h: String,
    pub classes: Vec<Vec<Pair>>,
    pub header: Vec<Var>,
    /// `[handle, table type, name]` for the named records the writer makes again
    pub recs: Vec<(String, String, String)>,
    /// the tables CadCraft has no use for, by name
    pub tables: Vec<(String, Table)>,
    pub ltypes: Vec<Rec>,
    pub vports: Vec<Rec>,
    pub ents: Vec<Ent>,
    pub objs: Vec<Rec>,
    pub sections: Vec<Section>,
    /// the layer table's own handle, so its extension dictionary can be kept
    pub layer_t: String,
}

/// The first AC10nn in which a type exists, for the ones that matter when a newer file is saved as an older version.
pub fn type_min_version(t: &str) -> u32 {
    match t.to_uppercase().as_str() {
        "MULTILEADER" | "HELIX" | "LIGHT" | "SUN" | "DWFUNDERLAY" | "DGNUNDERLAY" | "PDFUNDERLAY" | "SECTION" | "EXTRUDEDSURFACE"
        | "LOFTEDSURFACE" | "REVOLVEDSURFACE" | "SWEPTSURFACE" | "PLANESURFACE" | "NURBSURFACE" | "SURFACE" | "MLEADERSTYLE"
        | "VISUALSTYLE" | "MATERIAL" | "SUNSTUDY" | "DWFDEFINITION" | "DGNDEFINITION" | "PDFDEFINITION" => 1021,
        "MESH" | "GEODATA" => 1024,
        "FIELD" | "FIELDLIST" | "TABLESTYLE" | "ACAD_TABLE" => 1018,
        "DETAILVIEWSTYLE" | "SECTIONVIEWSTYLE" => 1032,
        _ => 0,
    }
}

fn is_ptr(c: i64) -> bool {
    (330..=369).contains(&c) || c == 390 || c == 480 || c == 481
}

fn trim(s: &str) -> &str {
    js::trim(s)
}

fn u(s: &str) -> String {
    trim(s).to_uppercase()
}

/// `String(v ?? '')`-ish for a kept value.
fn sv(v: &V) -> String {
    jsv::to_str(Some(v))
}

/// `U(v).replace(/^0+(?=.)/, '')`: upper case, no leading zeros (one digit kept).
fn norm_handle(h: &str) -> String {
    let up = u(h);
    let t = up.trim_start_matches('0');
    if t.is_empty() { "0".into() } else { t.to_string() }
}

fn all_zero(h: &str) -> bool {
    h.chars().all(|c| c == '0') || h.is_empty()
}

fn never_handled(_: &str) -> bool {
    false
}

fn no_layout(_: &str) -> Option<String> {
    None
}

fn identity(s: &str) -> String {
    s.to_string()
}

/// `^[0-9A-F]{1,16}$` → the handle as a number.
pub fn hex_num(h: &str) -> Option<u64> {
    if h.is_empty() || h.len() > 16 || !h.bytes().all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b)) {
        return None;
    }
    u64::from_str_radix(h, 16).ok()
}

fn gtype(c: i64) -> GroupType {
    group_type(i32::try_from(c).unwrap_or(0))
}

/// A group's value as it is kept: numbers as numbers, everything else as the string it was.
fn nv(c: i64, v: &str) -> V {
    match gtype(c) {
        GroupType::F64 => {
            let x = jsv::parse_float(v);
            if x.is_finite() { V::Num(x) } else { V::Str(v.to_string()) }
        }
        GroupType::I16 | GroupType::I32 => {
            let x = jsv::parse_int(v);
            let raw = trim(v).strip_prefix('+').unwrap_or(trim(v));
            if x.is_finite() && x.fract() == 0.0 && cc_cad::js::num_to_string(x) == raw { V::Num(x) } else { V::Str(v.to_string()) }
        }
        _ => V::Str(v.to_string()),
    }
}

fn first(g: &[Pair], code: i64) -> Option<&V> {
    g.iter().find(|p| p.0 == code).map(|p| &p.1)
}

/// The group's handle: 5, else 105 (DIMSTYLE), upper case, no leading zeros.
fn handle_of(g: &[Pair]) -> String {
    let h = first(g, 5).or_else(|| first(g, 105));
    norm_handle(&h.map_or_else(String::new, sv))
}

/// A DICTIONARY's entries: `[[key, target handle, code]…]`.
fn dict_entries(g: &[Pair]) -> Vec<(String, String, i64)> {
    let mut out = Vec::new();
    let mut k = 0usize;
    while k.saturating_add(1) < g.len() {
        if let (Some((c1, v1)), Some((c2, v2))) = (g.get(k), g.get(k.saturating_add(1)))
            && *c1 == 3
            && (*c2 == 350 || *c2 == 360)
        {
            out.push((trim(&sv(v1)).to_string(), norm_handle(&sv(v2)), *c2));
        }
        k = k.saturating_add(1);
    }
    out
}

const STD_TABLES: [&str; 9] = ["VPORT", "LTYPE", "LAYER", "STYLE", "VIEW", "UCS", "APPID", "DIMSTYLE", "BLOCK_RECORD"];
const NAMED_TABLES: [&str; 9] = ["LAYER", "STYLE", "DIMSTYLE", "LTYPE", "APPID", "BLOCK_RECORD", "VPORT", "VIEW", "UCS"];
/// objects the writer makes again by itself (or that make no sense without the thing they were made for)
const REGEN: [&str; 8] =
    ["LAYOUT", "PDFDEFINITION", "SCALE", "GEODATA", "GROUP", "SPATIAL_FILTER", "ACDBDICTIONARYWDFLT", "ACDBPLACEHOLDER"];
const REGEN_ROOT_KEYS: [&str; 6] =
    ["ACAD_GROUP", "ACAD_LAYOUT", "ACAD_MLINESTYLE", "ACAD_PLOTSTYLENAME", "ACAD_SCALELIST", "ACAD_PDFDEFINITIONS"];
const REGEN_DICT_KEYS: [&str; 3] = ["ACAD_FILTER", "SPATIAL", "ACAD_GEOGRAPHICDATA"];
const NOT_KEPT_SECTIONS: [&str; 9] =
    ["THUMBNAILIMAGE", "ACDSDATA", "HEADER", "CLASSES", "TABLES", "BLOCKS", "ENTITIES", "OBJECTS", "THUMBNAIL"];
/// CadCraft's own payload blocks are written again from the drawing.
fn not_here(name: &str) -> bool {
    let n = name.to_uppercase();
    n.starts_with("CADCRAFT") || n.starts_with("CCLAYOUT_")
}

/// What [`scan_keep`] asks the reader.
pub struct ScanOpts<'a> {
    /// does the reader make something of this entity type
    pub handled: &'a dyn Fn(&str) -> bool,
    /// entity types that other code keeps (3D solids, pictures, multileaders)
    pub skip_types: &'a [&'a str],
    /// a block name (upper case) → the layout name it is the paper space of
    pub layout_of_block: &'a dyn Fn(&str) -> Option<String>,
}

impl Default for ScanOpts<'_> {
    fn default() -> Self {
        ScanOpts { handled: &never_handled, skip_types: &[], layout_of_block: &no_layout }
    }
}

/// `scanKeep(pairs, opts)`: the groups of every entity, object, class, table record and header variable CadCraft
/// does not model, or `None` when there is nothing to keep (or the file is too big).
#[allow(clippy::too_many_lines)]
pub fn scan_keep(pairs: &[(f64, &str)], opts: &ScanOpts) -> Option<Keep> {
    if pairs.len() > MAX_PAIRS {
        return None;
    }
    let mut keep = Keep::default();
    let n = pairs.len();
    let mut i = 0usize;
    let group = |i: &mut usize| -> Vec<Pair> {
        let mut g = Vec::new();
        while *i < n && pairs.get(*i).is_some_and(|p| p.0 != 0.0) {
            if let Some((c, v)) = pairs.get(*i) {
                let code = jsv::i32_of(*c);
                g.push((code, nv(code, v)));
            }
            *i = i.saturating_add(1);
        }
        g
    };
    let is_end = |i: usize| pairs.get(i).is_some_and(|(c, v)| *c == 0.0 && trim(v) == "ENDSEC");
    while i < n {
        if !pairs.get(i).is_some_and(|(c, v)| *c == 0.0 && trim(v) == "SECTION") {
            i = i.saturating_add(1);
            continue;
        }
        let name = pairs.get(i.saturating_add(1)).map_or(String::new(), |(_, v)| trim(v).to_string());
        i = i.saturating_add(2);
        match name.as_str() {
            "HEADER" => {
                let g = group(&mut i);
                let mut cur: Option<Var> = None;
                for (c, v) in g {
                    if c == 9 {
                        if let Some(cv) = cur.take() {
                            keep.header.push(cv);
                        }
                        cur = Some(Var { n: trim(&sv(&v)).to_string(), g: Vec::new() });
                    } else if let Some(cv) = cur.as_mut() {
                        cv.g.push((c, v));
                    }
                }
                if let Some(cv) = cur {
                    keep.header.push(cv);
                }
            }
            "CLASSES" => {
                while i < n && !is_end(i) {
                    if pairs.get(i).is_some_and(|(c, v)| *c == 0.0 && trim(v) == "CLASS") {
                        i = i.saturating_add(1);
                        keep.classes.push(group(&mut i));
                    } else {
                        i = i.saturating_add(1);
                    }
                }
            }
            "TABLES" => {
                while i < n && !is_end(i) {
                    if !pairs.get(i).is_some_and(|(c, v)| *c == 0.0 && trim(v) == "TABLE") {
                        i = i.saturating_add(1);
                        continue;
                    }
                    i = i.saturating_add(1);
                    let th = group(&mut i);
                    let tname = first(&th, 2).map_or(String::new(), |v| u(&sv(v)));
                    if tname == "LAYER" {
                        keep.layer_t = handle_of(&th);
                    }
                    let mut recs: Vec<Rec> = Vec::new();
                    while i < n && !(pairs.get(i).is_some_and(|(c, v)| *c == 0.0 && trim(v) == "ENDTAB")) && !is_end(i) {
                        if !pairs.get(i).is_some_and(|(c, _)| *c == 0.0) {
                            i = i.saturating_add(1);
                            continue;
                        }
                        let t = pairs.get(i).map_or(String::new(), |(_, v)| trim(v).to_string());
                        i = i.saturating_add(1);
                        recs.push(Rec { t, g: group(&mut i) });
                    }
                    if i < n && !is_end(i) {
                        i = i.saturating_add(1);
                        let _ = group(&mut i);
                    }
                    if !STD_TABLES.contains(&tname.as_str()) {
                        keep.tables.push((tname, Table { g: th, recs }));
                        continue;
                    }
                    for r in recs {
                        let h = handle_of(&r.g);
                        let nm = first(&r.g, 2).map_or(String::new(), sv);
                        if !h.is_empty() && NAMED_TABLES.contains(&tname.as_str()) {
                            keep.recs.push((h, tname.clone(), nm.clone()));
                        }
                        let shaped = r.g.iter().any(|(c, v)| *c == 74 && jsv::parse_int(&sv(v)) != 0.0);
                        if tname == "LTYPE" && shaped {
                            keep.ltypes.push(r);
                        } else if tname == "VPORT" && !trim(&nm).eq_ignore_ascii_case("*ACTIVE") {
                            keep.vports.push(r);
                        }
                    }
                }
            }
            "BLOCKS" => {
                while i < n && !is_end(i) {
                    if !pairs.get(i).is_some_and(|(c, v)| *c == 0.0 && trim(v) == "BLOCK") {
                        i = i.saturating_add(1);
                        continue;
                    }
                    i = i.saturating_add(1);
                    let bg = group(&mut i);
                    let bname = first(&bg, 2).map_or(String::new(), sv);
                    let up = bname.to_uppercase();
                    let flags = first(&bg, 70).map_or(0.0, |v| jsv::parse_int(&sv(v)));
                    let model = up == "*MODEL_SPACE" || up == "$MODEL_SPACE";
                    let paper = up.starts_with("*PAPER_SPACE") || up.starts_with("$PAPER_SPACE");
                    let where_ = if model {
                        Some(Where::Model)
                    } else if paper {
                        Some(Where::Layout((opts.layout_of_block)(&up)))
                    } else if not_here(&bname) || (jsv::i32_of(flags) & 4) != 0 {
                        None
                    } else {
                        Some(Where::Block(bname.clone()))
                    };
                    entities(pairs, &mut keep, &mut i, where_, false, opts);
                    if i < n && pairs.get(i).is_some_and(|(_, v)| trim(v) == "ENDBLK") {
                        i = i.saturating_add(1);
                        let _ = group(&mut i);
                    }
                }
            }
            "ENTITIES" => entities(pairs, &mut keep, &mut i, Some(Where::Model), true, opts),
            "OBJECTS" => {
                while i < n && !is_end(i) {
                    if !pairs.get(i).is_some_and(|(c, _)| *c == 0.0) {
                        i = i.saturating_add(1);
                        continue;
                    }
                    let t = pairs.get(i).map_or(String::new(), |(_, v)| trim(v).to_string());
                    i = i.saturating_add(1);
                    let g = group(&mut i);
                    if REGEN.contains(&t.as_str()) {
                        continue;
                    }
                    let std_ml = t == "MLINESTYLE" && first(&g, 2).is_some_and(|v| trim(&sv(v)).eq_ignore_ascii_case("standard"));
                    if std_ml {
                        continue;
                    }
                    keep.objs.push(Rec { t, g });
                }
            }
            other => {
                if !NOT_KEPT_SECTIONS.contains(&other.to_uppercase().as_str()) {
                    let mut g: Vec<Pair> = Vec::new();
                    while i < n && !is_end(i) {
                        if let Some((c, v)) = pairs.get(i) {
                            let code = jsv::i32_of(*c);
                            g.push((code, V::Str((*v).to_string())));
                        }
                        i = i.saturating_add(1);
                    }
                    keep.sections.push(Section { name: other.to_string(), g });
                }
            }
        }
        while i < n && !is_end(i) {
            i = i.saturating_add(1);
        }
        i = i.saturating_add(1);
    }
    // the root dictionary: the one with no owner that lists ACAD_GROUP or ACAD_LAYOUT
    for o in &keep.objs {
        if o.t != "DICTIONARY" {
            continue;
        }
        let keys: Vec<String> = dict_entries(&o.g).iter().map(|e| e.0.to_uppercase()).collect();
        let owner = first(&o.g, 330).map_or_else(String::new, |v| u(&sv(v)));
        if (keys.iter().any(|k| k == "ACAD_GROUP") || keys.iter().any(|k| k == "ACAD_LAYOUT")) && all_zero(&owner) {
            keep.root_h = handle_of(&o.g);
            break;
        }
    }
    if keep.ents.is_empty()
        && keep.objs.is_empty()
        && keep.classes.is_empty()
        && keep.header.is_empty()
        && keep.ltypes.is_empty()
        && keep.vports.is_empty()
        && keep.tables.is_empty()
    {
        return None;
    }
    Some(keep)
}

/// The entities of one block / sheet / the ENTITIES section (the JS closure `entities(top)`).
fn entities(pairs: &[(f64, &str)], keep: &mut Keep, i: &mut usize, top: Option<Where>, top_level: bool, opts: &ScanOpts) {
    let n = pairs.len();
    let group = |i: &mut usize| -> Vec<Pair> {
        let mut g = Vec::new();
        while *i < n && pairs.get(*i).is_some_and(|p| p.0 != 0.0) {
            if let Some((c, v)) = pairs.get(*i) {
                let code = jsv::i32_of(*c);
                g.push((code, nv(code, v)));
            }
            *i = i.saturating_add(1);
        }
        g
    };
    while *i < n && !pairs.get(*i).is_some_and(|(c, v)| *c == 0.0 && (trim(v) == "ENDBLK" || trim(v) == "ENDSEC")) {
        if !pairs.get(*i).is_some_and(|(c, _)| *c == 0.0) {
            *i = i.saturating_add(1);
            continue;
        }
        let t = pairs.get(*i).map_or(String::new(), |(_, v)| trim(v).to_string());
        *i = i.saturating_add(1);
        let start = *i;
        let mut g66: Option<f64> = None;
        let mut g67: Option<f64> = None;
        while *i < n && pairs.get(*i).is_some_and(|(c, _)| *c != 0.0) {
            if let Some((c, v)) = pairs.get(*i) {
                if *c == 66.0 && g66.is_none() {
                    g66 = Some(jsv::parse_int(v));
                } else if *c == 67.0 && g67.is_none() {
                    g67 = Some(jsv::parse_int(v));
                }
            }
            *i = i.saturating_add(1);
        }
        let end = *i;
        if t == "VERTEX" || t == "SEQEND" || t == "ATTRIB" {
            continue;
        }
        if t == "POLYLINE" || (t == "INSERT" && g66 == Some(1.0)) {
            while *i < n && pairs.get(*i).is_some_and(|(c, v)| *c == 0.0 && (trim(v) == "VERTEX" || trim(v) == "ATTRIB")) {
                *i = i.saturating_add(1);
                let _ = group(i);
            }
            if *i < n && pairs.get(*i).is_some_and(|(c, v)| *c == 0.0 && trim(v) == "SEQEND") {
                *i = i.saturating_add(1);
                let _ = group(i);
            }
        }
        let skipped = opts.skip_types.iter().any(|s| *s == t);
        if (opts.handled)(&t) || skipped || top.is_none() {
            continue;
        }
        let mut g: Vec<Pair> = Vec::new();
        for q in start..end {
            if let Some((c, v)) = pairs.get(q) {
                let code = jsv::i32_of(*c);
                g.push((code, nv(code, v)));
            }
        }
        let where_ = if top_level {
            // the ENTITIES section: 67 1 is the first sheet, everything else the model
            if g67 == Some(1.0) { Where::Layout((opts.layout_of_block)("*PAPER_SPACE")) } else { Where::Model }
        } else {
            match &top {
                Some(w) => w.clone(),
                None => continue,
            }
        };
        keep.ents.push(Ent { t, g, where_ });
    }
}

/// The names the writer gives its own records: a kept pointer to one of them is renamed.
#[derive(Clone, Debug, Default)]
pub struct RecNames {
    /// upper-case record name → the handle this file gives it
    pub block: HashMap<String, String>,
    pub layer: HashMap<String, String>,
    pub style: HashMap<String, String>,
    pub dim: HashMap<String, String>,
    pub app: HashMap<String, String>,
}

/// What [`plan_keep`] is told about the drawing being written.
#[derive(Default)]
pub struct PlanCtx<'a> {
    /// handles of entities the writer keeps (their extension dictionaries may come back)
    pub ent_handles: HashSet<u64>,
    /// does the new file have this layer
    pub layer_ok: Option<&'a dyn Fn(&str) -> bool>,
    /// does the new file have this block
    pub block_ok: Option<&'a dyn Fn(&str) -> bool>,
}

/// [`plan_keep`]'s result.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub sections: Vec<Section>,
    pub objs: Vec<Rec>,
    pub root_entries: Vec<(String, String, i64)>,
    pub mls_entries: Vec<(String, String, i64)>,
    /// extension dictionary slot → its handle: `E<owner>`, `T:LAYER`, `B:<NAME>`, `L:<NAME>`, `S:<NAME>`, `D:<NAME>`, `A:<NAME>`
    pub xd: HashMap<String, String>,
    pub header: Vec<Var>,
    pub classes: Vec<Vec<Pair>>,
    pub ltypes: Vec<Rec>,
    pub vports: Vec<Rec>,
    pub tables: Vec<(String, Table)>,
    pub ents: Vec<Ent>,
    pub apps: HashSet<String>,
    pub handles: HashSet<u64>,
    pub counts: PlanCounts,
    pub kept_obj: HashSet<String>,
    pub rec_name: HashMap<String, (String, String)>,
    pub root_h: String,
    pub mls_dict_h: String,
    pub layer_t_h: String,
}

/// `planKeep`'s counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlanCounts {
    pub objs: usize,
    pub ents: usize,
    pub dropped: usize,
    pub newer: usize,
}

/// What of a scanned file goes into a drawing of version `v`, with owners that exist.
#[allow(clippy::too_many_lines)]
pub fn plan_keep(keep: Option<&Keep>, v: DxfVersion, ctx: &PlanCtx) -> Plan {
    let num = v.num;
    let mut plan = Plan::default();
    let Some(keep) = keep else { return plan };
    let mark = |plan: &mut Plan, h: &str| {
        if let Some(k) = hex_num(h)
            && k > 0
        {
            plan.handles.insert(k);
        }
    };

    // ---- objects: keep those that can be reached from something that still exists
    let objs: Vec<Rec> = keep.objs.clone();
    let mut by_h: HashMap<String, usize> = HashMap::new();
    let mut obj_h: Vec<String> = Vec::with_capacity(objs.len());
    for (i, o) in objs.iter().enumerate() {
        let h = handle_of(&o.g);
        if !h.is_empty() {
            by_h.insert(h.clone(), i);
        }
        obj_h.push(h);
    }
    let owner_of = |o: &Rec| -> String {
        let mut reactor = false;
        for (c, v) in &o.g {
            if *c == 102 {
                reactor = trim(&sv(v)).starts_with('{');
            } else if *c == 330 && !reactor {
                return norm_handle(&sv(v));
            }
        }
        String::new()
    };
    let root_h = norm_handle(&keep.root_h);
    let layer_t_h = norm_handle(&keep.layer_t);
    let rec_name: HashMap<String, (String, String)> =
        keep.recs.iter().map(|(h, t, nm)| (norm_handle(h), (t.clone(), nm.clone()))).collect();
    let mls_dict_h = {
        let root = by_h.get(&root_h).and_then(|i| objs.get(*i));
        root.and_then(|r| dict_entries(&r.g).into_iter().find(|x| x.0.eq_ignore_ascii_case("ACAD_MLINESTYLE")))
            .map_or_else(String::new, |e| e.1)
    };
    let mut foreign_ent: HashSet<String> = HashSet::new();
    for e in &keep.ents {
        if type_min_version(&e.t) <= num {
            foreign_ent.insert(handle_of(&e.g));
        }
    }
    let rec_ok = |hv: &str| -> bool {
        let Some(rec) = rec_name.get(hv) else { return false };
        match rec.0.as_str() {
            "BLOCK_RECORD" => ctx.block_ok.is_some_and(|f| f(&rec.1)),
            "LAYER" => ctx.layer_ok.is_some_and(|f| f(&rec.1)),
            "STYLE" | "DIMSTYLE" | "APPID" => true,
            _ => false,
        }
    };
    let mut alive: HashSet<usize> = HashSet::new();
    for (i, o) in objs.iter().enumerate() {
        if type_min_version(&o.t) > num {
            plan.counts.newer = plan.counts.newer.saturating_add(1);
            continue;
        }
        if obj_h.get(i).is_some_and(|h| h == &root_h) || obj_h.get(i).is_none_or(String::is_empty) {
            continue;
        }
        alive.insert(i);
    }
    let ptr_ok = |hv: &str, alive: &HashSet<usize>| -> bool {
        all_zero(hv)
            || hv == root_h
            || hv == mls_dict_h
            || hex_num(hv).is_some_and(|n| ctx.ent_handles.contains(&n))
            || foreign_ent.contains(hv)
            || rec_ok(hv)
            || by_h.get(hv).is_some_and(|i| alive.contains(i))
    };
    let bad_ptr = |o: &Rec, alive: &HashSet<usize>| -> bool {
        let mut block = false;
        for (c, v) in &o.g {
            if *c == 102 {
                block = trim(&sv(v)).starts_with('{');
                continue;
            }
            if block || !is_ptr(*c) {
                continue;
            }
            let hv = norm_handle(&sv(v));
            if *c == 330 && owner_of(o) == hv {
                continue;
            }
            if o.t == "DICTIONARY" && (*c == 350 || *c == 360) {
                continue;
            }
            if !ptr_ok(&hv, alive) {
                return true;
            }
        }
        false
    };
    let owner_ok = |o: &Rec, alive: &HashSet<usize>| -> bool {
        let ow = owner_of(o);
        if ow.is_empty() || all_zero(&ow) {
            return false;
        }
        if ow == root_h || (!mls_dict_h.is_empty() && ow == mls_dict_h) {
            return true;
        }
        if !layer_t_h.is_empty() && ow == layer_t_h {
            return true;
        }
        if let Some(i) = by_h.get(&ow) {
            return alive.contains(i);
        }
        if hex_num(&ow).is_some_and(|n| ctx.ent_handles.contains(&n)) {
            return true;
        }
        rec_ok(&ow) && rec_name.get(&ow).is_some_and(|r| r.0 == "BLOCK_RECORD" || r.0 == "LAYER")
    };
    loop {
        let mut changed = false;
        let dead: Vec<usize> =
            alive.iter().copied().filter(|i| objs.get(*i).is_some_and(|o| !owner_ok(o, &alive) || bad_ptr(o, &alive))).collect();
        for i in dead {
            if alive.remove(&i) {
                plan.counts.dropped = plan.counts.dropped.saturating_add(1);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let mut live: HashMap<String, bool> = HashMap::new();
    for (i, _o) in objs.iter().enumerate() {
        if let Some(h) = obj_h.get(i) {
            live.insert(h.clone(), alive.contains(&i));
        }
    }
    // dictionaries that are the root's (or the MLINESTYLE one) regenerated entries are not kept as objects
    let mut regen_h: HashSet<String> = HashSet::new();
    if let Some(root) = by_h.get(&root_h).and_then(|i| objs.get(*i)) {
        for (key, target, _) in dict_entries(&root.g) {
            if REGEN_ROOT_KEYS.contains(&key.to_uppercase().as_str()) {
                regen_h.insert(target);
            }
        }
    }
    for (i, o) in objs.iter().enumerate() {
        let h = obj_h.get(i).cloned().unwrap_or_default();
        if h == root_h || regen_h.contains(&h) {
            continue;
        }
        if o.t == "DICTIONARY" && dict_entries(&o.g).iter().any(|(k, _, _)| REGEN_DICT_KEYS.contains(&k.to_uppercase().as_str())) {
            live.insert(h, false);
            continue;
        }
        if !h.is_empty() && live.get(&h) != Some(&true) {
            continue;
        }
        if h.is_empty() {
            continue;
        }
        plan.objs.push(o.clone());
        mark(&mut plan, &h);
    }
    let kept_obj: HashSet<String> = plan.objs.iter().map(|o| handle_of(&o.g)).collect();
    if let Some(root) = by_h.get(&root_h).and_then(|i| objs.get(*i)) {
        for (key, target, code) in dict_entries(&root.g) {
            if !REGEN_ROOT_KEYS.contains(&key.to_uppercase().as_str()) && kept_obj.contains(&target) {
                plan.root_entries.push((key, target, code));
            }
        }
    }
    if !mls_dict_h.is_empty()
        && let Some(d) = by_h.get(&mls_dict_h).and_then(|i| objs.get(*i))
    {
        for (key, target, code) in dict_entries(&d.g) {
            if kept_obj.contains(&target) {
                plan.mls_entries.push((key, target, code));
            }
        }
    }
    // extension dictionaries: a kept dictionary owned by an entity / a block record / a layer
    for o in &plan.objs {
        if o.t != "DICTIONARY" {
            continue;
        }
        let ow = owner_of(o);
        let h = handle_of(&o.g);
        if let Some(k) = hex_num(&ow)
            && ctx.ent_handles.contains(&k)
        {
            plan.xd.insert(format!("E{ow}"), h);
        } else if !layer_t_h.is_empty() && ow == layer_t_h {
            plan.xd.insert("T:LAYER".into(), h);
        } else if let Some(rec) = rec_name.get(&ow) {
            let first = rec.0.chars().next().unwrap_or('?');
            plan.xd.insert(format!("{first}:{}", rec.1.to_uppercase()), h);
        }
    }
    plan.kept_obj = kept_obj;
    plan.rec_name = rec_name;
    plan.root_h = root_h;
    plan.mls_dict_h = mls_dict_h;
    plan.layer_t_h = layer_t_h;
    // objects hanging from the plain dictionaries (not extension dictionaries): found by reachability above; apps in xdata
    fn apps_of(g: &[Pair], apps: &mut HashSet<String>) {
        for (c, v) in g {
            if *c == 1001 {
                apps.insert(u(&sv(v)));
            }
        }
    }

    // ---- entities, by place
    for e in &keep.ents {
        if type_min_version(&e.t) > num {
            plan.counts.newer = plan.counts.newer.saturating_add(1);
            continue;
        }
        mark(&mut plan, &handle_of(&e.g));
        apps_of(&e.g, &mut plan.apps);
        plan.ents.push(e.clone());
        plan.counts.ents = plan.counts.ents.saturating_add(1);
    }
    for o in &plan.objs {
        apps_of(&o.g, &mut plan.apps);
    }
    plan.counts.objs = plan.objs.len();

    // ---- classes (a class of a type newer than the version is left out), header, tables
    let mut seen: HashSet<String> = HashSet::new();
    for c in &keep.classes {
        let nm = first(c, 1).map_or(String::new(), |v| u(&sv(v)));
        if nm.is_empty() || seen.contains(&nm) || type_min_version(&nm) > num {
            continue;
        }
        seen.insert(nm);
        plan.classes.push(c.clone());
    }
    plan.sections = keep.sections.clone();
    for x in &plan.sections {
        apps_of(&x.g, &mut plan.apps);
    }
    plan.header = keep
        .header
        .iter()
        .filter(|v| {
            !v.n.is_empty() && !v.g.is_empty() && !v.g.iter().any(|(c, _)| *c == 5 || *c == 105 || (330..=369).contains(c) || *c == 390)
        })
        .cloned()
        .collect();
    for r in &keep.ltypes {
        plan.ltypes.push(r.clone());
        mark(&mut plan, &handle_of(&r.g));
        apps_of(&r.g, &mut plan.apps);
    }
    for r in &keep.vports {
        plan.vports.push(r.clone());
        mark(&mut plan, &handle_of(&r.g));
        apps_of(&r.g, &mut plan.apps);
    }
    for (name, t) in &keep.tables {
        plan.tables.push((name.clone(), t.clone()));
        mark(&mut plan, &handle_of(&t.g));
        for r in &t.recs {
            mark(&mut plan, &handle_of(&r.g));
            apps_of(&r.g, &mut plan.apps);
        }
    }
    plan
}

/// What [`emit_raw`] is told.
pub struct EmitOpts<'a> {
    /// the version's string coder
    pub enc: &'a dyn Fn(&str) -> String,
    /// the owner to write (a block record, a table handle)
    pub owner: Option<&'a str>,
    /// write it on this sheet (`Some(true)`), the model (`Some(false)`), or leave the groups' 67 as they were (`None`)
    pub paper: Option<bool>,
    pub layer_ok: Option<&'a dyn Fn(&str) -> bool>,
    pub lt_ok: Option<&'a dyn Fn(&str) -> bool>,
}

impl Default for EmitOpts<'_> {
    fn default() -> Self {
        EmitOpts { enc: &identity, owner: None, paper: None, layer_ok: None, lt_ok: None }
    }
}

/// The groups of one kept record. `m(oldHex)` → the handle to write for a pointer (a kept thing: the same handle;
/// one of the writer's: its new handle), or `None` when it points at nothing that exists any more.
pub fn emit_raw(w: &mut dyn FnMut(i64, &str), item: &Rec, m: &dyn Fn(&str) -> Option<String>, o: &EmitOpts) {
    let enc = o.enc;
    let mut block: Option<String> = None;
    let mut reactors = false;
    let mut owner_done = false;
    let mut out: Vec<Pair> = Vec::with_capacity(item.g.len());
    for (c, v) in &item.g {
        if *c == 102 {
            let s = sv(v);
            if trim(&s).starts_with('{') {
                let up = s.to_uppercase();
                reactors = up.contains("REACTORS");
                block = Some(s);
            } else {
                block = None;
                reactors = false;
            }
            out.push((*c, v.clone()));
            continue;
        }
        if *c == 67 && o.paper.is_some() {
            continue;
        }
        if *c == 8
            && let Some(layer_ok) = o.layer_ok
            && !layer_ok(&sv(v))
        {
            out.push((8, V::from("0")));
            continue;
        }
        if *c == 6
            && let Some(lt_ok) = o.lt_ok
            && !lt_ok(&sv(v))
        {
            continue;
        }
        if *c == 330
            && block.is_none()
            && !owner_done
            && let Some(owner) = o.owner
        {
            owner_done = true;
            out.push((330, V::from(owner)));
            continue;
        }
        if *c == 330 && block.is_none() {
            owner_done = true;
        }
        if is_ptr(*c) {
            let hv = norm_handle(&sv(v));
            if all_zero(&hv) {
                out.push((*c, v.clone()));
                continue;
            }
            match m(&hv) {
                Some(nv) => out.push((*c, V::from(nv))),
                None => {
                    if reactors || (item.t == "DICTIONARY" && (*c == 350 || *c == 360)) {
                        if item.t == "DICTIONARY" && out.last().is_some_and(|p| p.0 == 3) {
                            out.pop();
                        }
                    } else if block.as_ref().is_some_and(|b| b.to_uppercase().contains("XDICTIONARY")) {
                        // the dictionary is gone: the 102 block is closed empty below
                    } else {
                        out.push((*c, V::from("0")));
                    }
                }
            }
            continue;
        }
        out.push((*c, v.clone()));
    }
    // an extension-dictionary block with nothing in it is not written
    let mut res: Vec<Pair> = Vec::with_capacity(out.len());
    let mut q = 0usize;
    while q < out.len() {
        let empty_block = out.get(q).is_some_and(|p| p.0 == 102 && trim(&sv(&p.1)).starts_with('{'))
            && out.get(q.saturating_add(1)).is_some_and(|n| n.0 == 102 && trim(&sv(&n.1)) == "}");
        if empty_block {
            q = q.saturating_add(2);
            continue;
        }
        if let Some(p) = out.get(q) {
            res.push(p.clone());
        }
        q = q.saturating_add(1);
    }
    w(0, &item.t);
    let mut paper_done = false;
    for (c, v) in &res {
        let text = match v {
            V::Str(s) => {
                if gtype(*c) == GroupType::Str {
                    enc(s)
                } else {
                    s.clone()
                }
            }
            V::Num(x) => {
                if gtype(*c) == GroupType::F64 {
                    double_text(*x)
                } else {
                    cc_cad::js::num_to_string(*x)
                }
            }
            other => sv(other),
        };
        w(*c, &text);
        if o.paper == Some(true) && !paper_done && *c == 100 && trim(&sv(v)) == "AcDbEntity" {
            paper_done = true;
            w(67, "1");
        }
    }
}

// ---- the keep as JSON, for doc.meta.dxfKeep (the JS keeps it plain in doc.meta.dxfKeep)

fn pairs_to_v(g: &[Pair]) -> V {
    V::Arr(g.iter().map(|(c, v)| V::Arr(vec![V::Num(jsv::i2f(*c)), v.clone()])).collect())
}

fn rec_to_v(r: &Rec) -> V {
    V::Obj(cc_io_dwg::obj! { "t" => V::from(r.t.as_str()), "g" => pairs_to_v(&r.g) })
}

fn where_to_v(w: &Where) -> V {
    match w {
        Where::Model => V::Obj(cc_io_dwg::obj! { "model" => true }),
        Where::Layout(n) => match n {
            Some(n) => V::Obj(cc_io_dwg::obj! { "layout" => V::from(n.as_str()) }),
            None => V::Obj(cc_io_dwg::obj! { "layout" => V::Null }),
        },
        Where::Block(n) => V::Obj(cc_io_dwg::obj! { "block" => V::from(n.as_str()) }),
    }
}

impl Keep {
    /// The keep as `doc.meta.dxfKeep` (the JS's plain JSON).
    pub fn to_v(&self) -> V {
        let mut o = Obj::new();
        o.set("rootH", V::from(self.root_h.as_str()));
        o.set("layerT", V::from(self.layer_t.as_str()));
        o.set("classes", V::Arr(self.classes.iter().map(|c| pairs_to_v(c)).collect()));
        o.set(
            "header",
            V::Arr(self.header.iter().map(|v| V::Obj(cc_io_dwg::obj! { "n" => V::from(v.n.as_str()), "g" => pairs_to_v(&v.g) })).collect()),
        );
        o.set(
            "recs",
            V::Arr(self.recs.iter().map(|(h, t, n)| V::Arr(vec![V::from(h.as_str()), V::from(t.as_str()), V::from(n.as_str())])).collect()),
        );
        let mut tables = Obj::new();
        for (name, t) in &self.tables {
            tables.set(
                name.to_string(),
                V::Obj(cc_io_dwg::obj! {
                    "g" => pairs_to_v(&t.g),
                    "recs" => V::Arr(t.recs.iter().map(rec_to_v).collect())
                }),
            );
        }
        o.set("tables", V::Obj(tables));
        o.set("ltypes", V::Arr(self.ltypes.iter().map(rec_to_v).collect()));
        o.set("vports", V::Arr(self.vports.iter().map(rec_to_v).collect()));
        o.set(
            "ents",
            V::Arr(
                self.ents
                    .iter()
                    .map(|e| {
                        V::Obj(cc_io_dwg::obj! {
                            "t" => V::from(e.t.as_str()),
                            "g" => pairs_to_v(&e.g),
                            "where" => where_to_v(&e.where_)
                        })
                    })
                    .collect(),
            ),
        );
        o.set("objs", V::Arr(self.objs.iter().map(rec_to_v).collect()));
        o.set(
            "sections",
            V::Arr(
                self.sections
                    .iter()
                    .map(|s| V::Obj(cc_io_dwg::obj! { "name" => V::from(s.name.as_str()), "g" => pairs_to_v(&s.g) }))
                    .collect(),
            ),
        );
        V::Obj(o)
    }

    /// `doc.meta.dxfKeep` → the keep, dropping anything malformed (the value may have come from a plain JSON load).
    pub fn from_v(v: Option<&V>) -> Option<Keep> {
        let V::Obj(o) = v? else { return None };
        let mut total = 0usize;
        let mut keep = Keep {
            root_h: jsv::s(o.get("rootH")).unwrap_or_default().to_string(),
            layer_t: jsv::s(o.get("layerT")).unwrap_or_default().to_string(),
            ..Keep::default()
        };
        if let Some(V::Arr(a)) = o.get("classes") {
            for c in a {
                if let Some(g) = pairs_of(Some(c), &mut total) {
                    keep.classes.push(g);
                }
            }
        }
        if let Some(V::Arr(a)) = o.get("header") {
            for x in a {
                let V::Obj(xo) = x else { continue };
                if let (Some(n), Some(g)) = (jsv::s(xo.get("n")), pairs_of(xo.get("g"), &mut total)) {
                    keep.header.push(Var { n: n.to_string(), g });
                }
            }
        }
        if let Some(V::Arr(a)) = o.get("recs") {
            for x in a {
                let V::Arr(t) = x else { continue };
                if let (Some(h), Some(t), Some(n)) = (jsv::s(t.first()), jsv::s(t.get(1)), jsv::s(t.get(2))) {
                    keep.recs.push((h.to_string(), t.to_string(), n.to_string()));
                }
            }
        }
        if let Some(V::Obj(tables)) = o.get("tables") {
            for (name, t) in &tables.0 {
                let V::Obj(t) = t else { continue };
                let Some(g) = pairs_of(t.get("g"), &mut total) else { continue };
                let mut recs = Vec::new();
                if let Some(V::Arr(a)) = t.get("recs") {
                    for r in a {
                        if let Some(r) = rec_of(r, &mut total) {
                            recs.push(r);
                        }
                    }
                }
                keep.tables.push((name.to_string(), Table { g, recs }));
            }
        }
        for (key, out) in [("ltypes", &mut keep.ltypes), ("vports", &mut keep.vports), ("objs", &mut keep.objs)] {
            if let Some(V::Arr(a)) = o.get(key) {
                for x in a {
                    if let Some(r) = rec_of(x, &mut total) {
                        out.push(r);
                    }
                }
            }
        }
        if let Some(V::Arr(a)) = o.get("ents") {
            for x in a {
                let V::Obj(e) = x else { continue };
                let (Some(t), Some(g)) = (jsv::s(e.get("t")), pairs_of(e.get("g"), &mut total)) else { continue };
                let where_ = match e.get("where") {
                    Some(V::Obj(w)) if w.get("block").is_some() => {
                        Where::Block(w.get("block").map_or_else(String::new, |v| jsv::to_str(Some(v))))
                    }
                    Some(V::Obj(w)) if w.get("layout").is_some() => {
                        Where::Layout(w.get("layout").and_then(|v| jsv::s(Some(v))).map(str::to_string))
                    }
                    _ => Where::Model,
                };
                keep.ents.push(Ent { t: t.to_string(), g, where_ });
            }
        }
        if let Some(V::Arr(a)) = o.get("sections") {
            for x in a {
                let V::Obj(s) = x else { continue };
                let (Some(name), Some(g)) = (jsv::s(s.get("name")), pairs_of(s.get("g"), &mut total)) else { continue };
                keep.sections.push(Section { name: name.to_string(), g });
            }
        }
        Some(keep)
    }
}

/// One kept group list from JSON; `total` bounds the whole keep.
fn pairs_of(v: Option<&V>, total: &mut usize) -> Option<Vec<Pair>> {
    let V::Arr(a) = v? else { return None };
    if total.saturating_add(a.len()) > MAX_PAIRS {
        return None;
    }
    let mut g = Vec::with_capacity(a.len());
    for p in a {
        let V::Arr(pair) = p else { return None };
        let code = jsv::fin(pair.first())?;
        let val = pair.get(1)?.clone();
        if !matches!(val, V::Str(_) | V::Num(_)) {
            return None;
        }
        g.push((jsv::i32_of(code), val));
    }
    *total = total.saturating_add(a.len());
    Some(g)
}

/// One kept record from JSON.
fn rec_of(v: &V, total: &mut usize) -> Option<Rec> {
    let V::Obj(r) = v else { return None };
    Some(Rec { t: jsv::s(r.get("t"))?.to_string(), g: pairs_of(r.get("g"), total)? })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs<'a>(src: &'a [(i32, &'a str)]) -> Vec<(f64, &'a str)> {
        src.iter().map(|(c, v)| (f64::from(*c), *v)).collect()
    }

    const NONE: &[&str] = &[];

    fn scan(src: &[(i32, &str)]) -> Option<Keep> {
        let pairs = pairs(src);
        scan_keep(&pairs, &ScanOpts { handled: &|t| matches!(t, "LINE" | "CIRCLE"), skip_types: NONE, layout_of_block: &|_| None })
    }

    #[test]
    fn keeps_an_unknown_entity_and_drops_handled_ones() {
        let k = scan(&[
            (0, "SECTION"),
            (2, "ENTITIES"),
            (0, "LINE"),
            (5, "10"),
            (8, "0"),
            (0, "MESH"),
            (5, "A0"),
            (8, "Walls"),
            (100, "AcDbSubDMesh"),
            (71, "2"),
            (0, "ENDSEC"),
            (0, "EOF"),
        ])
        .expect("has something to keep");
        assert_eq!(k.ents.len(), 1);
        let e = k.ents.first().expect("one");
        assert_eq!(e.t, "MESH");
        assert_eq!(e.where_, Where::Model);
        assert_eq!(handle_of(&e.g), "A0");
        // the kept group values: 8 is a string, 71 a number
        assert!(matches!(e.g.iter().find(|p| p.0 == 8).map(|p| &p.1), Some(V::Str(s)) if s == "Walls"));
        assert!(matches!(e.g.iter().find(|p| p.0 == 71).map(|p| &p.1), Some(V::Num(x)) if *x == 2.0));
    }

    #[test]
    fn keeps_entities_in_their_block_and_sheet() {
        let k = scan(&[
            (0, "SECTION"),
            (2, "BLOCKS"),
            (0, "BLOCK"),
            (2, "Detail"),
            (70, "0"),
            (0, "HELIX"),
            (5, "AA"),
            (8, "0"),
            (0, "ENDBLK"),
            (0, "ENDSEC"),
            (0, "SECTION"),
            (2, "ENTITIES"),
            (0, "MESH"),
            (5, "AB"),
            (67, "1"),
            (8, "0"),
            (0, "ENDSEC"),
        ])
        .expect("kept");
        let mut kinds: Vec<String> = k.ents.iter().map(|e| format!("{}:{:?}", e.t, e.where_)).collect();
        kinds.sort();
        assert_eq!(kinds, vec!["HELIX:Block(\"Detail\")".to_string(), "MESH:Layout(None)".to_string()]);
    }

    #[test]
    fn keeps_objects_classes_tables_and_the_root_dictionary() {
        let k = scan(&[
            (0, "SECTION"),
            (2, "CLASSES"),
            (0, "CLASS"),
            (1, "MESH"),
            (2, "AcDbSubDMesh"),
            (3, "ObjectDBX Classes"),
            (90, "4095"),
            (0, "ENDSEC"),
            (0, "SECTION"),
            (2, "TABLES"),
            (0, "TABLE"),
            (2, "PLOTSTYLE"),
            (5, "7"),
            (70, "1"),
            (0, "PLOTSTYLE"),
            (5, "8"),
            (2, "Normal"),
            (0, "ENDTAB"),
            (0, "ENDSEC"),
            (0, "SECTION"),
            (2, "OBJECTS"),
            (0, "DICTIONARY"),
            (5, "C"),
            (330, "0"),
            (100, "AcDbDictionary"),
            (3, "ACAD_GROUP"),
            (350, "D"),
            (3, "ACAD_MLINESTYLE"),
            (350, "E"),
            (0, "DICTIONARY"),
            (5, "D"),
            (330, "C"),
            (0, "MLINESTYLE"),
            (5, "E"),
            (330, "C"),
            (2, "Custom"),
            (0, "ENDSEC"),
        ])
        .expect("kept");
        assert_eq!(k.root_h, "C");
        assert_eq!(k.classes.len(), 1);
        assert_eq!(k.tables.len(), 1);
        assert_eq!(k.tables.first().map(|t| t.0.as_str()), Some("PLOTSTYLE"));
        assert_eq!(k.objs.len(), 3);
    }

    #[test]
    fn nothing_to_keep_is_none() {
        assert!(scan(&[(0, "SECTION"), (2, "ENTITIES"), (0, "LINE"), (5, "1"), (8, "0"), (0, "ENDSEC")]).is_none());
    }

    #[test]
    fn json_round_trip() {
        let k = scan(&[(0, "SECTION"), (2, "ENTITIES"), (0, "MESH"), (5, "A0"), (8, "Walls"), (71, "2"), (0, "ENDSEC")]).expect("kept");
        let v = k.to_v();
        let back = Keep::from_v(Some(&v)).expect("reads back");
        assert_eq!(back, k);
    }

    #[test]
    fn versions_drop_newer_types() {
        let k = scan(&[(0, "SECTION"), (2, "ENTITIES"), (0, "MESH"), (5, "A0"), (8, "0"), (0, "ENDSEC")]).expect("kept");
        let v2004 = crate::dxfver::dxf_version("2004").expect("row");
        let plan = plan_keep(Some(&k), v2004, &PlanCtx::default());
        assert_eq!(plan.ents.len(), 0);
        assert_eq!(plan.counts.newer, 1);
        let v2010 = crate::dxfver::dxf_version("2010").expect("row");
        let plan = plan_keep(Some(&k), v2010, &PlanCtx::default());
        assert_eq!(plan.ents.len(), 1);
    }

    #[test]
    fn owner_that_is_gone_drops_the_object() {
        let k = scan(&[
            (0, "SECTION"),
            (2, "OBJECTS"),
            (0, "DICTIONARY"),
            (5, "D1"),
            (330, "99"),
            (3, "KEY"),
            (350, "D2"),
            (0, "XRECORD"),
            (5, "D2"),
            (330, "D1"),
            (0, "ENDSEC"),
        ])
        .expect("kept");
        let plan = plan_keep(Some(&k), crate::dxfver::dxf_version("2018").expect("row"), &PlanCtx::default());
        assert!(plan.objs.is_empty(), "the owner 99 does not exist");
        assert!(plan.counts.dropped >= 1);
    }

    #[test]
    fn emit_renames_pointers_and_encodes_strings() {
        let g = vec![
            (0, V::from("XRECORD")),
            (5, V::from("D2")),
            (102, V::from("{ACAD_XDICTIONARY")),
            (360, V::from("F0")),
            (102, V::from("}")),
            (330, V::from("C")),
            (1, V::from("Détail")),
            (8, V::from("Walls")),
        ];
        let rec = Rec { t: "XRECORD".into(), g };
        let m = |h: &str| -> Option<String> {
            match h {
                "F0" => None,
                "C" => Some("NOD".into()),
                _ => Some(h.to_string()),
            }
        };
        let enc = |s: &str| s.to_uppercase();
        let mut out: Vec<(i64, String)> = Vec::new();
        emit_raw(&mut |c, v| out.push((c, v.to_string())), &rec, &m, &EmitOpts { enc: &enc, ..EmitOpts::default() });
        assert_eq!(out.first(), Some(&(0, "XRECORD".to_string())));
        // the empty extension-dictionary block is gone
        assert!(!out.iter().any(|(c, _)| *c == 102), "{out:?}");
        // the owner is renamed, the text encoded, the layer kept
        assert!(out.iter().any(|(c, v)| *c == 330 && v == "NOD"));
        assert!(out.iter().any(|(c, v)| *c == 1 && v == "DÉTAIL"));
        assert!(out.iter().any(|(c, v)| *c == 8 && v == "WALLS"));
    }
}
