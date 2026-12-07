//! S5 of the 0.12.1 forward-port: DXF versions 2004 / 2007 / 2010 / 2013 / 2018, text and binary, and the objects of an
//! opened file that the port does not model (`dxfver.js`, `dxf-binary.js`, `dxf-keep.js`). Written from the reference's
//! own version table, group coding and keep rules; the round trips go through this crate's reader.

use cc_cad::Doc;
use cc_io_cad::{dxf_binary, dxf_read, dxf2000, dxfver};
use serde_json::{Value, json};

fn load(input: &Value) -> Doc {
    let mut d = Doc::new();
    d.load(input);
    d
}
fn sample() -> Value {
    json!({
        "meta": { "units": "millimeters" },
        "layers": [{ "name": "0", "color": 7 }, { "name": "Walls", "color": 1 }, { "name": "Hidden", "linetype": "HIDDEN" }],
        "linetypes": [{ "name": "HIDDEN", "description": "Hidden __ __", "pattern": [5.0, -2.0] }],
        "blocks": [{ "name": "DoorTag", "base": { "x": 0, "y": 0 }, "entities": [
            { "type": "circle", "layer": "0", "cx": 0, "cy": 0, "r": 1 }
        ] }],
        "entities": [
            { "type": "line", "layer": "Walls", "x1": 0, "y1": 0, "x2": 100, "y2": 0 },
            { "type": "circle", "layer": "0", "cx": 50, "cy": 50, "r": 10, "color": "#3366cc" },
            { "type": "arc", "layer": "0", "cx": 0, "cy": 0, "r": 20, "a0": 0.1, "a1": 2.5 },
            { "type": "poly", "closed": true, "pts": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }, { "x": 10, "y": 10 }] },
            { "type": "text", "x": 1, "y": 2, "h": 2.5, "rot": 0.5, "s": "Détail ⌀20 50°", "ha": "center", "va": "middle" },
            { "type": "insert", "block": "DoorTag", "x": 5, "y": 5, "sx": 2, "sy": 2, "rot": 0, "color": 5 },
            { "type": "point", "x": 7, "y": 7 },
            { "type": "ellipse", "cx": 0, "cy": 0, "mx": 10, "my": 0, "ratio": 0.5, "t0": 0, "t1": std::f64::consts::TAU }
        ]
    })
}
fn kinds(v: &Value) -> std::collections::BTreeMap<String, usize> {
    let mut k = std::collections::BTreeMap::new();
    for e in v["entities"].as_array().cloned().unwrap_or_default() {
        *k.entry(e["type"].as_str().unwrap_or("").to_string()).or_insert(0) += 1;
    }
    k
}
/// The value line after `name` in a DXF text's header.
fn header_value(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.split("\r\n").collect();
    for (i, l) in lines.iter().enumerate() {
        if l.trim() == name {
            return lines.get(i.saturating_add(2)).map(|v| v.trim().to_string());
        }
    }
    None
}
/// The (code, value) groups right after a header variable's name.
fn var_group(text: &str, name: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = text.split("\r\n").collect();
    let i = lines.iter().position(|l| l.trim() == name)?;
    Some((lines.get(i.saturating_add(1))?.trim().to_string(), lines.get(i.saturating_add(2))?.trim().to_string()))
}
fn has_pair(text: &str, code: &str, value: &str) -> bool {
    let lines: Vec<&str> = text.split("\r\n").collect();
    for (i, l) in lines.iter().enumerate() {
        if l.trim() == code && lines.get(i.saturating_add(1)).is_some_and(|v| v.trim() == value) {
            return true;
        }
    }
    false
}
fn notes(r: &Value) -> String {
    r["notes"].as_array().cloned().unwrap_or_default().iter().map(|n| n.as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(" | ")
}

#[test]
fn version_tags_and_ids() {
    for (v, tag) in [("2004", "AC1018"), ("2007", "AC1021"), ("2010", "AC1024"), ("2013", "AC1027"), ("2018", "AC1032")] {
        assert_eq!(dxfver::dxf_version(v).map(|x| x.ac), Some(tag), "{v}");
        assert_eq!(dxfver::dxf_format_key(v, false), format!("dxf{v}"));
        assert_eq!(dxfver::parse_dxf_format(&format!("dxf{v}b")), Some((dxfver::dxf_version(v).map_or("", |x| x.key), true)));
    }
    assert_eq!(dxfver::dxf_version("AC1015").map(|x| x.key), Some("2000"));
    assert_eq!(dxfver::header_min_version("$SORTENTS"), 1018);
    assert_eq!(dxfver::header_min_version("$REQUIREDVERSIONS"), 1027);
}

#[test]
fn text_round_trip_in_every_version() {
    let d = load(&sample());
    let want = kinds(&sample());
    for (v, tag) in [("2004", "AC1018"), ("2007", "AC1021"), ("2010", "AC1024"), ("2013", "AC1027"), ("2018", "AC1032")] {
        let (bytes, report) = dxf2000::write_dxf_version(&d, v, false).expect("saves");
        let text = String::from_utf8(bytes).expect("text DXF is UTF-8");
        assert_eq!(header_value(&text, "$ACADVER").as_deref(), Some(tag), "{v}: $ACADVER");
        assert!(text.trim_end().ends_with("EOF"), "{v}: ends in EOF");
        assert_eq!(header_value(&text, "$DWGCODEPAGE").as_deref(), Some("ANSI_1252"), "{v}: the code page line");
        let back = dxf_read::read_dxf(&text).expect("reads back");
        let got = kinds(&back);
        for (t, n) in &want {
            assert_eq!(got.get(t).copied().unwrap_or(0), *n, "{v}: {t} comes back ({got:?})");
        }
        let layers: Vec<String> =
            back["layers"].as_array().cloned().unwrap_or_default().iter().map(|l| l["name"].as_str().unwrap_or("").to_string()).collect();
        assert!(layers.iter().any(|l| l == "Walls") && layers.iter().any(|l| l == "Hidden"), "{v}: layers {layers:?}");
        let text_ents = back["entities"].as_array().cloned().unwrap_or_default();
        assert!(
            text_ents.iter().any(|e| e["type"] == "text" && e["s"].as_str().is_some_and(|s| s == "Détail ⌀20 50°")),
            "{v}: the text comes back as it was"
        );
        assert!(report["notes"].is_array(), "{v}: a report");
    }
}

#[test]
fn header_variables_follow_the_version() {
    let d = load(&sample());
    let text = |v: &str| String::from_utf8(dxf2000::write_dxf_version(&d, v, false).expect("saves").0).expect("utf8");
    let t2004 = text("2004");
    assert!(has_pair(&t2004, "9", "$SORTENTS") && has_pair(&t2004, "9", "$LASTSAVEDBY"), "2004: its own variables");
    assert!(!has_pair(&t2004, "9", "$CAMERADISPLAY"), "2004: no 2007 camera variables");
    // $XCLIPFRAME is a 290 true/false group until 2007, a 280 0-2 group from 2010
    assert_eq!(var_group(&t2004, "$XCLIPFRAME"), Some(("290".into(), "1".into())), "2004: $XCLIPFRAME as a 290 group");
    let t2007 = text("2007");
    assert!(has_pair(&t2007, "9", "$CAMERADISPLAY") && !has_pair(&t2007, "9", "$DIMTXTDIRECTION"), "2007: camera, not 2010");
    assert_eq!(var_group(&t2007, "$XCLIPFRAME"), Some(("290".into(), "1".into())), "2007: $XCLIPFRAME still a 290 group");
    let t2010 = text("2010");
    assert!(has_pair(&t2010, "9", "$DIMTXTDIRECTION"), "2010: $DIMTXTDIRECTION");
    assert_eq!(var_group(&t2010, "$XCLIPFRAME"), Some(("280".into(), "1".into())), "2010: $XCLIPFRAME as a 280 group");
    let t2013 = text("2013");
    assert!(has_pair(&t2013, "9", "$REQUIREDVERSIONS") && has_pair(&t2013, "160", "0"), "2013: $REQUIREDVERSIONS");
    let t2018 = text("2018");
    assert_eq!(t2013.replace("  1\r\nAC1027", "  1\r\nAC1032"), t2018, "2018 is 2013 with another tag in everything else");
    assert!(!has_pair(&text("2000"), "9", "$SORTENTS"), "2000 stays as it was");
}

#[test]
fn text_is_utf8_from_2007() {
    let d = load(&sample());
    let t2004 = String::from_utf8(dxf2000::write_dxf_version(&d, "2004", false).expect("saves").0).expect("ascii");
    assert!(t2004.is_ascii(), "2004 is a code-page file: everything else is \\U+XXXX");
    assert!(t2004.contains("\\U+00E9"), "2004: é as an escape");
    for v in ["2007", "2010", "2013", "2018"] {
        let text = String::from_utf8(dxf2000::write_dxf_version(&d, v, false).expect("saves").0).expect("utf8");
        assert!(text.contains("Détail ⌀20 50°"), "{v}: the text as UTF-8, no escapes");
        assert!(!text.contains("\\U+00E9"), "{v}: no escape for é");
    }
}

#[test]
fn binary_round_trip() {
    let d = load(&sample());
    let want = kinds(&sample());
    for (v, tag) in [("2004", "AC1018"), ("2007", "AC1021"), ("2018", "AC1032")] {
        let (bytes, report) = dxf2000::write_dxf_version(&d, v, true).expect("saves");
        assert!(dxf_binary::is_binary_dxf(&bytes), "{v}: the signature");
        let bin = dxf_binary::binary_dxf_to_text(&bytes, false).expect("reads the binary");
        assert_eq!(bin.version, tag, "{v}: the header names the version");
        let back = dxf_read::read_dxf(&bin.text).expect("reads back");
        assert_eq!(kinds(&back), want, "{v}: the same entities through binary");
        assert!(report["notes"].is_array(), "{v}: a report");
        // through the import path the app uses
        let imported = cc_io_cad::import_bytes("drawing.dxf", &bytes).expect("imports a binary DXF");
        assert_eq!(kinds(&imported), want, "{v}: import_bytes reads the binary file");
    }
    // a 2007 binary DXF keeps its UTF-8 text
    let bin = dxf_binary::binary_dxf_to_text(&dxf2000::write_dxf_version(&d, "2018", true).expect("saves").0, false).expect("reads");
    assert!(bin.text.contains("Détail ⌀20 50°"));
}

/// A file with an entity and objects the port does not model: MESH, a class of its own, and a dictionary chain with an
/// XRECORD under a key the writer must rename to its new root dictionary.
const UNKNOWN: &str = "0\r\nSECTION\r\n2\r\nHEADER\r\n9\r\n$ACADVER\r\n1\r\nAC1032\r\n9\r\n$DWGCODEPAGE\r\n3\r\nANSI_1252\r\n0\r\nENDSEC\r\n\
0\r\nSECTION\r\n2\r\nCLASSES\r\n0\r\nCLASS\r\n1\r\nMESH\r\n2\r\nAcDbSubDMesh\r\n3\r\nObjectDBX Classes\r\n90\r\n4095\r\n91\r\n0\r\n280\r\n0\r\n281\r\n0\r\n0\r\nENDSEC\r\n\
0\r\nSECTION\r\n2\r\nTABLES\r\n0\r\nTABLE\r\n2\r\nLAYER\r\n5\r\n2\r\n70\r\n1\r\n\
0\r\nLAYER\r\n5\r\n10\r\n100\r\nAcDbSymbolTableRecord\r\n100\r\nAcDbLayerTableRecord\r\n2\r\nWalls\r\n70\r\n0\r\n62\r\n1\r\n6\r\nContinuous\r\n0\r\nENDTAB\r\n0\r\nENDSEC\r\n\
0\r\nSECTION\r\n2\r\nBLOCKS\r\n0\r\nENDSEC\r\n\
0\r\nSECTION\r\n2\r\nENTITIES\r\n0\r\nLINE\r\n5\r\n20\r\n8\r\nWalls\r\n10\r\n0.0\r\n20\r\n0.0\r\n11\r\n10.0\r\n21\r\n0.0\r\n\
0\r\nMESH\r\n5\r\nA0\r\n8\r\nWalls\r\n100\r\nAcDbSubDMesh\r\n71\r\n2\r\n0\r\nENDSEC\r\n\
0\r\nSECTION\r\n2\r\nOBJECTS\r\n0\r\nDICTIONARY\r\n5\r\nC\r\n330\r\n0\r\n100\r\nAcDbDictionary\r\n281\r\n1\r\n3\r\nACAD_GROUP\r\n350\r\nG\r\n3\r\nMYDATA\r\n350\r\nD\r\n0\r\nDICTIONARY\r\n5\r\nG\r\n330\r\nC\r\n\
0\r\nDICTIONARY\r\n5\r\nD\r\n330\r\nC\r\n100\r\nAcDbDictionary\r\n281\r\n1\r\n3\r\nSUB\r\n350\r\nE\r\n\
0\r\nXRECORD\r\n5\r\nE\r\n330\r\nD\r\n100\r\nAcDbXrecord\r\n1\r\nkept payload\r\n0\r\nENDSEC\r\n0\r\nEOF\r\n";

fn unknown_doc() -> Doc {
    let v = dxf_read::read_dxf(UNKNOWN).expect("reads the file");
    assert!(!v["meta"]["dxfKeep"].is_null(), "the unknown records were scanned");
    load(&v)
}

#[test]
fn keeps_unknown_entities_and_objects() {
    let d = unknown_doc();
    let (bytes, report) = dxf2000::write_dxf_version(&d, "2018", false).expect("saves");
    let text = String::from_utf8(bytes).expect("utf8");
    // the entity keeps its type, handle and layer
    assert!(text.contains("MESH"), "the MESH entity is in the file");
    assert!(has_pair(&text, "5", "A0") && has_pair(&text, "8", "Walls"), "its handle and layer");
    // the class record comes back
    assert!(has_pair(&text, "1", "MESH") && has_pair(&text, "2", "AcDbSubDMesh"), "its class");
    // the objects: the dictionary chain and its XRECORD, with their handles
    assert!(text.contains("XRECORD") && text.contains("kept payload"), "the XRECORD is in the file");
    assert!(has_pair(&text, "5", "E") && has_pair(&text, "330", "D"), "its handle and owner are kept");
    // the root dictionary names the kept dictionary, and the owner chain is renamed to the writer's root
    assert!(has_pair(&text, "3", "MYDATA") && has_pair(&text, "350", "D"), "the root entry is kept");
    let n = notes(&report);
    assert!(n.contains("object") && n.contains("kept"), "the report says what was kept: {n}");
    // handles above the kept ones: $HANDSEED is above 0xA0
    let seed = header_value(&text, "$HANDSEED").unwrap_or_default();
    assert!(u64::from_str_radix(&seed, 16).unwrap_or(0) > 0xA0, "HANDSEED {seed}");
    // and a second read/save keeps them again
    let v2 = dxf_read::read_dxf(&text).expect("reads the saved file");
    let d2 = load(&v2);
    let again = String::from_utf8(dxf2000::write_dxf_version(&d2, "2018", false).expect("saves again").0).expect("utf8");
    assert!(again.contains("MESH") && again.contains("XRECORD") && again.contains("kept payload"), "kept across saves");
}

#[test]
fn kept_objects_older_than_the_version_are_left_out_and_said() {
    let d = unknown_doc();
    let (bytes, report) = dxf2000::write_dxf_version(&d, "2004", false).expect("saves");
    let text = String::from_utf8(bytes).expect("ascii");
    assert!(!text.contains("MESH"), "MESH needs 2010: left out of a 2004 file");
    assert!(!has_pair(&text, "1", "MESH"), "its class too");
    assert!(text.contains("XRECORD") && text.contains("kept payload"), "an XRECORD exists in 2004: kept");
    let n = notes(&report);
    assert!(n.contains("left out"), "the report says what was left out: {n}");
}

#[test]
fn no_keep_option_leaves_them_out() {
    let d = unknown_doc();
    let opts = dxf2000::DxfOpts { version: "2018".into(), binary: false, no_keep: true };
    let (bytes, _) = dxf2000::write_dxf_version_with(&d, &opts, cc_io_cad::i18n::Catalog::en()).expect("saves");
    let text = String::from_utf8(bytes).expect("utf8");
    assert!(!text.contains("MESH") && !text.contains("XRECORD"), "no kept object with no_keep");
    // the drawing itself is still there
    assert!(text.contains("LINE") && text.contains("Walls"));
}

#[test]
fn a_nul_in_text_survives_text_and_binary_saves() {
    // a NUL in a string is a real value: no writer may silently turn it into a space
    let d = load(&json!({
        "entities": [{ "type": "text", "layer": "0", "x": 0, "y": 0, "h": 2.5, "rot": 0, "s": "A\u{0}B", "ha": "left", "va": "baseline" }]
    }));
    for binary in [false, true] {
        let (bytes, _) = dxf2000::write_dxf_version(&d, "2018", binary).expect("saves");
        let text = if binary {
            dxf_binary::binary_dxf_to_text(&bytes, false).expect("reads the binary").text
        } else {
            String::from_utf8(bytes).expect("text DXF is UTF-8")
        };
        assert!(text.contains("\\U+0000"), "binary={binary}: the NUL is written as its escape");
        let back = dxf_read::read_dxf(&text).expect("reads back");
        let s = back["entities"].as_array().and_then(|a| a.first()).and_then(|e| e["s"].as_str()).unwrap_or_default();
        assert_eq!(s, "A\u{0}B", "binary={binary}: the value comes back unchanged");
    }
}

#[test]
fn save_bytes_offers_every_version() {
    let d = load(&sample());
    for v in ["dxf2004", "dxf2004b", "dxf2007", "dxf2010", "dxf2013", "dxf2018", "dxf2018b"] {
        assert!(cc_io_cad::SAVE_FORMATS.contains(&v), "{v} is a save format");
        let (bytes, ext, _) = cc_io_cad::save_bytes(&d, v, Some(1_791_720_000_000.0)).expect("saves");
        assert_eq!(ext, "dxf");
        let binary = v.ends_with('b');
        assert_eq!(dxf_binary::is_binary_dxf(&bytes), binary, "{v}");
    }
}
