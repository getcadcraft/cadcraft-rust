//! Named page setups (0.12.1 ORS3.1, `pagesetup.js`): the record's cleaning and caps (pinned by running the reference
//! under node), the current setup of the model and the sheets, and its carriage through DXF R12, DXF 2000 and every
//! DWG version as the drawing's own `CADCRAFT_PAGESETUPS` block.

use cc_cad::Doc;
use cc_io_cad::pagesetup::{
    self, Margins, PageSetups, assign, clean_page_setups, clean_setup, copy_from, current_name, find, list, paper_for, remove,
    sheet_options, upsert,
};
use serde_json::{Value, json};

fn cleaned(v: Value) -> cc_io_cad::pagesetup::PageSetup {
    clean_setup(Some(&v)).expect("a usable setup")
}

fn record() -> PageSetups {
    clean_page_setups(Some(&json!({
        "setups": [
            { "name": "A3 landscape", "paper": "iso-a3", "area": "extents", "scale": 2, "center": true, "style": "monochrome", "pen": 0.35 },
            { "name": "Roll portrait", "paper": "cust:Roll", "w": 500, "h": 300, "orient": "portrait", "area": "window",
              "window": { "minX": 0, "minY": 0, "maxX": 10, "maxY": 5 }, "center": false, "ox": 3, "oy": -2 }
        ],
        "papers": [{ "name": "Roll", "w": 500, "h": 300, "margins": { "left": 10, "bottom": 20, "right": 30, "top": 40 } }],
        "model": "A3 landscape",
        "layouts": { "Sheet 1": "Roll portrait", "Gone": "Nope" }
    })))
}

#[test]
fn a_setup_is_cleaned_as_the_reference_does() {
    let a = cleaned(json!({ "name": "A", "paper": "iso-a4", "orient": "portrait", "area": "window",
        "window": { "minX": 0, "minY": 0, "maxX": 10, "maxY": 5 }, "scale": 2, "center": false, "ox": 3, "oy": -2,
        "style": "mono", "pen": 0.35 }));
    // the paper's own size, long side first, whatever the orientation; the fields keep their order
    assert_eq!((a.name.as_str(), a.paper.as_str(), a.w, a.h), ("A", "iso-a4", 297.0, 210.0));
    assert_eq!((a.orient.as_str(), a.area.as_str()), ("portrait", "window"));
    assert_eq!(a.window, Some(cc_io_cad::pagesetup::Window { min_x: 0.0, min_y: 0.0, max_x: 10.0, max_y: 5.0 }));
    assert_eq!((a.scale, a.center, a.ox, a.oy, a.style.as_str(), a.pen), (Some(2.0), false, 3.0, -2.0, "mono", 0.35));
    // a size of its own: long side first, an unknown area is extents, 0 is fit
    let b = cleaned(json!({ "name": "B", "paper": "", "w": 100, "h": 200, "orient": "portrait", "area": "nope", "scale": 0 }));
    assert_eq!((b.paper.as_str(), b.w, b.h, b.area.as_str(), b.scale), ("", 200.0, 100.0, "extents", None));
    // a window with no rectangle falls back to extents too
    let c = cleaned(json!({ "name": "C", "paper": "iso-a4", "area": "window", "window": { "minX": 0, "minY": 0, "maxX": 0, "maxY": 5 } }));
    assert_eq!((c.area.as_str(), c.window), ("extents", None));
    // a name with a path character, and a paper key the drawing does not know with no size, are refused
    assert!(clean_setup(Some(&json!({ "name": "bad/name", "paper": "iso-a4" }))).is_none());
    assert!(clean_setup(Some(&json!({ "name": "D", "paper": "cust:Nope" }))).is_none());
    // a scale of 10^9 and more is fit; a pen outside 0.01–5 mm is 0.25
    let d = cleaned(json!({ "name": "D", "paper": "iso-a4", "scale": 1e9, "pen": 9 }));
    assert_eq!((d.scale, d.pen), (None, 0.25));
    // a `.ctb` suffix on a paper key is not a paper; on the style it is kept as the table's name (the table itself is
    // matched without it by the plot style code)
    assert_eq!(cleaned(json!({ "name": "E", "paper": "iso-a4", "style": "Plot.ctb" })).style, "Plot.ctb");
}

#[test]
fn a_portrait_paper_turns_and_its_margins_turn_with_it() {
    let ps = record();
    let roll = find(&ps, "Roll portrait").expect("the setup");
    let p = paper_for(&ps, roll);
    assert_eq!((p.key.as_str(), p.unit.as_str(), p.w, p.h), ("cust:Roll", "mm", 300.0, 500.0));
    // left ← bottom, bottom ← right, right ← top, top ← left
    assert_eq!(p.margins, Margins { left: 20.0, bottom: 30.0, right: 40.0, top: 10.0 });
    // landscape keeps them as they are
    let land = &ps.setups[1];
    let mut l = land.clone();
    l.orient = "landscape".into();
    let p = paper_for(&ps, &l);
    assert_eq!((p.w, p.h), (500.0, 300.0));
    assert_eq!(p.margins, Margins { left: 10.0, bottom: 20.0, right: 30.0, top: 40.0 });
    // sheetOptions: the scale (null = fit), the margins and the offset only when the plot is not centred
    let o = sheet_options(&ps, &ps.setups[1]);
    assert_eq!((o.n, o.margins, o.offset), (None, Margins { left: 20.0, bottom: 30.0, right: 40.0, top: 10.0 }, Some((3.0, -2.0))));
    let a3 = sheet_options(&ps, &ps.setups[0]);
    assert_eq!((a3.n, a3.offset), (Some(2.0), None));
    assert_eq!(a3.paper.w, 420.0);
}

#[test]
fn the_list_is_capped_and_names_do_not_collide_by_case() {
    let mut setups: Vec<Value> = Vec::new();
    for i in 0..300 {
        setups.push(json!({ "name": format!("S{i}"), "paper": "iso-a4" }));
    }
    let mut papers: Vec<Value> = Vec::new();
    for i in 0..150 {
        papers.push(json!({ "name": format!("P{i}"), "w": 100, "h": 200 }));
    }
    let ps = clean_page_setups(Some(&json!({ "setups": setups, "papers": papers })));
    assert_eq!(ps.setups.len(), 200, "MAX_SETUPS");
    assert_eq!(ps.papers.len(), 100, "MAX_PAPERS");
    let dup = clean_page_setups(Some(&json!({ "setups": [
        { "name": "Plan", "paper": "iso-a4" }, { "name": "plan", "paper": "iso-a3" }
    ] })));
    assert_eq!(dup.setups.len(), 1);
    assert_eq!(dup.setups[0].paper, "iso-a4", "the first one wins");
    // the model's setup must be one of the list
    assert_eq!(clean_page_setups(Some(&json!({ "setups": [], "model": "Nope" }))).model, "");
}

#[test]
fn making_changing_removing_and_copying() {
    let ps = record();
    // a rename keeps the setup's place
    let r = upsert(&ps, &json!({ "name": "A4", "paper": "iso-a4" }), Some("A3 landscape")).expect("a rename");
    assert_eq!(r.setups[0].name, "A4");
    assert_eq!(r.model, "A4", "the model followed the renamed setup");
    // another setup of a name there (without case) is refused
    assert_eq!(upsert(&ps, &json!({ "name": "roll PORTRAIT", "paper": "iso-a4" }), None).err(), Some("taken"));
    assert_eq!(upsert(&ps, &json!({ "name": "" }), None).err(), Some("bad"));
    // removing a setup also takes it off the sheet and the model
    let off = remove(&ps, "roll portrait");
    assert_eq!(off.setups.len(), 1);
    assert!(!off.layouts.contains_key("Sheet 1"));
    let off2 = remove(&ps, "A3 landscape");
    assert_eq!(off2.model, "");
    // copying from another drawing brings the custom paper with it and renames a clash " (2)"
    let (two, added) = copy_from(&ps, &ps, None);
    assert_eq!(added, vec!["A3 landscape (2)".to_string(), "Roll portrait (2)".to_string()]);
    assert_eq!(two.papers.len(), 1, "the paper is already here");
    assert_eq!(two.setups.len(), 4);
    // only the names asked for
    let (one, added) = copy_from(&PageSetups::default(), &ps, Some(&["A3 LANDSCAPE".to_string()]));
    assert_eq!(one.setups.len(), 1);
    assert_eq!(added, vec!["A3 landscape".to_string()]);
    // a rename keeps the sheets that use the setup on it (the reference remaps layout.pageSetup)
    let renamed =
        upsert(&ps, &json!({ "name": "Roll", "paper": "cust:Roll", "w": 500, "h": 300, "orient": "portrait" }), Some("Roll portrait"))
            .expect("a rename");
    assert_eq!(renamed.layouts.get("Sheet 1").map(String::as_str), Some("Roll"));
}

#[test]
fn the_current_setup_is_the_models_or_the_sheets() {
    let ps = record();
    assert_eq!(current_name(&ps, None), "A3 landscape");
    assert_eq!(current_name(&ps, Some("Sheet 1")), "Roll portrait");
    assert_eq!(current_name(&ps, Some("No sheet")), "");
    let a = assign(&ps, Some("Sheet 1"), "A3 landscape").expect("a sheet takes a setup");
    assert_eq!(a.layouts.get("Sheet 1").map(String::as_str), Some("A3 landscape"));
    assert_eq!(current_name(&a, Some("Sheet 1")), "A3 landscape");
    let none = assign(&a, Some("Sheet 1"), "").expect("none");
    assert_eq!(current_name(&none, Some("Sheet 1")), "");
    assert!(assign(&ps, None, "Nope").is_none(), "an unknown setup changes nothing");
    let m = assign(&ps, None, "Roll portrait").expect("the model takes one");
    assert_eq!(current_name(&m, None), "Roll portrait");
}

fn drawing() -> Doc {
    let mut d = Doc::new();
    d.load(&json!({
        "meta": { "units": "millimeters", "name": "Plan" },
        "entities": [{ "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 100, "y2": 100 }],
        "layouts": [{ "name": "Sheet 1", "paper": { "unit": "mm", "w": 420, "h": 297 }, "entities": [] }]
    }));
    d.meta.insert("pageSetups".into(), pagesetup::to_value(&record()));
    d
}

fn came_back(v: &Value) -> PageSetups {
    let mut d = Doc::new();
    d.load(v);
    match d.meta.get("pageSetups") {
        Some(m) => clean_page_setups(Some(m)),
        None => PageSetups::default(),
    }
}

#[test]
fn the_setups_travel_through_dxf_r12_and_2000() {
    let d = drawing();
    let want = record();
    for (kind, name) in [("dxf12", "Plan.dxf"), ("dxf2000", "Plan.dxf")] {
        let bytes = cc_io_cad::save_bytes(&d, kind, None).expect(kind).0;
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("CADCRAFT_PAGESETUPS"), "{kind} holds the block");
        assert!(text.contains("CCPAGESETUPS:0:"), "{kind} numbers the first piece");
        let v = cc_io_cad::import_bytes(name, &bytes).expect("open");
        let got = came_back(&v);
        assert_eq!(got.setups.len(), want.setups.len(), "{kind}");
        assert_eq!(got, want, "{kind}: the record came back as it went in");
    }
}

#[test]
fn the_setups_travel_through_every_dwg_version() {
    let d = drawing();
    let want = record();
    for version in ["2000", "2004", "2007", "2010", "2013", "2018"] {
        let bytes = cc_io_cad::save_bytes(&d, version, Some(0.0)).expect(version).0;
        let v = cc_io_cad::import_bytes("Plan.dwg", &bytes).expect("open");
        let got = came_back(&v);
        assert_eq!(got, want, "{version}");
        assert_eq!(list(&got).len(), 2, "{version}");
    }
}

#[test]
fn a_hostile_record_is_capped_and_a_damaged_one_is_refused() {
    // 300 setups written by a file: at most 200 come in
    let mut d = Doc::new();
    let mut setups = Vec::new();
    for i in 0..300 {
        setups.push(json!({ "name": format!("S{i}"), "paper": "iso-a4" }));
    }
    let raw = json!({ "setups": setups, "papers": [] });
    d.meta.insert("pageSetups".into(), raw);
    let bytes = cc_io_cad::save_bytes(&d, "dxf12", None).expect("dxf12").0;
    let v = cc_io_cad::import_bytes("Plan.dxf", &bytes).expect("open");
    assert_eq!(came_back(&v).setups.len(), 200);
    // a payload that is not the record sets nothing
    let mut meta = cc_io_dwg::value::Obj::new();
    assert!(!cc_io_cad::layerstates_file::apply_value(&mut meta, "pageSetups", &json!("not a record")));
    assert!(!cc_io_cad::layerstates_file::apply_value(&mut meta, "pageSetups", &json!({ "setups": [] })));
    assert!(meta.get("pageSetups").is_none());
    // and a file with no record brings none
    let mut plain = Doc::new();
    plain.load(&json!({ "entities": [] }));
    let bytes = cc_io_cad::save_bytes(&plain, "dxf12", None).expect("dxf12").0;
    let v = cc_io_cad::import_bytes("Plan.dxf", &bytes).expect("open");
    assert!(came_back(&v).is_empty());
}
