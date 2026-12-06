//! plot.js port (M4.12): the 0.5 `bin/test-cadcraft.mjs` "Plot to PDF" checks that need no PDF reader, plus the
//! file's own structure (every xref offset lands on its object; the deflated content inflates to the plain one).
//! Byte parity with the frozen JS is `forks/tools/plotdiff.mjs`.

use cc_cad::Doc;
use cc_io_cad::plot::{
    PlotOpts, display_list, display_list_with, extents_of, model_sheet, parse_scale, plot_pdf, scale_label, to_pdf, win_ansi,
};
use serde_json::json;

fn doc() -> Doc {
    let mut d = Doc::new();
    d.load(&json!({
        "meta": { "name": "Plan", "units": "millimeters" },
        "layers": [{ "name": "0" }, { "name": "NOPLOT", "plot": false }],
        "entities": [
            { "id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1000, "y2": 0 },
            { "id": 2, "type": "circle", "layer": "0", "cx": 500, "cy": 300, "r": 200, "color": 1 },
            { "id": 3, "type": "text", "layer": "0", "x": 0, "y": 600, "h": 50, "s": "Room → 1" },
            { "id": 4, "type": "line", "layer": "NOPLOT", "x1": 0, "y1": 0, "x2": 0, "y2": 5000 },
            { "id": 5, "type": "hatch", "layer": "0", "solid": true, "loops": [[0, 0, 100, 0, 100, 100]] }
        ]
    }));
    d
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}
fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).rposition(|w| w == needle)
}
fn line_at(b: &[u8], at: usize) -> &str {
    let rest = &b[at..];
    let end = rest.iter().position(|c| *c == b'\n').unwrap_or(rest.len());
    std::str::from_utf8(&rest[..end]).unwrap_or("")
}

/// Every xref offset lands on its `N 0 obj` (byte offsets, on bytes: the binary comment line is not UTF-8).
fn offsets_ok(pdf: &[u8]) -> bool {
    let Some(x) = rfind(pdf, b"startxref\n") else { return false };
    let at: usize = line_at(pdf, x + 10).trim().parse().unwrap();
    assert_eq!(line_at(pdf, at), "xref");
    let head = line_at(pdf, at + 5);
    let n: usize = head.split(' ').nth(1).unwrap().parse().unwrap();
    let mut pos = at + 5 + head.len() + 1 + 20; // past the free entry (20 bytes)
    for k in 1..n {
        let off: usize = line_at(pdf, pos)[..10].parse().unwrap();
        if !pdf[off..].starts_with(format!("{k} 0 obj").as_bytes()) {
            return false;
        }
        pos += 20;
    }
    true
}

#[test]
fn model_plot_fitted_and_at_a_scale() {
    let d = doc();
    let r = plot_pdf(&d, &PlotOpts { date_ms: 1_792_000_000_000.0, ..PlotOpts::default() }).unwrap();
    assert!(r.pdf.bytes.starts_with(b"%PDF-1.4\n") && r.pdf.bytes.ends_with(b"%%EOF\n"));
    assert!(offsets_ok(&r.pdf.bytes), "every xref offset lands on its object");
    assert!(r.scale.as_deref().unwrap().ends_with("(fitted)") && r.fits);
    assert_eq!(r.pdf.missing, 1, "the arrow prints as ?");
    let s = plot_pdf(&d, &PlotOpts { scale: Some("1:50".into()), paper: "iso-a4".into(), ..PlotOpts::default() }).unwrap();
    assert_eq!(s.scale.as_deref(), Some("1:50"));
    let big = plot_pdf(&d, &PlotOpts { scale: Some("1:1".into()), paper: "iso-a4".into(), ..PlotOpts::default() }).unwrap();
    assert!(!big.fits, "1:1 of a metre-wide plan does not fit on A4");
    assert!(plot_pdf(&d, &PlotOpts { scale: Some("nonsense".into()), ..PlotOpts::default() }).is_err());
    assert!(plot_pdf(&d, &PlotOpts { layout: Some("Nope".into()), ..PlotOpts::default() }).is_err());
    assert!(plot_pdf(&Doc::new(), &PlotOpts::default()).is_err(), "nothing to plot");
}

#[test]
fn no_plot_layers_are_left_out_and_the_deflated_stream_is_the_plain_one() {
    let d = doc();
    let ext = extents_of(&d).unwrap();
    assert!(ext.max_y < 5000.0, "the NOPLOT line is not in the extents");
    let sheet = model_sheet(&d, &ext, "iso-a3", false, None);
    let list = display_list(&d, &sheet, false);
    let plain = to_pdf(&list, 0.25, "Plan", 0.0, false);
    let packed = to_pdf(&list, 0.25, "Plan", 0.0, true);
    let stream = |b: &[u8]| -> Vec<u8> {
        let i = find(b, b"stream\n").unwrap() + 7;
        let j = rfind(b, b"\nendstream").unwrap();
        b[i..j].to_vec()
    };
    let inflated = miniz_oxide::inflate::decompress_to_vec_zlib(&stream(&packed.bytes)).unwrap();
    assert_eq!(inflated, stream(&plain.bytes));
    let text = String::from_utf8(inflated).unwrap();
    assert!(text.contains(" rg") && text.contains("BT /F1 1 Tf"), "a colour fill and Helvetica text");
}

#[test]
fn scales_and_text_encoding() {
    let mut d = doc();
    assert_eq!(parse_scale(&d, Some("fit")), Ok(None));
    assert_eq!(parse_scale(&d, Some("1:100")), Ok(Some(100.0)));
    assert_eq!(parse_scale(&d, Some("2:1")), Ok(Some(0.5)));
    d.meta.insert("units".into(), json!("inches"));
    assert_eq!(parse_scale(&d, Some("1/4\" = 1'-0\"")), Ok(Some(48.0)));
    assert_eq!(scale_label(&d, "mm", cc_io_cad::plot::s_of(&d, "mm", 48.0)), "1/4\" = 1'-0\"");
    let (s, w, miss) = win_ansi("a(b)\\ é ✓");
    assert_eq!(s, "a\\(b\\)\\\\ \\351 ?");
    assert!(w > 0.0 && miss == 1);
}

#[test]
fn hostile_objects_do_not_panic() {
    let mut d = Doc::new();
    d.load(&json!({ "entities": [
        { "id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1e308, "y2": -1e308 },
        { "id": 2, "type": "text", "layer": "0", "x": 0, "y": 0, "h": 1e-300, "s": "\u{0}\u{1F600}" },
        { "id": 3, "type": "arc", "layer": "0", "cx": 0, "cy": 0, "r": 5, "a0": 0, "a1": 1e9 }
    ]}));
    let _ = plot_pdf(&d, &PlotOpts::default());
    let _ = plot_pdf(
        &d,
        &PlotOpts {
            window: Some(cc_cad_geom::geom::Bounds { min_x: f64::NAN, min_y: 0.0, max_x: 1.0, max_y: 1.0 }),
            ..PlotOpts::default()
        },
    );
}

/// pictures.js `pdfImage` with a dpi cap: the size, the pixels (FNV-1a of the inflated RGB and alpha) and the
/// shrunk / kept flags as the frozen 0.5 JS gives them (tests/data/pics, made with Pillow for these tests).
#[test]
fn pdf_image_matches_the_js() {
    use cc_cad::pictures::PicRec;
    use cc_io_cad::pdfimage::pdf_image;
    let fnv = |b: &[u8]| b.iter().fold(0x811c_9dc5u32, |h, x| (h ^ u32::from(*x)).wrapping_mul(0x0100_0193));
    let file = |n: &str| std::fs::read(format!("{}/tests/data/pics/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    // (file, mm wide, mm high, dpi, w, h, rgb hash, alpha hash (0 = none), shrunk, kept): node dpicheck.mjs
    type Case = (&'static str, f64, f64, f64, u32, u32, u32, u32, bool, bool);
    let cases: &[Case] = &[
        ("rgba.png", 5.0, 4.0, 150.0, 30, 24, 0x8ea3d8ad, 0x83d82d15, true, false),
        ("rgba.png", 3.3, 2.1, 300.0, 39, 25, 0xa5cac187, 0xf1bda121, true, false),
        ("pal.png", 1.0, 1.0, 150.0, 6, 6, 0x17c897a9, 0xf31fc30d, true, false),
        ("gray16.png", 1.7, 1.2, 150.0, 10, 7, 0x9f907957, 0x0, true, false),
        ("photo.jpg", 2.0, 2.0, 300.0, 64, 48, 0x4fcdf684, 0x0, false, true),
        ("photo.jpg", 20.0, 20.0, 300.0, 64, 48, 0x4fcdf684, 0x0, false, false),
        ("rgba.png", 100.0, 100.0, 150.0, 40, 30, 0x8e3cf73d, 0x8c2caced, false, false),
    ];
    for &(n, mw, mh, dpi, w, h, rgb, a, shrunk, kept) in cases {
        let bytes = file(n);
        let (mime, pw, ph) = cc_cad::pictures::sniff_picture(&bytes).unwrap();
        let rec = PicRec { name: n.into(), bytes: bytes.into(), mime, w: pw, h: ph };
        let im = pdf_image(&rec, dpi, mw, mh).unwrap();
        let px = if im.filter == "FlateDecode" { miniz_oxide::inflate::decompress_to_vec_zlib(&im.data).unwrap() } else { im.data.clone() };
        let al = im.smask.as_ref().map_or(0, |s| fnv(&miniz_oxide::inflate::decompress_to_vec_zlib(s).unwrap()));
        assert_eq!((im.w, im.h, fnv(&px), al, im.shrunk, im.kept), (w, h, rgb, a, shrunk, kept), "{n} {mw}×{mh} mm at {dpi} dpi");
    }
}

/// plot.js `num`: the fast `{:.4}` path gives what `toFixed(4)` gives (the exact path), halfway values included.
#[test]
fn num_matches_to_fixed() {
    let slow = |v: f64| -> String {
        if !v.is_finite() {
            return "0".into();
        }
        let s = cc_cad::js::to_fixed_exact(if v.abs() < 5e-5 { 0.0 } else { v }, 4);
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
    };
    let mut vals = vec![
        0.0,
        -0.0,
        5e-5,
        -5e-5,
        4.9999e-5,
        0.03125,
        -0.03125,
        1.00005,
        2.5e-4,
        0.15625,
        123.45675,
        1e15,
        -3e17,
        4.5e11,
        1e21,
        f64::NAN,
    ];
    let mut x = 0x1234_5678_9abc_def0u64;
    for _ in 0..200_000 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        let m = (x >> 11) as f64 / (1u64 << 53) as f64;
        let e = ((x & 0x3f) as i32) - 24;
        let v = (m - 0.5) * 2f64.powi(e);
        vals.push(v);
        vals.push((v * 32.0).round() / 32.0);
        vals.push((v * 20000.0).round() / 20000.0);
    }
    for v in vals {
        assert_eq!(cc_io_cad::plot::num(v), slow(v), "{v:e}");
    }
}

// ---- 0.12.1 S6a (ORS3.2): plot style tables colour and weigh what a sheet draws

fn styled_doc(style: &str) -> Doc {
    let mut d = Doc::new();
    let xd = if style.is_empty() { json!(null) } else { json!({ "CADCRAFT_PSTYLE": [[1000, style]] }) };
    d.load(&json!({
        "meta": { "name": "Pens", "units": "millimeters",
            "plotStyles": { "tables": [{ "name": "Site", "pens": {
                "1": { "color": "#00ff00", "lw": 0.5, "cap": "butt", "join": "miter" },
                "3": { "screen": 50 }
            }, "lwList": [0.13, 0.5] }], "model": "Site" } },
        "layers": [{ "name": "0" }, { "name": "WALLS", "color": 1 }, { "name": "DIMS", "pstyle": "Heavy" }],
        "entities": [
            { "id": 1, "type": "line", "layer": "WALLS", "x1": 0, "y1": 0, "x2": 100, "y2": 0 },
            { "id": 2, "type": "text", "layer": "0", "x": 0, "y": 10, "h": 5, "s": "A" },
            { "id": 3, "type": "circle", "layer": "0", "cx": 50, "cy": 50, "r": 10, "color": 3 },
            { "id": 4, "type": "line", "layer": "DIMS", "x1": 0, "y1": 20, "x2": 10, "y2": 20, "xd": xd }
        ]
    }));
    d
}

#[test]
fn a_colour_table_sets_the_printed_colour_and_lineweight() {
    use cc_io_cad::plotstyle;
    let d = styled_doc("");
    let ext = extents_of(&d).unwrap();
    let sheet = model_sheet(&d, &ext, "iso-a3", false, None);
    let ps = plotstyle::clean_plot_styles(d.meta.get("plotStyles"));
    let table = plotstyle::find_table(&ps, "Site").expect("the drawing's table");
    let list = display_list_with(&d, &sheet, false, Some(&table));
    let strokes: Vec<_> = list.views.iter().flat_map(|v| v.strokes.iter()).collect();
    // the line on WALLS (ACI 1) prints green, 0.5 mm, with the pen's end and join
    let walls = strokes.iter().find(|s| s.color == "#00ff00").expect("WALLS prints green");
    assert_eq!((walls.lw, walls.cap.as_deref(), walls.join.as_deref()), (0.5, Some("butt"), Some("miter")));
    // the circle's own colour (ACI 3) is screened 50%
    assert!(
        strokes.iter().any(|s| s.color == "#80ff80"),
        "the circle prints screened: {:?}",
        strokes.iter().map(|s| (&s.color, s.lw)).collect::<Vec<_>>()
    );
    // and the text's ink is not in the table: black, as drawn
    assert_eq!(list.views.iter().flat_map(|v| v.texts.iter()).next().map(|t| t.color.as_str()), Some("#000000"));
    // no table, mono: everything black, and the weights stay the drawing's
    let mono = display_list(&d, &sheet, true);
    assert!(mono.views.iter().flat_map(|v| v.strokes.iter()).all(|s| s.color == "#000000"));
    assert!(mono.views.iter().flat_map(|v| v.strokes.iter()).any(|s| s.lw < 0.0), "no pen width applied");
}

#[test]
fn a_named_table_prints_a_layer_or_an_object_by_its_style() {
    use cc_io_cad::plotstyle;
    let styles = json!({
        "tables": [{ "name": "Named", "named": true, "styles": [
            { "name": "Normal" },
            { "name": "Screened", "screen": 30 },
            { "name": "Heavy", "color": "#112233", "lw": 1.0 }
        ] }],
        "model": "Named"
    });
    let draw = |object_style: &str| {
        let mut d = styled_doc(object_style);
        d.meta.insert("plotStyles".into(), styles.clone());
        d
    };
    let named = |d: &Doc| {
        let ps = plotstyle::clean_plot_styles(d.meta.get("plotStyles"));
        let t = plotstyle::find_table(&ps, "Named").expect("the named table");
        assert!(t.named);
        let ext = extents_of(d).unwrap();
        let sheet = model_sheet(d, &ext, "iso-a3", false, None);
        display_list_with(d, &sheet, false, Some(&t))
    };
    // the layer DIMS names Heavy: its object prints #112233, 1 mm
    let layer = named(&draw(""));
    let strokes: Vec<_> = layer.views.iter().flat_map(|v| v.strokes.iter()).collect();
    assert!(
        strokes.iter().any(|s| s.color == "#112233" && s.lw == 1.0),
        "{:?}",
        strokes.iter().map(|s| (&s.color, s.lw)).collect::<Vec<_>>()
    );
    // the object's own style beats its layer's: Screened on the same layer prints 30% ink (on its own colour)
    let object = named(&draw("Screened"));
    let strokes: Vec<_> = object.views.iter().flat_map(|v| v.strokes.iter()).collect();
    assert!(strokes.iter().any(|s| s.color == "#b3b3b3"), "{:?}", strokes.iter().map(|s| (&s.color, s.lw)).collect::<Vec<_>>());
    assert!(!strokes.iter().any(|s| s.color == "#112233" && s.lw == 1.0), "the layer's Heavy did not print over the object's style");
    // an unknown style is Normal: the object then prints as its layer's style, as the reference's namedDoc + namedEntities do
    let unknown = named(&draw("Nope"));
    let strokes: Vec<_> = unknown.views.iter().flat_map(|v| v.strokes.iter()).collect();
    assert!(
        strokes.iter().any(|s| s.color == "#112233" && s.lw == 1.0),
        "{:?}",
        strokes.iter().map(|s| (&s.color, s.lw)).collect::<Vec<_>>()
    );
}

// ---- 0.12.1 S6a (ORS3.3): PDF layers, real text, page size and several pages

fn two_layer_doc() -> Doc {
    let mut d = Doc::new();
    d.load(&json!({
        "meta": { "name": "Layers", "units": "millimeters" },
        "layers": [{ "name": "0" }, { "name": "WALLS", "color": 1 }, { "name": "DIMS", "color": 3 }],
        "entities": [
            { "id": 1, "type": "line", "layer": "WALLS", "x1": 0, "y1": 0, "x2": 100, "y2": 0 },
            { "id": 2, "type": "line", "layer": "DIMS", "x1": 0, "y1": 20, "x2": 100, "y2": 20 },
            { "id": 3, "type": "text", "layer": "WALLS", "x": 10, "y": 40, "h": 5, "s": "Room 101" }
        ]
    }));
    d
}

fn stream_text(pdf: &[u8]) -> String {
    let i = find(pdf, b"stream\n").unwrap() + 7;
    let j = rfind(pdf, b"\nendstream").unwrap();
    String::from_utf8(miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[i..j]).unwrap()).unwrap()
}

fn count(hay: &str, needle: &str) -> usize {
    hay.match_indices(needle).count()
}

#[test]
fn two_layers_are_pdf_optional_content_groups() {
    let d = two_layer_doc();
    let ext = extents_of(&d).unwrap();
    let sheet = model_sheet(&d, &ext, "iso-a4", false, None);
    let r = plot_pdf(&d, &PlotOpts { date_ms: 1_792_000_000_000.0, ..PlotOpts::default() }).unwrap();
    {
        let list = display_list(&d, &sheet, true);
        let ls: std::collections::BTreeSet<_> = list.views.iter().flat_map(|v| v.strokes.iter().map(|s| s.layer.clone())).collect();
        assert!(!ls.is_empty(), "strokes layers {ls:?}");
    }
    assert!(r.pdf.bytes.starts_with(b"%PDF-1.5\n"), "layers make it PDF 1.5 (layers={} names={:?})", r.pdf.layers, r.pdf.layer_names);
    assert!(offsets_ok(&r.pdf.bytes), "every xref offset lands on its object");
    let text = String::from_utf8_lossy(&r.pdf.bytes).into_owned();
    assert!(text.contains("/OCProperties << /OCGs ["), "the catalog names the groups");
    assert!(text.contains("/Type /OCG /Name (WALLS)") && text.contains("/Type /OCG /Name (DIMS)"), "{text}");
    // the page's resources name the groups it draws into
    assert!(text.contains("/Properties << /OC0"), "the page has its groups: {text}");
    // and the content stream wraps each object in its layer
    let s = stream_text(&r.pdf.bytes);
    assert!(s.contains("/OC /OC0 BDC") && s.contains("/OC /OC1 BDC"), "{s}");
    assert_eq!(count(&s, "BDC"), count(&s, "EMC"), "every group is closed");
    assert_eq!(r.pdf.layers, 2);
    let mut names = r.pdf.layer_names.clone();
    names.sort();
    assert_eq!(names, vec!["DIMS".to_string(), "WALLS".to_string()]);

    // one layer alone: no optional content, and the file stays as it was
    let mut one = Doc::new();
    one.load(&json!({ "entities": [{ "type": "line", "x1": 0, "y1": 0, "x2": 10, "y2": 10 }] }));
    let r1 = plot_pdf(&one, &PlotOpts { date_ms: 0.0, ..PlotOpts::default() }).unwrap();
    assert!(r1.pdf.bytes.starts_with(b"%PDF-1.4\n"));
    assert_eq!(r1.pdf.layers, 0);
    assert!(!String::from_utf8_lossy(&r1.pdf.bytes).contains("/OCProperties"));
    let _ = sheet;
}

#[test]
fn a_pen_end_and_join_style_is_written() {
    use cc_io_cad::plotstyle;
    let mut d = two_layer_doc();
    d.meta.insert(
        "plotStyles".into(),
        json!({ "tables": [{ "name": "Site", "pens": { "1": { "cap": "butt", "join": "miter", "lw": 0.5 } } }], "model": "Site" }),
    );
    let ext = extents_of(&d).unwrap();
    let sheet = model_sheet(&d, &ext, "iso-a4", false, None);
    let table = plotstyle::find_table(&plotstyle::clean_plot_styles(d.meta.get("plotStyles")), "Site").unwrap();
    let list = display_list_with(&d, &sheet, false, Some(&table));
    let plain = to_pdf(&list, 0.25, "Layers", 0.0, false);
    let s = String::from_utf8_lossy(&plain.bytes).into_owned();
    assert!(s.contains("0 J 0 j"), "the pen's butt cap and miter join: {s}");
    assert!(s.contains("1 J 1 j"), "and the page's round/round is put back");
}

#[test]
fn text_is_real_text_and_the_page_is_its_paper() {
    let d = two_layer_doc();
    let ext = extents_of(&d).unwrap();
    let a4 = model_sheet(&d, &ext, "iso-a4", true, None);
    assert!((a4.w - 210.0).abs() < 1e-9 && (a4.h - 297.0).abs() < 1e-9, "A4 portrait");
    let list = display_list(&d, &a4, true);
    let plain = to_pdf(&list, 0.25, "Letters", 0.0, false);
    let s = String::from_utf8_lossy(&plain.bytes).into_owned();
    // real text: a Type 1 font and a text-showing operator, not outlines
    assert!(s.contains("/BaseFont /Helvetica"), "{s}");
    assert!(s.contains("BT /F1 1 Tf") && s.contains(") Tj ET"), "text is text: {s}");
    assert!(s.contains("(Room 101) Tj"), "{s}");
    // the page is A4 portrait in points (mm × 72/25.4)
    assert!(s.contains("/MediaBox [0 0 595.2756 841.8898]"), "{s}");
    // A3 landscape is the other way round
    let a3 = model_sheet(&d, &ext, "iso-a3", false, None);
    let s3 = String::from_utf8_lossy(&to_pdf(&display_list(&d, &a3, true), 0.25, "A3", 0.0, false).bytes).into_owned();
    assert!(s3.contains("/MediaBox [0 0 1190.5512 841.8898]"), "{s3}");
}

#[test]
fn several_sheets_make_several_pages_with_bookmarks() {
    let mut d = two_layer_doc();
    d.load(&json!({
        "meta": { "name": "Two", "units": "millimeters" },
        "layers": [{ "name": "0" }],
        "entities": [{ "type": "line", "x1": 0, "y1": 0, "x2": 100, "y2": 0 }],
        "layouts": [
            { "name": "Wide", "paper": { "unit": "mm", "w": 420, "h": 297 }, "entities": [] },
            { "name": "Tall", "paper": { "unit": "mm", "w": 210, "h": 297 }, "entities": [] }
        ]
    }));
    let sheets: Vec<cc_io_cad::plot::Sheet> = d.layouts.iter().map(|l| cc_io_cad::plot::layout_sheet(&d, l)).collect();
    let lists: Vec<_> = sheets.iter().map(|s| display_list(&d, s, true)).collect();
    let names = vec!["Wide".to_string(), "Tall".to_string()];
    let pdf = cc_io_cad::plot::to_pdf_pages(&lists, 0.25, "Two", &names, 0.0, true);
    assert!(offsets_ok(&pdf.bytes), "every xref offset lands on its object");
    let text = String::from_utf8_lossy(&pdf.bytes).into_owned();
    assert!(text.contains("/Count 2"), "{text}");
    assert!(text.contains("/MediaBox [0 0 1190.5512 841.8898]"), "the first page is A3 landscape");
    assert!(text.contains("/MediaBox [0 0 595.2756 841.8898]"), "the second is A4 portrait");
    assert!(text.contains("/Title (Wide)") && text.contains("/Title (Tall)"), "a bookmark per page: {text}");
    assert!(text.contains("/Outlines"));
}
