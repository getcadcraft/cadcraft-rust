//! Reopen at the last view (0.12.1 ORS2.13): the saved view travels in the `*Active` VPORT record — centre 12/22, height
//! 40 — and each sheet's view in the CADCRAFT extended data (`SHEETVIEW:cx|cy|h|name`), through DXF R12, DXF 2000 and
//! every DWG version.

use cc_cad::Doc;
use cc_io_cad::viewstate::{self, SheetView, ViewState};
use serde_json::json;
use std::collections::BTreeMap;

fn drawing() -> Doc {
    let mut d = Doc::new();
    d.load(&json!({
        "meta": { "units": "millimeters" },
        "entities": [{ "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 100, "y2": 100 }]
    }));
    let mut sheets = BTreeMap::new();
    sheets.insert("Sheet 1".to_string(), SheetView { cx: 40.0, cy: 50.0, h: 60.0 });
    sheets.insert("x|y".to_string(), SheetView { cx: 1.0, cy: 2.0, h: 3.0 });
    d.meta.insert("viewState".into(), viewstate::to_value(&ViewState { cx: 10.0, cy: 20.0, h: 30.0, sheets }));
    d
}

fn read(back: &[u8], name: &str) -> Value {
    let v = cc_io_cad::import_bytes(name, back).expect("open");
    let mut d = Doc::new();
    d.load(&v);
    d.meta.get("viewState").cloned().unwrap_or(serde_json::Value::Null)
}

use serde_json::Value;

#[test]
fn the_view_survives_dxf_r12_and_2000() {
    let d = drawing();
    let r12 = cc_io_cad::save_bytes(&d, "dxf12", None).expect("dxf12").0;
    let text = String::from_utf8_lossy(&r12).into_owned();
    assert!(text.contains("\r\nVPORT\r\n"), "the VPORT table is written for the saved view");
    assert!(text.contains("SHEETVIEW:40|50|60|Sheet 1"), "{}", text);
    let v = read(&r12, "Plan.dxf");
    let vs = viewstate::clean(&v).expect("a view came back");
    assert_eq!((vs.cx, vs.cy, vs.h), (10.0, 20.0, 30.0));
    assert_eq!(vs.sheets.get("Sheet 1"), Some(&SheetView { cx: 40.0, cy: 50.0, h: 60.0 }));
    assert_eq!(vs.sheets.get("x|y"), Some(&SheetView { cx: 1.0, cy: 2.0, h: 3.0 }));

    let d2000 = cc_io_cad::save_bytes(&d, "dxf2000", None).expect("dxf2000").0;
    let vs = viewstate::clean(&read(&d2000, "Plan.dxf")).expect("a 2000 view came back");
    assert_eq!((vs.cx, vs.cy, vs.h), (10.0, 20.0, 30.0));
    assert_eq!(vs.sheets.len(), 2);
}

#[test]
fn the_view_survives_every_dwg_version() {
    let d = drawing();
    for version in ["2000", "2004", "2007", "2010", "2013", "2018"] {
        let bytes = cc_io_cad::save_bytes(&d, version, Some(0.0)).expect(version).0;
        let v = read(&bytes, "Plan.dwg");
        let vs = viewstate::clean(&v).unwrap_or_else(|| panic!("no view came back from {version}"));
        assert_eq!((vs.cx, vs.cy, vs.h), (10.0, 20.0, 30.0), "{version}");
        assert_eq!(vs.sheets.len(), 2, "{version}");
    }
}

#[test]
fn a_file_with_no_saved_view_has_none() {
    let mut d = Doc::new();
    d.load(&json!({ "entities": [{ "type": "line", "x1": 0, "y1": 0, "x2": 1, "y2": 1 }] }));
    let r12 = cc_io_cad::save_bytes(&d, "dxf12", None).expect("dxf12").0;
    let v = read(&r12, "Plan.dxf");
    assert!(v.is_null());
    // an *Active record with height 0 (another program's default) is not a saved view
    let text = "0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nVPORT\n70\n1\n0\nVPORT\n2\n*ACTIVE\n70\n0\n10\n0\n20\n0\n11\n1\n21\n1\n12\n0\n22\n0\n40\n0\n0\nENDTAB\n0\nENDSEC\n0\nEOF\n";
    let v = read(text.as_bytes(), "Plan.dxf");
    assert!(v.is_null(), "{v:?}");
}
