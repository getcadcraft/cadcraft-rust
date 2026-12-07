//! Plot style tables (0.12.1 ORS3.2, `plotstyle.js` / `stb.js` / `ctb.js`): the cleaning and the caps, the pens a
//! stroke prints with (pinned by running the reference under node), the built-in tables, and reading a real `.ctb` and
//! `.stb` written by the reference itself (`tests/data/site.ctb` / `site.stb`, made with `writeTable` from the tag
//! `cadcraft-v0.12.1` worktree).

use cc_cad::Doc;
use cc_io_cad::plotstyle::{
    self, BUILTIN, Pen, PlotStyleTable, aci_of, apply_pen, builtin_table, clean_table, find_table, pen_style_of, read_table_bytes,
    set_pens, style_of, table_names,
};
use serde_json::{Value, json};

fn table(v: Value) -> PlotStyleTable {
    clean_table(Some(&v)).expect("a usable table")
}

#[test]
fn a_table_is_cleaned_and_capped_as_the_reference_does() {
    // the name loses a `.ctb` and its case is kept; only pens that differ from the default are stored
    let t = table(json!({ "name": "Plot.CTB", "description": "test", "pens": {
        "1": { "color": "#FF0000", "lw": 0.35, "screen": 50 },
        "2": { "gray": true },
        "3": { "lw": 0.5, "cap": "butt", "join": "miter" },
        "4": { "color": "#ffffff", "screen": 100 },
        "7": { "color": "#112233", "lw": 0.001 },
        "8": { "fill": "solid" },
        "999": { "color": "#000000" },
        "x": { "color": "#000000" }
    }, "lwList": [0.5, 0.13, 0.13, 9, 0.25], "ltScale": 2 }));
    assert_eq!(t.name, "Plot");
    assert_eq!(t.lw_list, vec![0.13, 0.25, 0.5]);
    assert_eq!(t.lt_scale, Some(2.0));
    assert_eq!(t.pens.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4, 7]);
    assert_eq!(t.pens.get(&1).map(|p| (p.color.as_deref(), p.lw, p.screen)), Some((Some("#ff0000"), Some(0.35), 50)));
    assert_eq!(t.pens.get(&4).and_then(|p| p.color.as_deref()), Some("#ffffff"), "an explicit colour is a pen, even at full ink");
    assert_eq!(t.pens.get(&8).and_then(|p| p.fill.as_deref()), None, "a solid fill is the default");
    // reserved names and unusable ones are refused
    assert_eq!(clean_table(Some(&json!({ "name": "colour" }))).err(), Some("reserved"));
    assert_eq!(clean_table(Some(&json!({ "name": "bad/name" }))).err(), Some("name"));
    assert_eq!(clean_table(Some(&json!([1, 2]))).err(), Some("shape"));
    // the drawing keeps at most 50 tables, one of a name, and a model choice must be a usable name
    let mut tables: Vec<Value> = Vec::new();
    for i in 0..60 {
        tables.push(json!({ "name": format!("T{i}") }));
    }
    tables.push(json!({ "name": "t0" }));
    let ps = plotstyle::clean_plot_styles(Some(&json!({ "tables": tables, "model": "T3.CTB", "layouts": { "Sheet 1": "T4" } })));
    assert_eq!(ps.tables.len(), 50, "MAX_TABLES");
    assert_eq!(ps.model, "T3", "the model's name loses the extension");
    assert_eq!(ps.layouts.get("Sheet 1").map(String::as_str), Some("T4"));
    assert_eq!(
        plotstyle::clean_plot_styles(Some(&json!({ "tables": [], "model": "Nope" }))).model,
        "Nope",
        "a table it does not have plots as drawn"
    );
}

#[test]
fn a_named_table_keeps_normal_first_and_names_styles() {
    let t = table(json!({ "name": "N", "named": true, "styles": [
        { "name": "Red", "color": "#ff0000", "lw": 0.5 },
        { "name": "normal" },
        { "name": "Red" },
        { "name": "bad/name" },
        { "name": "Screened", "screen": 40 }
    ] }));
    assert!(t.named);
    assert_eq!(plotstyle::style_names(&t), vec!["normal", "Red", "Screened"]);
    assert_eq!(style_of(&t, "RED"), t.styles[1].pen, "a style is found without case");
    // an unknown named style prints with the first style (Normal)
    assert_eq!(style_of(&t, "Nope"), t.styles[0].pen);
    assert_eq!(style_of(&t, ""), t.styles[0].pen);
    // an object's own style wins over its layer's; Normal and '' mean the object's own look
    assert_eq!(plotstyle::named_pen(&t, "Red", "Screened"), Some(t.styles[1].pen.clone()));
    assert_eq!(plotstyle::named_pen(&t, "", "Screened"), Some(t.styles[2].pen.clone()));
    assert_eq!(plotstyle::named_pen(&t, "", ""), None);
    assert_eq!(plotstyle::named_pen(&t, "Normal", ""), None);
    // an unknown object style falls back to the layer's style (the reference's namedDoc applied it already)
    assert_eq!(plotstyle::named_pen(&t, "Nope", "Red"), Some(t.styles[1].pen.clone()));
    // setPens edits one colour and drops a pen back at the default
    let colour = table(json!({ "name": "C", "pens": { "1": { "color": "#ff0000" } } }));
    let changed = set_pens(&colour, &[1, 2], &Pen { lw: Some(0.5), ..Pen::default() });
    assert_eq!(changed.pens.get(&1).and_then(|p| p.lw), Some(0.5));
    assert_eq!(changed.pens.get(&1).and_then(|p| p.color.clone()), None, "the patch replaced the colour too (the reference's setPens)");
    assert_eq!(changed.pens.get(&2).and_then(|p| p.lw), Some(0.5));
}

#[test]
fn pens_print_as_pinned_by_the_reference() {
    let t = table(json!({ "name": "P", "pens": {
        "1": { "color": "#00ff00", "lw": 0.35, "screen": 50 },
        "2": { "gray": true },
        "7": { "color": "#112233", "lw": 0.001 },
        "3": { "lw": 0.5 }
    }, "lwList": [0.13, 0.25, 0.5] }));
    // ACI 1 (red) takes pen 1: green, screened 50% toward white, its lineweight snapped to the table's list
    assert_eq!(t.pens.len(), 4, "four pens");
    assert_eq!(aci_of("#ff0000"), 1, "red is ACI 1");
    let p = apply_pen(Some(&t), "#ff0000", -3.0);
    assert_eq!((p.color.as_str(), p.lw), ("#80ff80", 0.25));
    // ACI 2 (yellow) is printed as its gray
    let p = apply_pen(Some(&t), "#ffff00", -3.0);
    assert_eq!((p.color.as_str(), p.lw), ("#e2e2e2", -3.0));
    // 'ink' is ACI 7: its pen's colour, its 0.001 mm lineweight gone to 0.13
    let p = apply_pen(Some(&t), "ink", -3.0);
    assert_eq!((p.color.as_str(), p.lw), ("#112233", 0.13));
    // a pen's lineweight wins over the object's (ACI 3: 0.5 mm), snapped to the table's list
    let p = apply_pen(Some(&t), "#00ff00", 0.2);
    assert_eq!((p.color.as_str(), p.lw), ("#00ff00", 0.5));
    // no table: as drawn, 'ink' black; the built-ins
    assert_eq!(apply_pen(None, "#123456", 0.35), plotstyle::AppliedPen { color: "#123456".into(), lw: 0.35, cap: None, join: None });
    assert_eq!(apply_pen(None, "ink", -3.0).color, "#000000");
    assert_eq!(apply_pen(builtin_table("monochrome").as_ref(), "#ff0000", -3.0).color, "#000000");
    assert_eq!(apply_pen(builtin_table("grayscale").as_ref(), "#ff0000", -3.0).color, "#4c4c4c");
    assert_eq!(apply_pen(builtin_table("colour").as_ref(), "#ff0000", -3.0).color, "#ff0000");
    assert_eq!(aci_of("#ff0000"), 1);
    assert_eq!(aci_of("ink"), 7);
    assert_eq!(aci_of("#ffffff"), 255);
    assert_eq!(aci_of("#123456"), 148);
    // the pen's linetype and fill are read (the plot applies colours and lineweights; the rest is kept)
    let with_lt = table(json!({ "name": "L", "pens": { "1": { "lt": "DASHED", "fill": "crosshatch" } } }));
    assert_eq!(pen_style_of(Some(&with_lt), "#ff0000"), (Some("DASHED".into()), Some("crosshatch".into())));
}

#[test]
fn builtins_are_reserved_and_named() {
    assert_eq!(table_names(&plotstyle::clean_plot_styles(None)).len(), 3);
    for b in BUILTIN {
        let t = builtin_table(b).expect(b);
        assert_eq!(t.name, b);
        assert!(t.pens.len() == if b == "colour" { 0 } else { 255 });
    }
    assert!(builtin_table("nope").is_none());
    let ps = plotstyle::clean_plot_styles(Some(&json!({ "tables": [{ "name": "Site.CTB" }] })));
    assert_eq!(find_table(&ps, "site").map(|t| t.name), Some("Site".to_string()));
    assert!(find_table(&ps, "").is_none());
}

/// The reference's own `.ctb` (a small colour table written by `stb.js` `writeTable`): its pens come back.
#[test]
fn the_reference_colour_table_is_read() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/site.ctb")).expect("site.ctb");
    let (r, kind) = read_table_bytes(&bytes).expect("a colour table");
    assert_eq!(kind, "colour");
    assert_eq!(r.notes, vec!["colour_order", "lineweight_zero", "not_read"]);
    let t = r.table;
    assert_eq!((t.name.as_str(), t.named, t.description.as_str()), ("ctb", false, "Site plan pens"));
    assert_eq!(t.pens.len(), 4);
    let p = t.pens.get(&1).expect("pen 1");
    // the writer stores a lineweight as an index into its own list, so 0.35 went into the file as 0.25 (the nearest)
    assert_eq!((p.color.as_deref(), p.screen, p.lw), (Some("#00aa00"), 60, Some(0.25)));
    // a gray pen is written as the gray of its colour (the file has no gray flag), so it reads back as that colour
    assert_eq!(t.pens.get(&2).and_then(|p| p.color.as_deref()), Some("#e2e2e2"));
    assert_eq!(t.pens.get(&2).map(|p| p.gray), Some(false));
    let p = t.pens.get(&3).expect("pen 3");
    assert_eq!((p.lw, p.cap.as_deref(), p.join.as_deref()), (Some(0.25), Some("butt"), Some("miter")));
    let p = t.pens.get(&7).expect("pen 7");
    assert_eq!((p.color.as_deref(), p.lw), (Some("#112233"), Some(0.5)));
}

/// The reference's own `.stb`: its named styles come back, Normal first.
#[test]
fn the_reference_named_table_is_read() {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/site.stb")).expect("site.stb");
    let (r, kind) = read_table_bytes(&bytes).expect("a named table");
    assert_eq!(kind, "named");
    let t = r.table;
    assert_eq!((t.name.as_str(), t.named), ("stb", true));
    assert_eq!(plotstyle::style_names(&t), vec!["Normal", "Walls", "Screened", "Green"]);
    assert_eq!(t.styles[1].pen.color.as_deref(), Some("#000000"));
    assert_eq!(t.styles[1].pen.lw, Some(0.7));
    assert_eq!(t.styles[2].pen.screen, 30);
    assert_eq!(t.styles[3].pen.color.as_deref(), Some("#00ff00"));
    assert_eq!(t.styles[0].pen, Pen::default(), "the first style is Normal");
}

#[test]
fn a_damaged_or_oversized_table_is_refused() {
    assert_eq!(read_table_bytes(b"short").err(), Some("not_ctb"));
    let mut junk = b"PIAFILEVERSION_2.0,STYLEFILEVERSION_1,compressed\r\npmzlibcodec\r\n".to_vec();
    junk.extend_from_slice(&[0x78, 0x9c, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert_eq!(read_table_bytes(&junk).err(), Some("not_ctb"));
    let big = vec![0u8; 8 * 1024 * 1024 + 1];
    assert_eq!(read_table_bytes(&big).err(), Some("big"));
    // a compressed body that is not a table is no table
    assert_eq!(read_table_bytes(b"PIAFILEVERSION_2.0,STYLEFILEVERSION_1,compressed\r\npmzlibcodec\r\n").err(), Some("not_ctb"));
}

#[test]
fn the_drawing_keeps_its_tables_and_the_model_choice() {
    let mut d = Doc::new();
    d.load(&json!({
        "layers": [{ "name": "0" }, { "name": "WALLS", "pstyle": "Walls" }],
        "meta": { "plotStyles": {
            "tables": [{ "name": "Site", "named": true, "styles": [{ "name": "Normal" }, { "name": "Walls", "lw": 0.7 }] }],
            "model": "Site",
            "layouts": { "Sheet 1": "Site" }
        } }
    }));
    let ps = plotstyle::clean_plot_styles(d.meta.get("plotStyles"));
    assert_eq!(ps.tables.len(), 1);
    assert_eq!(plotstyle::style_name_for(&ps, None), "Site");
    assert_eq!(plotstyle::style_name_for(&ps, Some("Sheet 1")), "Site");
    assert_eq!(plotstyle::style_name_for(&ps, Some("No sheet")), "");
    // the layer's named style survives the document's own layer normalisation (it rides Layer.extra)
    let walls = d.layers.get("WALLS").expect("WALLS");
    assert_eq!(plotstyle::layer_style(walls), "Walls");
    // assigning a table the drawing does not have changes nothing
    assert!(plotstyle::assign(&ps, None, "Nope").is_none());
    let assigned = plotstyle::assign(&ps, Some("Sheet 2"), "site").expect("a table it has");
    assert_eq!(plotstyle::style_name_for(&assigned, Some("Sheet 2")), "Site");
}

#[test]
fn the_tables_travel_through_dxf_and_dwg_in_the_drawings_own_block() {
    let mut d = Doc::new();
    d.load(&json!({ "meta": { "units": "millimeters" },
        "entities": [{ "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 10, "y2": 10 }] }));
    let src = json!({
        "tables": [
            { "name": "Site pens", "pens": { "1": { "color": "#00aa00", "lw": 0.35 } }, "lwList": [0.13, 0.25] },
            { "name": "Site styles", "named": true, "styles": [{ "name": "Normal" }, { "name": "Walls", "lw": 0.7 }] }
        ],
        "model": "Site pens",
        "layouts": { "Sheet 1": "Site styles" }
    });
    d.meta.insert("plotStyles".into(), plotstyle::to_value(&plotstyle::clean_plot_styles(Some(&src))));
    let want = plotstyle::clean_plot_styles(d.meta.get("plotStyles"));
    let read = |v: &Value| {
        let mut d = Doc::new();
        d.load(v);
        plotstyle::clean_plot_styles(d.meta.get("plotStyles"))
    };
    for (kind, name) in [("dxf12", "Plan.dxf"), ("dxf2000", "Plan.dxf")] {
        let bytes = cc_io_cad::save_bytes(&d, kind, None).expect(kind).0;
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("CADCRAFT_PLOTSTYLES"), "{kind} holds the block");
        assert!(text.contains("CCPLOT:0:"), "{kind} numbers the pieces");
        let v = cc_io_cad::import_bytes(name, &bytes).expect("open");
        assert_eq!(read(&v), want, "{kind}");
    }
    for version in ["2000", "2004", "2007", "2010", "2013", "2018"] {
        let bytes = cc_io_cad::save_bytes(&d, version, Some(0.0)).expect(version).0;
        let v = cc_io_cad::import_bytes("Plan.dwg", &bytes).expect("open");
        assert_eq!(read(&v), want, "{version}");
    }
}
