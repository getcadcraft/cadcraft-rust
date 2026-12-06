//! `geojson.js` — GeoJSON (RFC 7946) read (the drawing's GIS import).
//!
//! A FeatureCollection, a Feature, a bare geometry or a GeometryCollection (flattened, said in notes). Features are split
//! into one layer per kind: points, lines, polygons. Positions must be arrays of finite numbers; a bad geometry drops
//! that feature's geometry, and the note counts it. Properties keep strings, finite numbers, true/false and null as they
//! are; objects and arrays become their JSON text. Coordinates are WGS 84 longitude/latitude; the old (2008) `crs`
//! member naming an EPSG code is honoured (CRS84 / EPSG:4326 → WGS 84).

use serde_json::{Map, Value};

use crate::gis_geom::{Feature, Field, Geom, Layer, Pos};
use crate::i18n::Catalog;

/// The most features one file is read for.
pub const MAX_FEATURES: usize = 500_000;

/// A GeoJSON file that cannot be read: the English message says why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GeoJsonError(pub String);

/// `readGeoJSON`'s result.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GeoJsonRead {
    pub layers: Vec<Layer>,
    pub crs_code: Option<f64>,
    pub notes: Vec<String>,
}

fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn is_pos(p: &Value) -> bool {
    let Some(a) = p.as_array() else { return false };
    (2..=4).contains(&a.len())
        && fin(a.first()).is_some()
        && fin(a.get(1)).is_some()
        && (a.len() < 3 || fin(a.get(2)).is_some() || a.get(2).is_some_and(Value::is_null))
}

fn pos(p: &Value) -> Pos {
    let a = p.as_array().map(Vec::as_slice).unwrap_or(&[]);
    let x = fin(a.first()).unwrap_or(f64::NAN);
    let y = fin(a.get(1)).unwrap_or(f64::NAN);
    match fin(a.get(2)) {
        Some(z) if a.len() >= 3 => vec![x, y, z],
        _ => vec![x, y],
    }
}

fn crs_from_member(c: Option<&Value>, name: &str, notes: &mut Vec<String>, cat: &Catalog) -> Option<f64> {
    let c = c?.as_object()?;
    let props = c.get("properties").and_then(Value::as_object);
    let mut s = props.and_then(|p| p.get("name")).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| js_text(v))).unwrap_or_default();
    if s.is_empty() && c.get("type").and_then(Value::as_str) == Some("EPSG") {
        let code =
            props.and_then(|p| p.get("code")).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| js_text(v))).unwrap_or_default();
        s = format!("EPSG:{code}");
    }
    let up = s.to_ascii_uppercase();
    if up.ends_with("CRS84") || up.ends_with("CRS:84") {
        return None;
    }
    if let Some(i) = up.rfind("EPSG:") {
        let tail = s.get(i.saturating_add(5)..).unwrap_or("");
        let tail = tail.trim_start_matches(':');
        let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
        if (3..=6).contains(&digits.len())
            && let Ok(code) = digits.parse::<f64>()
        {
            return if code == 4326.0 { None } else { Some(code) };
        }
    }
    notes.push(cat.t("geojson.crs.member", &[("crs", js_slice(&s, 60))]));
    let _ = name;
    None
}

/// `String(s).slice(0, n)` by characters (the reference slices UTF-16 code units; names and texts here are short).
fn js_slice(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn js_text(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn clean_key(k: &str) -> String {
    let s: String = k.chars().filter(|c| (*c as u32) >= 0x20 && *c != '\u{7f}').collect();
    js_slice(&s, 64)
}

fn clean_text(v: &str) -> String {
    let s: String = v
        .chars()
        .map(|c| {
            let u = c as u32;
            if (u <= 0x08) || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u) || u == 0x7f { ' ' } else { c }
        })
        .collect();
    js_slice(&s, 10_000)
}

fn clean_props(p: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(o) = p.and_then(Value::as_object) else { return out };
    for (k, v) in o.iter().take(500) {
        let key = clean_key(k);
        if key.is_empty() {
            continue;
        }
        let val = match v {
            Value::Null => Value::Null,
            Value::Bool(b) => Value::Bool(*b),
            Value::Number(n) => {
                n.as_f64().filter(|x| x.is_finite()).and_then(serde_json::Number::from_f64).map_or(Value::Null, Value::Number)
            }
            Value::String(s) => Value::String(clean_text(s)),
            other => Value::String(js_slice(&other.to_string(), 10_000)),
        };
        out.insert(key, val);
    }
    out
}

fn rings(c: Option<&Value>) -> Option<Vec<Vec<Pos>>> {
    let a = c?.as_array()?;
    if a.is_empty() {
        return None;
    }
    let mut out: Vec<Vec<Pos>> = Vec::new();
    for r in a {
        let ok = r.as_array().is_some_and(|q| q.len() >= 4 && q.iter().all(is_pos));
        if !ok {
            if out.is_empty() {
                return None;
            }
            continue;
        }
        let q: Vec<Pos> = r.as_array().map(|x| x.iter().map(pos).collect()).unwrap_or_default();
        out.push(crate::gis_geom::close_ring(q));
    }
    if out.is_empty() { None } else { Some(out) }
}

fn fields_of(features: &[Feature]) -> Vec<Field> {
    let mut order: Vec<String> = Vec::new();
    let mut types: Vec<(String, Option<String>)> = Vec::new();
    for f in features {
        for (k, v) in &f.p {
            if !order.iter().any(|x| x == k) {
                order.push(k.clone());
                types.push((k.clone(), None));
            }
            if v.is_null() || v.as_str() == Some("") {
                continue;
            }
            let t = match v {
                Value::Number(_) => "number",
                Value::Bool(_) => "bool",
                Value::String(s) if is_date(s) => "date",
                _ => "text",
            };
            if let Some(slot) = types.iter_mut().find(|(n, _)| n == k) {
                slot.1 = match slot.1.clone() {
                    None => Some(t.to_string()),
                    Some(was) if was == t => Some(was),
                    _ => Some("text".to_string()),
                };
            }
        }
    }
    order
        .into_iter()
        .map(|n| {
            let ty = types.iter().find(|(k, _)| *k == n).and_then(|(_, t)| t.clone()).unwrap_or_else(|| "text".into());
            Field { name: n, ty }
        })
        .collect()
}

fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.get(4) == Some(&b'-')
        && b.get(7) == Some(&b'-')
        && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// `readGeoJSON(text, name, { maxFeatures })`.
pub fn read_geojson(text: &str, name: &str, max_features: usize) -> Result<GeoJsonRead, GeoJsonError> {
    let cat = Catalog::current();
    let clean = text.strip_prefix('\u{feff}').unwrap_or(text);
    let obj: Value = serde_json::from_str(clean).map_err(|_| GeoJsonError(cat.t("geojson.json", &[("name", name.into())])))?;
    if !obj.is_object() {
        return Err(GeoJsonError(cat.t("geojson.not", &[("name", name.into())])));
    }
    let mut notes: Vec<String> = Vec::new();
    let crs = crs_from_member(obj.get("crs"), name, &mut notes, cat);
    let feats: Vec<Value> = if obj.get("type").and_then(Value::as_str) == Some("FeatureCollection") {
        match obj.get("features").and_then(Value::as_array) {
            Some(a) => a.clone(),
            None => return Err(GeoJsonError(cat.t("geojson.nolist", &[("name", name.into())]))),
        }
    } else if obj.get("type").and_then(Value::as_str) == Some("Feature") {
        vec![obj.clone()]
    } else if obj.get("type").and_then(Value::as_str).is_some() && (obj.get("coordinates").is_some() || obj.get("geometries").is_some()) {
        vec![serde_json::json!({ "type": "Feature", "geometry": obj, "properties": null })]
    } else {
        return Err(GeoJsonError(cat.t("geojson.none", &[("name", name.into())])));
    };
    let mut by: [Vec<(Geom, Map<String, Value>)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut n = 0usize;
    struct Reader {
        bad: usize,
        flattened: bool,
        split: bool,
        empty: usize,
    }
    impl Reader {
        fn geoms(&mut self, g: Option<&Value>, depth: usize) -> Vec<Option<Geom>> {
            let Some(g) = g.filter(|x| x.is_object()) else { return vec![None] };
            let c = g.get("coordinates");
            let t = g.get("type").and_then(Value::as_str).unwrap_or("");
            match t {
                "Point" => {
                    if c.is_some_and(is_pos) {
                        vec![Some(Geom::Pt(pos(c.unwrap_or(&Value::Null))))]
                    } else {
                        self.bad = self.bad.saturating_add(1);
                        vec![None]
                    }
                }
                "MultiPoint" => {
                    let Some(a) = c.and_then(Value::as_array) else {
                        self.bad = self.bad.saturating_add(1);
                        return vec![None];
                    };
                    self.split = true;
                    a.iter().filter(|p| is_pos(p)).map(|p| Some(Geom::Pt(pos(p)))).collect()
                }
                "LineString" => {
                    let ok = c.and_then(Value::as_array).is_some_and(|a| a.len() >= 2 && a.iter().all(is_pos));
                    if ok {
                        vec![Some(Geom::Ln(vec![c.and_then(Value::as_array).map(|a| a.iter().map(pos).collect()).unwrap_or_default()]))]
                    } else {
                        self.bad = self.bad.saturating_add(1);
                        vec![None]
                    }
                }
                "MultiLineString" => {
                    let Some(a) = c.and_then(Value::as_array) else {
                        self.bad = self.bad.saturating_add(1);
                        return vec![None];
                    };
                    let parts: Vec<Vec<Pos>> = a
                        .iter()
                        .filter(|l| l.as_array().is_some_and(|q| q.len() >= 2 && q.iter().all(is_pos)))
                        .map(|l| l.as_array().map(|q| q.iter().map(pos).collect()).unwrap_or_default())
                        .collect();
                    if parts.is_empty() {
                        if a.is_empty() {
                            self.empty = self.empty.saturating_add(1);
                        } else {
                            self.bad = self.bad.saturating_add(1);
                        }
                        vec![None]
                    } else {
                        vec![Some(Geom::Ln(parts))]
                    }
                }
                "Polygon" => match rings(c) {
                    Some(r) => vec![Some(Geom::Pg(vec![r]))],
                    None => {
                        self.bad = self.bad.saturating_add(1);
                        vec![None]
                    }
                },
                "MultiPolygon" => {
                    let Some(a) = c.and_then(Value::as_array) else {
                        self.bad = self.bad.saturating_add(1);
                        return vec![None];
                    };
                    let polys: Vec<Vec<Vec<Pos>>> = a.iter().filter_map(|p| rings(Some(p))).collect();
                    if polys.is_empty() {
                        if a.is_empty() {
                            self.empty = self.empty.saturating_add(1);
                        } else {
                            self.bad = self.bad.saturating_add(1);
                        }
                        vec![None]
                    } else {
                        vec![Some(Geom::Pg(polys))]
                    }
                }
                "GeometryCollection" => {
                    let Some(a) = g.get("geometries").and_then(Value::as_array) else {
                        self.bad = self.bad.saturating_add(1);
                        return vec![None];
                    };
                    if depth > 4 {
                        self.bad = self.bad.saturating_add(1);
                        return vec![None];
                    }
                    self.flattened = true;
                    a.iter().flat_map(|x| self.geoms(Some(x), depth.saturating_add(1))).collect()
                }
                _ => {
                    self.bad = self.bad.saturating_add(1);
                    vec![None]
                }
            }
        }
    }
    let mut rd = Reader { bad: 0, flattened: false, split: false, empty: 0 };
    for f in &feats {
        if n >= max_features {
            notes.push(cat.t("geojson.max", &[("name", name.into()), ("n", max_features.to_string())]));
            break;
        }
        if !f.is_object() {
            rd.bad = rd.bad.saturating_add(1);
            continue;
        }
        let props = clean_props(f.get("properties"));
        let gs = match f.get("geometry") {
            None | Some(Value::Null) => {
                rd.empty = rd.empty.saturating_add(1);
                Vec::new()
            }
            Some(g) => rd.geoms(Some(g), 0),
        };
        for g in gs.into_iter().flatten() {
            let k = match g.kind() {
                "pt" => 0,
                "ln" => 1,
                _ => 2,
            };
            if let Some(slot) = by.get_mut(k) {
                slot.push((g, props.clone()));
            }
            n = n.saturating_add(1);
        }
    }
    let (bad, flattened, split, empty) = (rd.bad, rd.flattened, rd.split, rd.empty);
    if bad > 0 {
        notes.push(cat.t("geojson.bad", &[("name", name.into()), ("n", bad.to_string())]));
    }
    if empty > 0 {
        notes.push(cat.t("geojson.empty", &[("name", name.into()), ("n", empty.to_string())]));
    }
    if flattened {
        notes.push(cat.t("geojson.flat", &[("name", name.into())]));
    }
    if split {
        notes.push(cat.t("geojson.multi", &[("name", name.into())]));
    }
    let mut layers: Vec<Layer> = Vec::new();
    let kinds: Vec<usize> = (0..3).filter(|k| by.get(*k).is_some_and(|v| !v.is_empty())).collect();
    for k in kinds.iter().copied() {
        let list = by.get(k).cloned().unwrap_or_default();
        let geom = ["pt", "ln", "pg"].get(k).copied().unwrap_or("pt");
        let features: Vec<Feature> = list.into_iter().map(|(g, p)| Feature { g: Some(g), p }).collect();
        let lname = if kinds.len() > 1 {
            cat.t(
                match k {
                    0 => "geojson.layer.pt",
                    1 => "geojson.layer.ln",
                    _ => "geojson.layer.pg",
                },
                &[("name", name.into())],
            )
        } else {
            name.to_string()
        };
        let has_z = features.iter().any(|f| f.g.as_ref().is_some_and(Geom::has_z));
        layers.push(Layer { name: lname, geom: geom.into(), has_z, fields: fields_of(&features), features, notes: Vec::new(), prj: None });
    }
    Ok(GeoJsonRead { layers, crs_code: crs, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_geometry_collection_is_flattened_and_fields_are_typed() {
        let text = r#"{"type":"Feature","properties":{"n":1,"b":true,"d":"2026-12-05","s":"x"},"geometry":{"type":"GeometryCollection","geometries":[{"type":"Point","coordinates":[1,2,3]},{"type":"LineString","coordinates":[[0,0],[1,1]]}]}}"#;
        let r = read_geojson(text, "G", 10).expect("read");
        assert_eq!(r.layers.len(), 2);
        assert!(r.notes.iter().any(|n| n.contains("split into their parts")));
        assert!(r.layers[0].has_z);
        let fields: Vec<(&str, &str)> = r.layers[0].fields.iter().map(|f| (f.name.as_str(), f.ty.as_str())).collect();
        assert_eq!(fields, [("n", "number"), ("b", "bool"), ("d", "date"), ("s", "text")]);
    }

    #[test]
    fn a_position_out_of_range_is_left_out_and_counted() {
        let r = read_geojson(r#"{"type":"Feature","properties":{},"geometry":{"type":"Point","coordinates":[1]}}"#, "P", 10).expect("read");
        assert!(r.layers.is_empty());
        assert!(r.notes.iter().any(|n| n.contains("could not be read")));
    }
}
