//! `viewstate.js` — the view on screen when a drawing is saved, written into the file and put back on Open (0.12.1
//! ORS2.13). A DXF / DWG keeps the model space's view in its `*Active` VPORT record (centre 12 / 22, height 40; a DWG: the
//! same in its VPORT object); CadCraft writes the views of its sheets as extended data on the same record (only CadCraft
//! reads those), so a sheet's view never replaces the model's.
//!
//! This module is the record itself: cleaning untrusted values, the `SHEETVIEW:cx|cy|h|name` extended-data strings, and
//! reading the first `*Active` record a file gave. What an Open does with it is the engine's.

use std::collections::BTreeMap;

use cc_io_dwg::value::V;
use serde_json::{Map, Value, json};

const SHEET: &str = "SHEETVIEW:";
const LIM: f64 = 1e12;

/// One sheet's view.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetView {
    pub cx: f64,
    pub cy: f64,
    pub h: f64,
}

/// The saved view: the model's centre and height, and each sheet's own.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewState {
    pub cx: f64,
    pub cy: f64,
    pub h: f64,
    pub sheets: BTreeMap<String, SheetView>,
}

fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn clean_sheet(w: &Value) -> Option<SheetView> {
    let cx = fin(w.get("cx"))?;
    let cy = fin(w.get("cy"))?;
    let h = fin(w.get("h"))?;
    if h > 0.0 && cx.abs() <= LIM && cy.abs() <= LIM && h <= LIM { Some(SheetView { cx, cy, h }) } else { None }
}

/// `cleanViewState(v)`: untrusted JSON → the record, or None.
pub fn clean(v: &Value) -> Option<ViewState> {
    let cx = fin(v.get("cx"))?;
    let cy = fin(v.get("cy"))?;
    let h = fin(v.get("h"))?;
    if !(h > 0.0) || cx.abs() > LIM || cy.abs() > LIM || h > LIM {
        return None;
    }
    let mut sheets = BTreeMap::new();
    if let Some(s) = v.get("sheets").and_then(Value::as_object) {
        for (k, w) in s.iter().take(500) {
            if !k.is_empty()
                && let Some(w) = clean_sheet(w)
            {
                sheets.insert(k.clone(), w);
            }
        }
    }
    Some(ViewState { cx, cy, h, sheets })
}

/// The record as the drawing's meta holds it.
pub fn to_value(v: &ViewState) -> Value {
    let mut m = Map::new();
    m.insert("cx".into(), json!(v.cx));
    m.insert("cy".into(), json!(v.cy));
    m.insert("h".into(), json!(v.h));
    if !v.sheets.is_empty() {
        let mut s = Map::new();
        for (k, w) in &v.sheets {
            s.insert(k.clone(), json!({ "cx": w.cx, "cy": w.cy, "h": w.h }));
        }
        m.insert("sheets".into(), Value::Object(s));
    }
    Value::Object(m)
}

/// A drawing's `meta.viewState` (untrusted) → the record.
pub fn from_meta(meta: &Map<String, Value>) -> Option<ViewState> {
    clean(meta.get("viewState")?)
}

fn precision17(x: f64) -> String {
    // Number(x.toPrecision(17)) as the reference writes it; Rust's shortest round-trip form is the same number.
    let s = format!("{x:.16e}");
    let back: f64 = s.parse().unwrap_or(x);
    cc_cad::js::num_to_string(back)
}

/// `sheetViewItems(vs)`: one `SHEETVIEW:` string per sheet, the name last so it may hold any character.
pub fn sheet_view_items(v: &ViewState) -> Vec<String> {
    v.sheets
        .iter()
        .map(|(name, w)| {
            format!(
                "{SHEET}{}|{}|{}|{}",
                precision17(w.cx),
                precision17(w.cy),
                precision17(w.h),
                name.chars().take(120).collect::<String>()
            )
        })
        .collect()
}

/// `parseSheetViews(strings)`: the strings → each sheet's view.
pub fn parse_sheet_views(strings: &[String]) -> BTreeMap<String, SheetView> {
    let mut sheets = BTreeMap::new();
    for s in strings {
        let Some(rest) = s.strip_prefix(SHEET) else { continue };
        let parts: Vec<&str> = rest.splitn(4, '|').collect();
        if parts.len() != 4 {
            continue;
        }
        let (cx, cy, h) = (
            parts.first().and_then(|p| p.parse::<f64>().ok()),
            parts.get(1).and_then(|p| p.parse::<f64>().ok()),
            parts.get(2).and_then(|p| p.parse::<f64>().ok()),
        );
        let Some(name) = parts.get(3) else { continue };
        if let (Some(cx), Some(cy), Some(h)) = (cx, cy, h)
            && cx.is_finite()
            && cy.is_finite()
            && h.is_finite()
            && h > 0.0
        {
            sheets.insert(name.to_string(), SheetView { cx, cy, h });
        }
    }
    sheets
}

/// `viewStateFromRecords(records)`: the first `*Active` record's centre and height, and the sheet views in its xdata.
pub fn from_records(records: &[V]) -> Option<ViewState> {
    let r = records.first()?;
    let g = |k: &str| crate::jsv::fin(crate::jsv::get(Some(r), k));
    let (cx, cy, h) = (g("cx")?, g("cy")?, g("h")?);
    let strings: Vec<String> =
        crate::jsv::arr(crate::jsv::get(Some(r), "sheetStrings")).iter().map(|s| crate::jsv::to_str(Some(s))).collect();
    let sheets = parse_sheet_views(&strings);
    clean(&to_value(&ViewState { cx, cy, h, sheets }))
}

/// The CADCRAFT extended-data strings on a record, decoded, that start with `SHEETVIEW:`.
pub fn sheet_strings_of(xdata: &[(String, Vec<(f64, String)>)]) -> Vec<String> {
    let mut out = Vec::new();
    for (app, items) in xdata {
        if !app.eq_ignore_ascii_case("CADCRAFT") {
            continue;
        }
        for (code, s) in items {
            if *code == 1000.0 && s.starts_with(SHEET) {
                out.push(s.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_untrusted_view_is_cleaned() {
        assert!(clean(&json!({"cx": 1, "cy": 2, "h": 3})).is_some());
        assert!(clean(&json!({"cx": 1, "cy": 2, "h": 0})).is_none());
        assert!(clean(&json!({"cx": 1e13, "cy": 2, "h": 3})).is_none());
        let v = clean(&json!({"cx": 1, "cy": 2, "h": 3, "sheets": {"A": {"cx": 4, "cy": 5, "h": 6}, "Bad": {"cx": "x", "cy": 1, "h": 2}}}))
            .expect("clean");
        assert_eq!(v.sheets.len(), 1);
        assert_eq!(v.sheets.get("A"), Some(&SheetView { cx: 4.0, cy: 5.0, h: 6.0 }));
    }

    #[test]
    fn the_sheet_strings_round_trip_and_a_name_may_hold_a_bar() {
        let mut sheets = BTreeMap::new();
        sheets.insert("Sheet 1".to_string(), SheetView { cx: 4.5, cy: 5.5, h: 6.5 });
        sheets.insert("x|y".to_string(), SheetView { cx: 1.0, cy: 2.0, h: 3.0 });
        let v = ViewState { cx: 10.0, cy: 20.0, h: 30.0, sheets };
        let items = sheet_view_items(&v);
        assert_eq!(items, ["SHEETVIEW:4.5|5.5|6.5|Sheet 1", "SHEETVIEW:1|2|3|x|y"]);
        let back = from_records(&[V::Obj(
            cc_io_dwg::obj! { "cx" => 10.0, "cy" => 20.0, "h" => 30.0, "sheetStrings" => V::Arr(items.into_iter().map(V::Str).collect()) },
        )])
        .expect("records");
        assert_eq!(back, v);
    }
}
