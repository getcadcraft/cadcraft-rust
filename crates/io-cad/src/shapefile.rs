//! `shapefile.js` — ESRI shapefiles (.shp + .shx + .dbf + .prj + .cpg) read (the drawing's GIS import), and the dBase
//! table beside them.
//!
//! Types Point, MultiPoint, PolyLine, Polygon and their Z and M variants (M dropped; a multipoint becomes one feature
//! per point); MultiPatch is refused. Polygon rings by the shapefile rule (clockwise outer, counter-clockwise holes).
//! Every count and offset is checked against the file; a bad record stops the read with a message naming it.

use encoding_rs::Encoding;
use serde_json::{Map, Value};

use crate::gis_geom::{Feature, Field, Geom, Layer, Pos, polygons_from_rings};
use crate::i18n::Catalog;

/// The most records one shapefile is read for.
pub const MAX_FEATURES: usize = 500_000;
const NODATA: f64 = -1e38;

/// A shapefile that cannot be read: the English message says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShpError(pub String);

/// The files of one set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShpSet {
    pub name: String,
    pub shp: Option<Vec<u8>>,
    pub shx: Option<Vec<u8>>,
    pub dbf: Option<Vec<u8>>,
    pub prj: Option<Vec<u8>>,
    pub cpg: Option<Vec<u8>>,
}

/// `shapefileSets(files)`: group files by name (case-blind; `.SHP` and `.shp` alike).
pub fn shapefile_sets(files: &[(String, Vec<u8>)]) -> Vec<ShpSet> {
    let mut keys: Vec<String> = Vec::new();
    let mut sets: Vec<ShpSet> = Vec::new();
    for (name, data) in files {
        let Some(dot) = name.rfind('.') else { continue };
        let ext = name.get(dot.saturating_add(1)..).unwrap_or("").to_ascii_lowercase();
        if !matches!(ext.as_str(), "shp" | "shx" | "dbf" | "prj" | "cpg") {
            continue;
        }
        let stem = name.get(..dot).unwrap_or("");
        let base = stem.rsplit('/').next().unwrap_or(stem).to_string();
        let key = stem.to_lowercase();
        let i = match keys.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                keys.push(key);
                sets.push(ShpSet { name: base, ..ShpSet::default() });
                sets.len().saturating_sub(1)
            }
        };
        let Some(s) = sets.get_mut(i) else { continue };
        match ext.as_str() {
            "shp" => s.shp = Some(data.clone()),
            "shx" => s.shx = Some(data.clone()),
            "dbf" => s.dbf = Some(data.clone()),
            "prj" => s.prj = Some(data.clone()),
            _ => s.cpg = Some(data.clone()),
        }
    }
    sets
}

fn i32be(b: &[u8], at: usize) -> i64 {
    let g = |i: usize| b.get(i).copied().unwrap_or(0);
    i64::from(i32::from_be_bytes([g(at), g(at.saturating_add(1)), g(at.saturating_add(2)), g(at.saturating_add(3))]))
}
fn i32le(b: &[u8], at: usize) -> i64 {
    let g = |i: usize| b.get(i).copied().unwrap_or(0);
    i64::from(i32::from_le_bytes([g(at), g(at.saturating_add(1)), g(at.saturating_add(2)), g(at.saturating_add(3))]))
}
fn f64le(b: &[u8], at: usize) -> f64 {
    let mut a = [0u8; 8];
    for (i, slot) in a.iter_mut().enumerate() {
        *slot = b.get(at.saturating_add(i)).copied().unwrap_or(0);
    }
    f64::from_le_bytes(a)
}

fn kind_of(t: i64) -> Option<&'static str> {
    Some(match t {
        0 => "null",
        1 | 8 | 11 | 18 | 21 | 28 => "pt",
        3 | 13 | 23 => "ln",
        5 | 15 | 25 => "pg",
        31 => "patch",
        _ => return None,
    })
}

fn z_type(t: i64) -> bool {
    matches!(t, 11 | 13 | 15 | 18)
}

// ---------------------------------------------------------------------------- the .dbf

fn cpg_label(text: &str) -> Option<String> {
    let l = text.trim().to_ascii_lowercase();
    if l.is_empty() {
        return None;
    }
    if l == "utf8" || l == "utf-8" || l == "65001" {
        return Some("utf-8".into());
    }
    let rest = l.strip_prefix("ansi").map(str::trim_start).unwrap_or(&l);
    let rest2 = rest.strip_prefix("cp").or_else(|| rest.strip_prefix("windows-")).or_else(|| rest.strip_prefix("windows")).unwrap_or(rest);
    if rest2.len() == 4 && rest2.starts_with("125") && rest2.as_bytes().get(3).is_some_and(|c| (b'0'..=b'8').contains(c)) {
        return Some(format!("windows-{rest2}"));
    }
    let r = l.strip_prefix("iso-").or_else(|| l.strip_prefix("iso")).unwrap_or(&l);
    if let Some(r) = r.strip_prefix("8859") {
        let d = r.strip_prefix('-').unwrap_or(r);
        if (1..=2).contains(&d.len()) && d.bytes().all(|c| c.is_ascii_digit()) {
            return Some(format!("iso-8859-{d}"));
        }
    }
    let s = l.strip_prefix("cp").unwrap_or(&l);
    match s {
        "866" => Some("ibm866".into()),
        "936" | "gbk" | "gb2312" => Some("gbk".into()),
        "950" | "big5" => Some("big5".into()),
        "932" | "shift_jis" | "shiftjis" => Some("shift_jis".into()),
        "949" | "euc-kr" | "euckr" => Some("euc-kr".into()),
        _ if l == "koi8r" || l == "koi8-r" => Some("koi8-r".into()),
        _ => None,
    }
}

fn ldid(b: u8) -> Option<&'static str> {
    Some(match b {
        0x57 | 0x03 => "windows-1252",
        0xc8 => "windows-1250",
        0xc9 => "windows-1251",
        0xcb => "windows-1253",
        0xca => "windows-1254",
        0x7d => "windows-1255",
        0x7e => "windows-1256",
        0x4d => "gbk",
        0x4e => "euc-kr",
        0x4f => "big5",
        0x13 => "shift_jis",
        0x26 => "ibm866",
        _ => return None,
    })
}

fn u8_at(b: &[u8], at: usize) -> u8 {
    b.get(at).copied().unwrap_or(0)
}
fn u16le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([u8_at(b, at), u8_at(b, at.saturating_add(1))])
}
fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([u8_at(b, at), u8_at(b, at.saturating_add(1)), u8_at(b, at.saturating_add(2)), u8_at(b, at.saturating_add(3))])
}

fn blank(b: &[u8], s: usize, e: usize) -> bool {
    (s..e).all(|i| matches!(b.get(i), Some(32 | 0) | None))
}

fn latin_trim(b: &[u8], s: usize, e: usize) -> String {
    let t: String = b.get(s..e.min(b.len())).unwrap_or(&[]).iter().map(|&c| char::from(c)).collect();
    t.trim().to_string()
}

fn strip_controls(s: &str) -> String {
    s.chars().map(|c| if (c as u32) < 0x20 || c == '\u{7f}' { ' ' } else { c }).collect()
}

/// The result of `readDbf`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dbf {
    pub fields: Vec<Field>,
    pub records: Vec<Map<String, Value>>,
    pub notes: Vec<String>,
}

fn read_dbf(b: &[u8], cpg: Option<&str>, max: usize, cat: &Catalog) -> Result<Dbf, ShpError> {
    let mut notes = Vec::new();
    if b.len() < 33 {
        return Err(ShpError("the .dbf (attribute table) is too short to be one".into()));
    }
    let n = u32le(b, 4);
    let hlen = usize::from(u16le(b, 8));
    let rlen = usize::from(u16le(b, 10));
    if hlen < 33 || hlen > b.len() || rlen < 1 {
        return Err(ShpError("the .dbf header is damaged".into()));
    }
    let mut enc: Option<String> = cpg.and_then(cpg_label);
    if let Some(c) = cpg
        && !c.trim().is_empty()
        && enc.is_none()
    {
        notes.push(format!("The .cpg names an encoding CivilCraft does not know (\"{}\"); the text was read as Windows-1252.", c.trim()));
    }
    if enc.is_none()
        && let Some(l) = ldid(u8_at(b, 29))
    {
        enc = Some(l.into());
    }
    struct Def {
        name: String,
        ty: &'static str,
        dbf_type: char,
        length: u8,
        off: usize,
    }
    let mut defs: Vec<Def> = Vec::new();
    let mut raw_names: Vec<Vec<u8>> = Vec::new();
    let mut off = 1usize;
    let mut p = 32usize;
    while p.saturating_add(32) <= hlen && u8_at(b, p) != 0x0d {
        let mut e = p;
        while e < p.saturating_add(11) && u8_at(b, e) != 0 {
            e = e.saturating_add(1);
        }
        raw_names.push(b.get(p..e).unwrap_or(&[]).to_vec());
        let ft = char::from(u8_at(b, p.saturating_add(11)));
        let len = u8_at(b, p.saturating_add(16));
        let ty = match ft {
            'N' | 'F' => "number",
            'L' => "bool",
            'D' => "date",
            _ => "text",
        };
        defs.push(Def { name: String::new(), ty, dbf_type: ft, length: len, off });
        off = off.saturating_add(usize::from(len));
        if defs.len() > 2046 {
            return Err(ShpError("the .dbf lists too many fields".into()));
        }
        p = p.saturating_add(32);
    }
    if off > rlen {
        return Err(ShpError("the .dbf fields do not fit its record length (damaged)".into()));
    }
    let avail = b.len().saturating_sub(hlen).checked_div(rlen).unwrap_or(0);
    let mut count = usize::try_from(n).unwrap_or(usize::MAX);
    if count > avail {
        count = avail;
        notes.push(format!("The .dbf says it has {n} records but holds {avail} (cut short); the rest have no attributes."));
    }
    if count > max {
        count = max;
        notes.push(format!("Only the first {max} attribute records were read."));
    }
    if enc.is_none() {
        let end = hlen.saturating_add(count.saturating_mul(rlen).min(4_000_000)).min(b.len());
        let sample = b.get(hlen..end).unwrap_or(&[]);
        let utf = std::str::from_utf8(sample).is_ok() && std::str::from_utf8(b.get(32..hlen).unwrap_or(&[])).is_ok();
        enc = Some(if utf { "utf-8" } else { "windows-1252" }.into());
        if !utf {
            notes.push("The .dbf names no encoding (no .cpg); its text was read as Windows-1252.".into());
        }
    }
    let label = enc.unwrap_or_else(|| "windows-1252".into());
    let dec: &'static Encoding = Encoding::for_label(label.as_bytes()).unwrap_or(encoding_rs::WINDOWS_1252);
    let mut seen: Vec<String> = Vec::new();
    for (i, r) in raw_names.iter().enumerate() {
        let d = dec.decode_with_bom_removal(r).0.into_owned();
        let mut nm = strip_controls(&d).trim().chars().take(64).collect::<String>();
        if nm.is_empty() {
            nm = format!("FIELD{}", i.saturating_add(1));
        }
        let mut k = nm.clone();
        let mut j = 1u64;
        while seen.contains(&k) {
            k = format!("{nm}_{j}");
            j = j.saturating_add(1);
        }
        seen.push(k.clone());
        if let Some(f) = defs.get_mut(i) {
            f.name = k;
        }
    }
    let fields: Vec<Field> = defs.iter().map(|f| Field { name: f.name.clone(), ty: f.ty.to_string() }).collect();
    let mut records = Vec::new();
    let mut deleted = 0usize;
    let mut memo = false;
    for r in 0..count {
        let p = hlen.saturating_add(r.saturating_mul(rlen));
        if u8_at(b, p) == 0x2a {
            deleted = deleted.saturating_add(1);
            continue;
        }
        if u8_at(b, p) == 0x1a {
            break;
        }
        let mut o = Map::new();
        for f in &defs {
            let s = p.saturating_add(f.off);
            let e = s.saturating_add(usize::from(f.length));
            if f.dbf_type == 'M' {
                memo = true;
                o.insert(f.name.clone(), Value::Null);
                continue;
            }
            if blank(b, s, e) {
                o.insert(f.name.clone(), Value::Null);
                continue;
            }
            let v = match f.ty {
                "number" => {
                    let lt = latin_trim(b, s, e).replacen(',', ".", 1);
                    match lt.parse::<f64>() {
                        Ok(x) if x.is_finite() && !lt.is_empty() => serde_json::Number::from_f64(x).map_or(Value::Null, Value::Number),
                        _ => Value::Null,
                    }
                }
                "bool" => match char::from(u8_at(b, s)) {
                    'T' | 't' | 'Y' | 'y' => Value::Bool(true),
                    'F' | 'f' | 'N' | 'n' => Value::Bool(false),
                    _ => Value::Null,
                },
                "date" => {
                    let lt = latin_trim(b, s, e);
                    if lt.len() == 8 && lt.bytes().all(|c| c.is_ascii_digit()) {
                        Value::String(format!(
                            "{}-{}-{}",
                            lt.get(0..4).unwrap_or(""),
                            lt.get(4..6).unwrap_or(""),
                            lt.get(6..).unwrap_or("")
                        ))
                    } else {
                        Value::Null
                    }
                }
                _ => {
                    let d = dec.decode_with_bom_removal(b.get(s..e.min(b.len())).unwrap_or(&[])).0.into_owned();
                    Value::String(strip_controls(&d).trim().to_string())
                }
            };
            o.insert(f.name.clone(), v);
        }
        records.push(o);
    }
    if deleted > 0 {
        notes.push(format!("{deleted} deleted records were left out."));
    }
    if memo {
        notes.push("Memo fields (stored in a separate .dbt file) were not read.".into());
    }
    let _ = cat;
    Ok(Dbf { fields, records, notes })
}

// ---------------------------------------------------------------------------- the .shp

enum Shape {
    Null,
    One(Geom),
    Many(Vec<Geom>),
}

fn z_ok(v: f64) -> bool {
    v.is_finite() && v > NODATA
}

fn read_shape(b: &[u8], s: usize, e: usize, st: i64) -> Result<Shape, ()> {
    if st == 0 {
        return Ok(Shape::Null);
    }
    let z = z_type(st);
    let bad = |s: usize, e: usize| s > e;
    if matches!(st, 1 | 11 | 21) {
        if bad(s.saturating_add(20), e) {
            return Err(());
        }
        let (x, y) = (f64le(b, s.saturating_add(4)), f64le(b, s.saturating_add(12)));
        if !x.is_finite() || !y.is_finite() {
            return Ok(Shape::Null);
        }
        if z && s.saturating_add(28) <= e && z_ok(f64le(b, s.saturating_add(20))) {
            return Ok(Shape::One(Geom::Pt(vec![x, y, f64le(b, s.saturating_add(20))])));
        }
        return Ok(Shape::One(Geom::Pt(vec![x, y])));
    }
    if matches!(st, 8 | 18 | 28) {
        if bad(s.saturating_add(40), e) {
            return Err(());
        }
        let n = i32le(b, s.saturating_add(36));
        if n < 0 || s.saturating_add(40).saturating_add(usize::try_from(n).unwrap_or(usize::MAX).saturating_mul(16)) > e {
            return Err(());
        }
        let zs = s.saturating_add(40).saturating_add(usize::try_from(n).unwrap_or(0).saturating_mul(16)).saturating_add(16);
        let hz = z && zs.saturating_add(usize::try_from(n).unwrap_or(0).saturating_mul(8)) <= e;
        let mut out = Vec::new();
        for i in 0..usize::try_from(n).unwrap_or(0) {
            let x = f64le(b, s.saturating_add(40).saturating_add(i.saturating_mul(16)));
            let y = f64le(b, s.saturating_add(48).saturating_add(i.saturating_mul(16)));
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let zz = if hz { Some(f64le(b, zs.saturating_add(i.saturating_mul(8)))) } else { None };
            out.push(Geom::Pt(match zz {
                Some(zz) if z_ok(zz) => vec![x, y, zz],
                _ => vec![x, y],
            }));
        }
        return Ok(if out.is_empty() { Shape::Null } else { Shape::Many(out) });
    }
    if bad(s.saturating_add(44), e) {
        return Err(());
    }
    let np = i32le(b, s.saturating_add(36));
    let n = i32le(b, s.saturating_add(40));
    if np < 0 || n < 0 || np > n.saturating_add(1) {
        return Err(());
    }
    let (npu, nu) = (usize::try_from(np).unwrap_or(usize::MAX), usize::try_from(n).unwrap_or(usize::MAX));
    if s.saturating_add(44).saturating_add(npu.saturating_mul(4)).saturating_add(nu.saturating_mul(16)) > e {
        return Err(());
    }
    let ps = s.saturating_add(44);
    let pts = ps.saturating_add(npu.saturating_mul(4));
    let zs = pts.saturating_add(nu.saturating_mul(16)).saturating_add(16);
    let hz = z && zs.saturating_add(nu.saturating_mul(8)) <= e;
    let mut starts: Vec<usize> = Vec::with_capacity(npu);
    for i in 0..npu {
        let k = i32le(b, ps.saturating_add(i.saturating_mul(4)));
        if k < 0
            || usize::try_from(k).unwrap_or(usize::MAX) > nu
            || (i > 0 && starts.get(i.saturating_sub(1)).is_some_and(|p| usize::try_from(k).unwrap_or(0) < *p))
        {
            return Err(());
        }
        starts.push(usize::try_from(k).unwrap_or(0));
    }
    let mut parts: Vec<Vec<Pos>> = Vec::new();
    for i in 0..npu {
        let a = starts.get(i).copied().unwrap_or(0);
        let b_end = starts.get(i.saturating_add(1)).copied().unwrap_or(nu);
        let mut part: Vec<Pos> = Vec::new();
        for k in a..b_end {
            let x = f64le(b, pts.saturating_add(k.saturating_mul(16)));
            let y = f64le(b, pts.saturating_add(k.saturating_mul(16)).saturating_add(8));
            if !x.is_finite() || !y.is_finite() {
                continue;
            }
            let zz = if hz { Some(f64le(b, zs.saturating_add(k.saturating_mul(8)))) } else { None };
            part.push(match zz {
                Some(zz) if z_ok(zz) => vec![x, y, zz],
                _ => vec![x, y],
            });
        }
        parts.push(part);
    }
    if matches!(st, 3 | 13 | 23) {
        let c: Vec<Vec<Pos>> = parts.into_iter().filter(|q| q.len() >= 2).collect();
        return Ok(if c.is_empty() { Shape::Null } else { Shape::One(Geom::Ln(c)) });
    }
    let rings: Vec<Vec<Pos>> = parts.into_iter().map(crate::gis_geom::close_ring).filter(|r| r.len() >= 4).collect();
    let polys = polygons_from_rings(rings);
    Ok(if polys.is_empty() { Shape::Null } else { Shape::One(Geom::Pg(polys)) })
}

/// `readShapefile(set, { maxFeatures })`.
pub fn read_shapefile(set: &ShpSet, max_features: usize, cat: &Catalog) -> Result<Layer, ShpError> {
    let name = if set.name.is_empty() { "shapefile" } else { set.name.as_str() };
    let Some(b) = set.shp.as_deref() else {
        return Err(ShpError(cat.t("shp.noshp", &[("name", name.into())])));
    };
    let mut notes: Vec<String> = Vec::new();
    if b.len() < 100 {
        return Err(ShpError(cat.t("shp.short", &[("name", name.into())])));
    }
    if i32be(b, 0) != 9994 || i32le(b, 28) != 1000 {
        return Err(ShpError(cat.t("shp.header", &[("name", name.into())])));
    }
    let declared = i32be(b, 24).saturating_mul(2);
    if declared > i64::try_from(b.len()).unwrap_or(i64::MAX) {
        notes.push(cat.t("shp.declared", &[("name", name.into())]));
    }
    let end = if declared > 100 { usize::try_from(declared).unwrap_or(b.len()).min(b.len()) } else { b.len() };
    let ty = i32le(b, 32);
    let Some(kind) = kind_of(ty) else {
        return Err(ShpError(cat.t("shp.type", &[("name", name.into()), ("type", ty.to_string())])));
    };
    if kind == "patch" {
        return Err(ShpError(cat.t("shp.patch", &[("name", name.into())])));
    }
    let mut shapes: Vec<Shape> = Vec::new();
    let mut p = 100usize;
    let mut multi = false;
    let mut m_dropped = false;
    let mut rec = 0usize;
    let mut guessed: Option<i64> = if kind == "null" { None } else { Some(ty) };
    while p.saturating_add(8) <= end {
        let len = i32be(b, p.saturating_add(4)).saturating_mul(2);
        let s = p.saturating_add(8);
        let e = i64::try_from(s).unwrap_or(i64::MAX).saturating_add(len);
        rec = rec.saturating_add(1);
        if len < 4 || e > i64::try_from(end).unwrap_or(i64::MAX) {
            if e > i64::try_from(end).unwrap_or(i64::MAX) && len >= 4 {
                notes.push(cat.t("shp.cut", &[("name", name.into()), ("rec", rec.to_string())]));
                break;
            }
            return Err(ShpError(cat.t("shp.len", &[("name", name.into()), ("rec", rec.to_string())])));
        }
        let e = usize::try_from(e).unwrap_or(end);
        let st = i32le(b, s);
        let st_kind = kind_of(st);
        if st != 0 && st != ty && ty != 0 && st_kind != kind_of(ty) {
            return Err(ShpError(cat.t("shp.other", &[("name", name.into()), ("rec", rec.to_string())])));
        }
        if st != 0 && guessed.is_none() {
            guessed = Some(st);
        }
        if matches!(st, 21 | 23 | 25 | 28) || z_type(st) {
            m_dropped = m_dropped || matches!(st, 21 | 23 | 25 | 28);
        }
        match read_shape(b, s, e, st) {
            Ok(v) => shapes.push(v),
            Err(()) => return Err(ShpError(cat.t("shp.bad", &[("name", name.into()), ("rec", rec.to_string())]))),
        }
        if matches!(st, 8 | 18 | 28) {
            multi = true;
        }
        p = e;
        if shapes.len() > max_features {
            break;
        }
    }
    let st0 = guessed.unwrap_or(ty);
    let geom = match kind_of(st0) {
        Some("ln") => "ln",
        Some("pg") => "pg",
        _ => "pt",
    };
    let mut fields: Vec<Field> = Vec::new();
    let mut records: Vec<Map<String, Value>> = Vec::new();
    if let Some(dbf) = set.dbf.as_deref() {
        let cpg = set.cpg.as_deref().map(|c| String::from_utf8_lossy(c).into_owned());
        let d = read_dbf(dbf, cpg.as_deref(), max_features.saturating_add(1), cat)?;
        fields = d.fields;
        records = d.records;
        for n in d.notes {
            notes.push(cat.t("shp.note", &[("name", name.into()), ("note", n)]));
        }
        if records.len() != shapes.len() {
            notes.push(cat.t(
                "shp.dbf.count",
                &[("name", name.into()), ("records", records.len().to_string()), ("shapes", shapes.len().to_string())],
            ));
        }
    } else {
        notes.push(cat.t("shp.nodbf", &[("name", name.into())]));
    }
    let mut features: Vec<Feature> = Vec::new();
    for (i, sh) in shapes.iter().enumerate() {
        if features.len() >= max_features {
            break;
        }
        let p0 = records.get(i).cloned().unwrap_or_default();
        match sh {
            Shape::Null => features.push(Feature { g: None, p: p0 }),
            Shape::One(g) => features.push(Feature { g: Some(g.clone()), p: p0 }),
            Shape::Many(list) => {
                for q in list {
                    features.push(Feature { g: Some(q.clone()), p: p0.clone() });
                }
            }
        }
    }
    if features.len() >= max_features && shapes.len() > features.len() {
        notes.push(cat.t("shp.max", &[("name", name.into()), ("n", max_features.to_string())]));
    }
    if multi {
        notes.push(cat.t("shp.multi", &[("name", name.into())]));
    }
    if m_dropped {
        notes.push(cat.t("shp.m", &[("name", name.into())]));
    }
    let prj = set.prj.as_deref().map(|p| String::from_utf8_lossy(p).trim().to_string()).filter(|p| !p.is_empty());
    Ok(Layer { name: name.to_string(), geom: geom.into(), has_z: z_type(st0), fields, features, notes, prj })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_group_by_name_case_blind() {
        let files = vec![
            ("A.SHP".to_string(), vec![1]),
            ("A.dbf".to_string(), vec![2]),
            ("dir/B.shp".to_string(), vec![3]),
            ("readme.txt".to_string(), vec![4]),
        ];
        let sets = shapefile_sets(&files);
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0].name, "A");
        assert!(sets[0].shp.is_some() && sets[0].dbf.is_some());
        assert_eq!(sets[1].name, "B");
    }

    #[test]
    fn an_unknown_shape_type_is_refused_by_number() {
        let mut shp = vec![0u8; 100];
        shp[0..4].copy_from_slice(&9994i32.to_be_bytes());
        shp[24..28].copy_from_slice(&50i32.to_be_bytes());
        shp[28..32].copy_from_slice(&1000i32.to_le_bytes());
        shp[32..36].copy_from_slice(&99i32.to_le_bytes());
        let set = ShpSet { name: "X".into(), shp: Some(shp), ..ShpSet::default() };
        let e = read_shapefile(&set, 10, Catalog::current()).expect_err("type 99");
        assert!(e.0.contains("99"), "{}", e.0);
    }
}
