//! `gis-import.js` — bring GIS data into a drawing (0.12.1, lane pack): the readers (shapefile, GeoJSON), what an import
//! will do as a plan, and the plan applied to the drawing in one undo step.
//!
//! Points → POINT objects (a block reference when attributes go to a block). Lines → one polyline per part. Areas → one
//! closed polyline per ring (outer rings and holes; the first point is not repeated), so a HATCH can be made from them.
//! Extended data: application `CCGIS`, one string per field `name=value` after `layer=<file layer>`. A block's attributes:
//! block `GIS_<layer>` with one invisible definition per field; lines and areas get the same block at their first point
//! and at their centre, so the values stay on the object they describe.

use std::collections::HashMap;

use cc_cad::js;
use serde_json::{Map, Value, json};

use crate::gis_geom::{Geom, Layer, Pos};
use crate::i18n::Catalog;

/// The most bytes one file may be.
pub const MAX_FILE: usize = 200 * 1024 * 1024;
/// The most layers one import may make.
pub const MAX_LAYERS: usize = 500;
/// The most characters one extended-data string may carry.
pub const MAX_XD: usize = 250;
/// The extended-data application's name.
pub const XD_APP: &str = "CCGIS";

/// A GIS import that cannot go ahead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GisImportError(pub String);

/// A coordinate system, as the small catalog here knows it. The reference's catalog is `crs-db.json`; this port carries
/// the common projected systems and WGS 84, and refuses a code it does not know (said in a note) rather than guessing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crs {
    pub code: Option<i64>,
    pub name: String,
    pub unit: &'static str,
    pub geographic: bool,
}

/// Where a source's numbers are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Src {
    Wgs84,
    Crs(Crs),
    None,
    Bad(String),
}

/// One picked file's worth of layers.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub file: String,
    pub format: String,
    pub layers: Vec<Layer>,
    pub src: Src,
    pub notes: Vec<String>,
}

/// `readGisFiles`'s result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GisFiles {
    pub sources: Vec<Source>,
    pub notes: Vec<String>,
}

fn unit_metres(u: &str) -> Option<f64> {
    match u {
        "deg" => None,
        "m" => Some(1.0),
        "ft" => Some(0.3048),
        "ftUS" => Some(1200.0 / 3937.0),
        _ => Some(1.0),
    }
}

fn mm_per_drawing_unit(lunits: f64, units: &str) -> Option<f64> {
    let u = units.to_ascii_lowercase();
    let table = match u.as_str() {
        "millimeters" => Some(1.0),
        "centimeters" => Some(10.0),
        "meters" => Some(1000.0),
        "inches" => Some(25.4),
        "feet" => Some(304.8),
        "decimeters" => Some(100.0),
        "kilometers" => Some(1_000_000.0),
        "miles" => Some(1_609_344.0),
        "yards" => Some(914.4),
        "microns" => Some(0.001),
        _ => None,
    };
    table.or(if lunits == 3.0 || lunits == 4.0 { Some(25.4) } else { None })
}

/// The catalog's entry for a code, when this port knows it.
pub fn by_code(code: i64) -> Option<Crs> {
    let utm = |zone: i64, south: bool| Crs {
        code: Some(code),
        name: format!("WGS 84 / UTM zone {zone}{}", if south { "S" } else { "N" }),
        unit: "m",
        geographic: false,
    };
    if code == 4326 {
        return Some(Crs { code: Some(4326), name: "WGS 84".into(), unit: "deg", geographic: true });
    }
    if (32601..=32660).contains(&code) {
        return Some(utm(code.saturating_sub(32600), false));
    }
    if (32701..=32760).contains(&code) {
        return Some(utm(code.saturating_sub(32700), true));
    }
    const NAMED: [(i64, &str, &str); 10] = [
        (3857, "WGS 84 / Pseudo-Mercator", "m"),
        (27700, "OSGB36 / British National Grid", "m"),
        (2154, "RGF93 v1 / Lambert-93", "m"),
        (25832, "ETRS89 / UTM zone 32N", "m"),
        (25833, "ETRS89 / UTM zone 33N", "m"),
        (26915, "NAD83 / UTM zone 15N", "m"),
        (2277, "NAD83 / Texas Central (ftUS)", "ftUS"),
        (2278, "NAD83 / Texas North Central (ftUS)", "ftUS"),
        (5514, "S-JTSK / Krovak East North", "m"),
        (3413, "WGS 84 / NSIDC Sea Ice Polar Stereographic North", "m"),
    ];
    NAMED.iter().find(|(c, _, _)| *c == code).map(|(c, name, unit)| Crs { code: Some(*c), name: (*name).into(), unit, geographic: false })
}

fn first_quoted(s: &str) -> String {
    let Some(a) = s.find('"') else { return String::new() };
    let rest = s.get(a.saturating_add(1)..).unwrap_or("");
    match rest.find('"') {
        Some(b) => rest.get(..b).unwrap_or("").to_string(),
        None => String::new(),
    }
}

/// A .prj's WKT → a system, when it names one this port can place.
fn crs_from_prj(text: &str) -> Src {
    let up = text.to_ascii_uppercase();
    let name = first_quoted(text);
    if up.trim_start().starts_with("GEOGCS") {
        return Src::Crs(Crs { code: None, name, unit: "deg", geographic: true });
    }
    if up.trim_start().starts_with("PROJCS") {
        let mut unit = "m";
        if let Some(i) = up.find("UNIT[") {
            let tail = text.get(i.saturating_add(5)..).unwrap_or("");
            let factor = tail.split(',').nth(1).and_then(|x| x.split(']').next()).and_then(|x| x.trim().parse::<f64>().ok()).unwrap_or(1.0);
            unit = if (factor - 1.0).abs() < 1e-9 {
                "m"
            } else if (factor - 0.3048).abs() < 1e-9 {
                "ft"
            } else if (factor - 1200.0 / 3937.0).abs() < 1e-9 {
                "ftUS"
            } else {
                "m"
            };
        }
        let code = up.rfind("AUTHORITY[\"EPSG\"").and_then(|i| {
            let tail = text.get(i..).unwrap_or("");
            let after = tail.split(',').nth(1)?.trim_start();
            after.trim_start_matches('"').split('"').next()?.parse::<i64>().ok()
        });
        return Src::Crs(Crs { code, name, unit, geographic: false });
    }
    Src::Bad("the .prj text is not one CadCraft reads".into())
}

/// `resolveSrc({prj, code})`.
pub fn resolve_src(prj: Option<&str>, code: Option<i64>) -> Src {
    if let Some(code) = code {
        if code == 4326 {
            return Src::Wgs84;
        }
        return match by_code(code) {
            Some(c) => Src::Crs(c),
            None => Src::Bad(format!("EPSG code {code} is not in the coordinate system list.")),
        };
    }
    if let Some(prj) = prj.filter(|p| !p.trim().is_empty()) {
        return crs_from_prj(prj);
    }
    Src::None
}

fn has_ext(name: &str, list: &[&str]) -> bool {
    let Some(dot) = name.rfind('.') else { return false };
    let ext = name.get(dot.saturating_add(1)..).unwrap_or("");
    list.iter().any(|e| ext.eq_ignore_ascii_case(e))
}

fn head_is_geojson(text: &str) -> bool {
    for t in [
        "FeatureCollection",
        "Feature",
        "Point",
        "MultiPoint",
        "LineString",
        "MultiLineString",
        "Polygon",
        "MultiPolygon",
        "GeometryCollection",
    ] {
        if text.contains(&format!("\"{t}\"")) {
            return true;
        }
    }
    false
}

/// `readGisFiles(files)`: a dropped set, a zip holding one, or a `.geojson` / `.json`.
pub fn read_gis_files(files: &[(String, Vec<u8>)], max_features: usize) -> GisFiles {
    let cat = Catalog::current();
    let mut sources: Vec<Source> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let mut flat: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, data) in files {
        if data.len() > MAX_FILE {
            notes.push(cat.t("gisimp.big", &[("file", name.clone())]));
            continue;
        }
        if has_ext(name, &["zip"]) {
            let entries = match crate::zip::unzip(data) {
                Ok(e) => e,
                Err(_) => {
                    notes.push(cat.t("gisimp.zip.bad", &[("file", name.clone())]));
                    continue;
                }
            };
            let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
            let mut total = 0usize;
            for e in entries {
                let parts: Vec<&str> = e.name.split('/').collect();
                if parts.iter().any(|p| *p == "__MACOSX" || p.starts_with('.'))
                    || !has_ext(&e.name, &["shp", "shx", "dbf", "prj", "cpg", "geojson", "json"])
                {
                    continue;
                }
                total = total.saturating_add(e.data.len());
                if total > MAX_FILE.saturating_mul(2) {
                    notes.push(cat.t("gisimp.zip.big", &[("file", name.clone())]));
                    break;
                }
                let base = e.name.rsplit('/').next().unwrap_or(&e.name);
                flat.push((format!("{stem}/{base}"), e.data));
            }
        } else {
            flat.push((name.clone(), data.clone()));
        }
    }
    let shp_files: Vec<(String, Vec<u8>)> =
        flat.iter().filter(|(n, _)| has_ext(n, &["shp", "shx", "dbf", "prj", "cpg"])).cloned().collect();
    for set in crate::shapefile::shapefile_sets(&shp_files) {
        if set.shp.is_none() {
            notes.push(cat.t(if set.dbf.is_some() { "gisimp.dbf.alone" } else { "gisimp.prj.alone" }, &[("name", set.name.clone())]));
            continue;
        }
        match crate::shapefile::read_shapefile(&set, max_features, cat) {
            Err(e) => notes.push(e.0),
            Ok(layer) => {
                let src = if layer.prj.is_some() { resolve_src(layer.prj.as_deref(), None) } else { Src::None };
                let notes_src = layer.notes.clone();
                let mut l = layer;
                l.notes = Vec::new();
                sources.push(Source {
                    file: format!("{}.shp", set.name),
                    format: "Shapefile".into(),
                    layers: vec![l],
                    src,
                    notes: notes_src,
                });
            }
        }
    }
    for (name, data) in &flat {
        if !has_ext(name, &["geojson", "json"]) {
            continue;
        }
        let head = String::from_utf8_lossy(data.get(..4096.min(data.len())).unwrap_or(&[])).into_owned();
        if has_ext(name, &["json"]) && !head_is_geojson(&head) {
            continue;
        }
        let stem = name.rsplit('/').next().unwrap_or(name).rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
        let text = String::from_utf8_lossy(data).into_owned();
        match crate::geojson::read_geojson(&text, stem, max_features) {
            Err(e) => notes.push(e.0),
            Ok(r) => {
                if r.layers.is_empty() {
                    notes.push(cat.t("gisimp.geojson.empty", &[("file", name.clone())]));
                    continue;
                }
                let src = match r.crs_code {
                    Some(c) => resolve_src(None, Some(crate::jsv::f2i(c))),
                    None => Src::Wgs84,
                };
                sources.push(Source { file: name.clone(), format: "GeoJSON".into(), layers: r.layers, src, notes: r.notes });
            }
        }
    }
    if sources.is_empty() && notes.is_empty() {
        notes.push(cat.t("gisimp.none", &[]));
    }
    GisFiles { sources, notes }
}

/// The attribute fields every layer has, each name once, in file order.
pub fn fields_of(sources: &[Source]) -> Vec<crate::gis_geom::Field> {
    let mut seen: Vec<crate::gis_geom::Field> = Vec::new();
    for s in sources {
        for l in &s.layers {
            for f in &l.fields {
                if !f.name.is_empty() && !seen.iter().any(|x| x.name == f.name) {
                    seen.push(f.clone());
                }
            }
        }
    }
    seen
}

/// What the drawing's units say one coordinate unit is worth.
pub fn unit_scale_for(crs_unit: &str, doc_meta: Option<&Value>) -> f64 {
    let lunits = doc_meta.and_then(|m| m.get("lunits")).and_then(Value::as_f64).unwrap_or(2.0);
    let units = doc_meta.and_then(|m| m.get("units")).and_then(Value::as_str).unwrap_or("");
    match (unit_metres(crs_unit), mm_per_drawing_unit(lunits, units)) {
        (Some(m), Some(per)) => (m * 1000.0) / per,
        _ => 1.0,
    }
}

/// A coordinate transformation: source (x, y) to the drawing's (x, y), or None when it cannot be projected.
pub type Transform<'a> = &'a dyn Fn(f64, f64) -> Option<(f64, f64)>;
type TransformFn<'a> = Box<dyn Fn(f64, f64) -> Option<(f64, f64)> + 'a>;

/// The options an import starts with.
#[derive(Clone)]
pub struct PlanOptions<'a> {
    /// the drawing's coordinate system: an EPSG code
    pub target: Option<i64>,
    /// the file's system when it does not say
    pub assume: Option<i64>,
    /// drawing units per coordinate unit
    pub scale: f64,
    pub shift: (f64, f64),
    /// each distinct value of this field is a layer
    pub layer_by: Option<String>,
    pub prefix: String,
    /// which attribute fields go in (None = all)
    pub fields: Option<Vec<String>>,
    /// `none` | `xdata` | `block` | `both`
    pub attrs: String,
    /// the block that carries a point's attributes: its cross, in drawing units (0 = from the data)
    pub mark_size: f64,
    /// a real coordinate transformation, when the host has one; None = identity/refuse
    pub transform: Option<Transform<'a>>,
}

impl Default for PlanOptions<'_> {
    fn default() -> Self {
        PlanOptions {
            target: None,
            assume: None,
            scale: 1.0,
            shift: (0.0, 0.0),
            layer_by: None,
            prefix: String::new(),
            fields: None,
            attrs: "xdata".into(),
            mark_size: 0.0,
            transform: None,
        }
    }
}

/// `defaultOptions(sources, doc)`.
pub fn default_options(sources: &[Source], doc_meta: Option<&Value>) -> PlanOptions<'static> {
    let first = sources.iter().find(|s| matches!(&s.src, Src::Crs(c) if !c.geographic));
    let unit = first
        .and_then(|s| match &s.src {
            Src::Crs(c) => Some(c.unit),
            _ => None,
        })
        .unwrap_or("m");
    PlanOptions { scale: unit_scale_for(unit, doc_meta), ..PlanOptions::default() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockDef {
    pub name: String,
    pub fields: Vec<String>,
    pub tags: Vec<String>,
    pub layer: String,
    pub mark: f64,
}

/// What an import will do, before anything is touched.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub items: Vec<Value>,
    /// layer name → the features it gets, in creation order
    pub layers: Vec<(String, usize)>,
    pub blocks: Vec<BlockDef>,
    pub counts: Counts,
    pub notes: Vec<String>,
    pub need_target: bool,
    pub bounds: Option<(f64, f64, f64, f64)>,
}

/// How many objects of each kind an import makes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub points: usize,
    pub lines: usize,
    pub areas: usize,
    pub rings: usize,
    pub skipped: usize,
    pub z_dropped: usize,
}

fn js_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => js::num_to_string(n.as_f64().unwrap_or(0.0)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}

fn clean_name(s: &str) -> String {
    let s: String = s.chars().map(|c| if "<>/\\\":;?*|=`,".contains(c) || (c as u32) < 0x20 { '_' } else { c }).collect();
    s.trim().chars().take(240).collect()
}

fn norm_tag(s: &str) -> String {
    let mut out = String::new();
    let mut last_us = false;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            if !last_us {
                out.push('_');
                last_us = true;
            }
        } else {
            out.push(c.to_ascii_uppercase());
            last_us = false;
        }
    }
    out.chars().take(255).collect()
}

fn unique_tags(names: &[String]) -> Vec<String> {
    let mut used: Vec<String> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let cleaned: String = n.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
        let base = {
            let t = norm_tag(&cleaned);
            if t.is_empty() { "FIELD".to_string() } else { t }
        };
        let mut tag = base.clone();
        let mut k = 2u64;
        while used.contains(&tag) {
            tag = format!("{base}_{k}");
            k = k.saturating_add(1);
        }
        used.push(tag.clone());
        out.push(tag);
    }
    out
}

enum Part {
    Pt(Pos),
    Ln(Vec<Pos>),
    Pg(Vec<Pos>, bool),
}

fn feature_parts(g: Option<&Geom>) -> Vec<Part> {
    let mut out = Vec::new();
    match g {
        Some(Geom::Pt(c)) => out.push(Part::Pt(c.clone())),
        Some(Geom::Ln(parts)) => {
            for p in parts {
                if p.len() >= 2 {
                    out.push(Part::Ln(p.clone()));
                }
            }
        }
        Some(Geom::Pg(polys)) => {
            for poly in polys {
                for (i, ring) in poly.iter().enumerate() {
                    let mut r = ring.clone();
                    if let (Some(a), Some(b)) = (r.first(), r.last())
                        && r.len() > 1
                        && a.first() == b.first()
                        && a.get(1) == b.get(1)
                    {
                        r.pop();
                    }
                    if r.len() >= 3 {
                        out.push(Part::Pg(r, i > 0));
                    }
                }
            }
        }
        None => {}
    }
    out
}

fn looks_geographic(l: &Layer) -> bool {
    let mut n = 0usize;
    for ft in &l.features {
        let pts: &[Pos] = match &ft.g {
            Some(Geom::Pt(c)) => std::slice::from_ref(c),
            Some(Geom::Ln(parts)) => parts.first().map(Vec::as_slice).unwrap_or(&[]),
            Some(Geom::Pg(polys)) => polys.first().and_then(|p| p.first()).map(Vec::as_slice).unwrap_or(&[]),
            None => &[],
        };
        for p in pts {
            if p.first().copied().unwrap_or(0.0).abs() > 180.0 || p.get(1).copied().unwrap_or(0.0).abs() > 90.0 {
                return false;
            }
            n = n.saturating_add(1);
            if n > 50 {
                return true;
            }
        }
    }
    n > 0
}

enum Mapper<'a> {
    Identity,
    Fn(TransformFn<'a>),
    Refuse,
    NeedTarget,
}

#[allow(clippy::redundant_closure)]
fn mapper_for<'a>(source: &Source, opts: &'a PlanOptions<'a>, notes: &mut Vec<String>, cat: &Catalog) -> Mapper<'a> {
    let mut src = source.src.clone();
    if matches!(src, Src::None)
        && let Some(a) = opts.assume
    {
        src = resolve_src(None, Some(a));
    }
    if let Src::Bad(why) = &src {
        notes.push(cat.t("gisimp.src.bad", &[("file", source.file.clone()), ("why", why.clone())]));
        return Mapper::Refuse;
    }
    let geographic = matches!(src, Src::Wgs84) || matches!(&src, Src::Crs(c) if c.geographic);
    let tgt = match opts.target {
        None => None,
        Some(code) => match by_code(code) {
            Some(c) => Some(c),
            None => {
                notes.push(cat.t(
                    "gisimp.src.bad",
                    &[("file", source.file.clone()), ("why", format!("EPSG code {code} is not in the coordinate system list."))],
                ));
                return Mapper::Refuse;
            }
        },
    };
    let Some(tgt) = tgt else {
        if geographic || (matches!(src, Src::None) && source.layers.iter().all(looks_geographic)) {
            notes.push(cat.t("gisimp.needtarget", &[("file", source.file.clone())]));
            return Mapper::NeedTarget;
        }
        if matches!(src, Src::None) {
            notes.push(cat.t("gisimp.src.none", &[("file", source.file.clone())]));
        }
        return Mapper::Identity;
    };
    if matches!(src, Src::None) {
        notes.push(cat.t("gisimp.src.none.target", &[("file", source.file.clone())]));
        return Mapper::Identity;
    }
    if let Some(f) = opts.transform {
        return Mapper::Fn(Box::new(move |x, y| f(x, y)));
    }
    let same = match (&src, &tgt) {
        (Src::Crs(a), b) => a.code.is_some() && a.code == b.code,
        _ => false,
    };
    if same {
        return Mapper::Identity;
    }
    notes.push(cat.t("gisimp.conv.unsupported", &[("file", source.file.clone()), ("to", tgt.name.clone())]));
    Mapper::Refuse
}

/// `planImport(sources, options)`: what an import will make. Nothing is touched.
pub fn plan_import(sources: &[Source], options: &PlanOptions<'_>) -> Plan {
    let cat = Catalog::current();
    let mut notes: Vec<String> = Vec::new();
    let mut items: Vec<Value> = Vec::new();
    let mut layers: Vec<(String, usize)> = Vec::new();
    let mut blocks: HashMap<String, BlockDef> = HashMap::new();
    let mut block_order: Vec<String> = Vec::new();
    let mut counts = Counts::default();
    let mut bounds = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut need_target = false;
    let wanted: Option<Vec<String>> = options.fields.clone();
    let mode = if ["none", "xdata", "block", "both"].contains(&options.attrs.as_str()) { options.attrs.clone() } else { "xdata".into() };
    let to_xd = mode == "xdata" || mode == "both";
    let to_block = mode == "block" || mode == "both";
    for source in sources {
        notes.extend(source.notes.iter().cloned());
        let mapper = match mapper_for(source, options, &mut notes, cat) {
            Mapper::NeedTarget => {
                need_target = true;
                continue;
            }
            Mapper::Refuse => continue,
            m => m,
        };
        let k = options.scale;
        let (dx, dy) = options.shift;
        for layer in &source.layers {
            let names: Vec<String> =
                layer.fields.iter().map(|f| f.name.clone()).filter(|n| wanted.as_ref().is_none_or(|w| w.contains(n))).collect();
            if layer.has_z {
                counts.z_dropped = counts.z_dropped.saturating_add(1);
            }
            let base = {
                let b = clean_name(&layer.name);
                if b.is_empty() { "GIS".to_string() } else { b }
            };
            let mut overflow = false;
            for ft in &layer.features {
                let parts = feature_parts(ft.g.as_ref());
                if parts.is_empty() {
                    counts.skipped = counts.skipped.saturating_add(1);
                    continue;
                }
                let lname = if let Some(by) = &options.layer_by {
                    let raw = js_text(ft.p.get(by)).trim().to_string();
                    let raw = if raw.is_empty() { cat.t("gisimp.blank", &[]) } else { raw };
                    let mut l = clean_name(&format!("{}{raw}", options.prefix));
                    if !layers.iter().any(|(n, _)| *n == l) && layers.len() >= MAX_LAYERS {
                        l = clean_name(&format!("{}{base}", options.prefix));
                        overflow = true;
                    }
                    l
                } else {
                    clean_name(&format!("{}{base}", options.prefix))
                };
                let lname = if lname.is_empty() { "0".to_string() } else { lname };
                match layers.iter_mut().find(|(n, _)| *n == lname) {
                    Some((_, c)) => *c = c.saturating_add(1),
                    None => layers.push((lname.clone(), 1)),
                }
                let values: Vec<(String, String)> = names.iter().map(|n| (n.clone(), js_text(ft.p.get(n)))).collect();
                let xd = if to_xd && !values.is_empty() {
                    let mut rows: Vec<Value> = vec![json!([1000, clip(&format!("layer={}", layer.name), MAX_XD)])];
                    for (n, v) in &values {
                        if !v.is_empty() {
                            rows.push(json!([1000, clip(&format!("{n}={v}"), MAX_XD)]));
                        }
                    }
                    Some(json!({ XD_APP: rows }))
                } else {
                    None
                };
                let bname = if to_block && !names.is_empty() {
                    Some(
                        format!("GIS_{}", clean_name(&layer.name).split_whitespace().collect::<Vec<_>>().join("_"))
                            .chars()
                            .take(208)
                            .collect::<String>(),
                    )
                } else {
                    None
                };
                if let Some(bn) = &bname
                    && !blocks.contains_key(bn)
                {
                    let tags = unique_tags(&names);
                    block_order.push(bn.clone());
                    blocks.insert(bn.clone(), BlockDef { name: bn.clone(), fields: names.clone(), tags, layer: lname.clone(), mark: 0.0 });
                }
                let attrs = bname.as_ref().and_then(|bn| blocks.get(bn)).map(|b| {
                    let mut m = Map::new();
                    for (i, tag) in b.tags.iter().enumerate() {
                        m.insert(
                            tag.clone(),
                            Value::String(names.get(i).and_then(|n| ft.p.get(n)).map(|v| js_text(Some(v))).unwrap_or_default()),
                        );
                    }
                    Value::Object(m)
                });
                let mut counted = false;
                for part in parts {
                    let raw: Vec<Pos> = match &part {
                        Part::Pt(p) => vec![p.clone()],
                        Part::Ln(p) => p.clone(),
                        Part::Pg(p, _) => p.clone(),
                    };
                    let mut pts: Vec<(f64, f64)> = Vec::new();
                    let mut bad = false;
                    for q in &raw {
                        let xy = match &mapper {
                            Mapper::Identity => Some((q.first().copied().unwrap_or(0.0), q.get(1).copied().unwrap_or(0.0))),
                            Mapper::Fn(f) => f(q.first().copied().unwrap_or(0.0), q.get(1).copied().unwrap_or(0.0)),
                            _ => None,
                        };
                        let Some((x, y)) = xy else {
                            bad = true;
                            break;
                        };
                        let (x, y) = (x * k + dx, y * k + dy);
                        if !x.is_finite() || !y.is_finite() {
                            bad = true;
                            break;
                        }
                        pts.push((x, y));
                    }
                    if bad {
                        counts.skipped = counts.skipped.saturating_add(1);
                        continue;
                    }
                    for (x, y) in &pts {
                        bounds.0 = bounds.0.min(*x);
                        bounds.1 = bounds.1.min(*y);
                        bounds.2 = bounds.2.max(*x);
                        bounds.3 = bounds.3.max(*y);
                    }
                    let is_pg = matches!(&part, Part::Pg(_, _));
                    let is_hole = matches!(&part, Part::Pg(_, true));
                    match part {
                        Part::Pt(_) => {
                            counts.points = counts.points.saturating_add(1);
                            let (x, y) = pts.first().copied().unwrap_or((0.0, 0.0));
                            if let Some(bn) = &bname {
                                let mut item =
                                    json!({ "type": "insert", "layer": lname, "block": bn, "x": x, "y": y, "sx": 1, "sy": 1, "rot": 0 });
                                if let Some(o) = item.as_object_mut() {
                                    if let Some(a) = &attrs {
                                        o.insert("attrs".into(), a.clone());
                                    }
                                    if let Some(x) = &xd {
                                        o.insert("xd".into(), x.clone());
                                    }
                                }
                                items.push(item);
                            } else {
                                let mut item = json!({ "type": "point", "layer": lname, "x": x, "y": y });
                                if let Some(o) = item.as_object_mut()
                                    && let Some(x) = &xd
                                {
                                    o.insert("xd".into(), x.clone());
                                }
                                items.push(item);
                            }
                        }
                        Part::Ln(_) | Part::Pg(_, _) => {
                            if !is_pg {
                                counts.lines = counts.lines.saturating_add(1);
                            } else {
                                counts.rings = counts.rings.saturating_add(1);
                                if !counted {
                                    counts.areas = counts.areas.saturating_add(1);
                                    counted = true;
                                }
                            }
                            let pts_v: Vec<Value> = pts.iter().map(|(x, y)| json!({ "x": x, "y": y, "b": 0 })).collect();
                            let mut item = json!({ "type": "poly", "layer": lname, "pts": pts_v, "closed": is_pg });
                            if let Some(o) = item.as_object_mut()
                                && let Some(x) = &xd
                            {
                                o.insert("xd".into(), x.clone());
                            }
                            items.push(item);
                            if let Some(bn) = &bname
                                && !is_hole
                                && !pts.is_empty()
                            {
                                let c = if is_pg {
                                    let n = pts.len() as f64;
                                    (pts.iter().map(|q| q.0).sum::<f64>() / n, pts.iter().map(|q| q.1).sum::<f64>() / n)
                                } else {
                                    pts.first().copied().unwrap_or((0.0, 0.0))
                                };
                                let mut item = json!({ "type": "insert", "layer": lname, "block": bn, "x": c.0, "y": c.1, "sx": 1, "sy": 1, "rot": 0 });
                                if let Some(o) = item.as_object_mut()
                                    && let Some(a) = &attrs
                                {
                                    o.insert("attrs".into(), a.clone());
                                }
                                items.push(item);
                            }
                        }
                    }
                }
            }
            if overflow {
                notes.push(cat.t("gisimp.layers.cap", &[("n", MAX_LAYERS.to_string())]));
            }
        }
    }
    let have = bounds.0.is_finite();
    let size = if have { (bounds.2 - bounds.0).max(bounds.3 - bounds.1) } else { 0.0 };
    let mark = if options.mark_size > 0.0 {
        options.mark_size
    } else if size > 0.0 {
        size / 200.0
    } else {
        1.0
    };
    let blocks: Vec<BlockDef> = block_order.iter().filter_map(|n| blocks.get(n).map(|b| BlockDef { mark, ..b.clone() })).collect();
    if counts.z_dropped > 0 {
        notes.push(cat.t("gisimp.z.dropped", &[]));
    }
    if counts.skipped > 0 {
        notes.push(cat.t("gisimp.skipped", &[("n", counts.skipped.to_string())]));
    }
    Plan { items, layers, blocks, counts, notes, need_target, bounds: if have { Some(bounds) } else { None } }
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// `applyImport(doc, plan)`: one `doc.change` — the layers, the attribute blocks, every object.
pub fn apply_import(doc: &mut cc_cad::Doc, plan: &Plan) -> Result<(usize, usize, usize), String> {
    if plan.items.is_empty() {
        return Ok((0, 0, 0));
    }
    let layer_names: Vec<String> = plan.layers.iter().map(|(n, _)| n.clone()).collect();
    let blocks: Vec<cc_cad::Block> = plan
        .blocks
        .iter()
        .map(|b| {
            let h = b.mark / 2.0;
            let defs: Vec<Value> = b
                .tags
                .iter()
                .enumerate()
                .map(|(i, tag)| {
                    json!({
                        "tag": tag,
                        "prompt": b.fields.get(i).cloned().unwrap_or_default(),
                        "def": "",
                        "x": 0.0,
                        "y": -b.mark * 0.2 * (i as f64 + 1.0),
                        "h": (b.mark * 0.2).max(1e-6),
                        "rot": 0.0, "ha": "left", "va": "baseline", "wf": 1.0,
                        "layer": b.layer.clone(), "color": null, "invisible": true
                    })
                })
                .collect();
            cc_cad::Block::from_value(&json!({
                "name": b.name,
                "base": { "x": 0, "y": 0 },
                "entities": [
                    { "type": "line", "layer": "0", "color": null, "x1": -h, "y1": 0, "x2": h, "y2": 0 },
                    { "type": "line", "layer": "0", "color": null, "x1": 0, "y1": -h, "x2": 0, "y2": h }
                ],
                "attdefs": defs
            }))
        })
        .collect();
    let items: Vec<cc_cad::Entity> = plan.items.iter().map(cc_cad::Entity::from_value).collect();
    let added = {
        let mut n = 0usize;
        doc.change("GISIMPORT", |d| {
            for name in &layer_names {
                if !d.layers.contains_key(name) {
                    d.add_layer(&json!({ "name": name }));
                }
            }
            for b in &blocks {
                d.define_block(b)?;
            }
            for e in &items {
                d.add(e.clone())?;
                n = n.saturating_add(1);
            }
            Ok(())
        })
        .map_err(|e| format!("{e:?}"))?;
        n
    };
    Ok((added, layer_names.len(), blocks.len()))
}

/// `runImport(doc, sources, options)`.
pub fn run_import(doc: &mut cc_cad::Doc, sources: &[Source], options: &PlanOptions<'_>) -> Result<(Plan, (usize, usize, usize)), String> {
    let plan = plan_import(sources, options);
    if plan.need_target {
        return Ok((plan, (0, 0, 0)));
    }
    let n = apply_import(doc, &plan)?;
    Ok((plan, n))
}
