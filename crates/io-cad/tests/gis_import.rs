//! GIS import round 2 (0.12.1 S10): a GeoJSON of points, lines and polygons and a tiny shapefile import to the right
//! entities; malformed input is refused with the crate's error and no panic.

use cc_cad::Doc;
use cc_cad::entity::Geo;
use cc_io_cad::geojson::read_geojson;
use cc_io_cad::gis_import::{Source, apply_import, default_options, plan_import, read_gis_files, resolve_src, run_import};
use cc_io_cad::i18n::Catalog;
use cc_io_cad::shapefile::{ShpSet, read_shapefile};
use serde_json::{Value, json};

fn geojson() -> String {
    json!({
        "type": "FeatureCollection",
        "crs": { "type": "EPSG", "properties": { "code": 32633 } },
        "features": [
            { "type": "Feature", "properties": { "name": "A", "n": 3 }, "geometry": { "type": "Point", "coordinates": [500000, 4649776] } },
            { "type": "Feature", "properties": { "name": "B" }, "geometry": { "type": "LineString", "coordinates": [[0, 0], [10, 0], [10, 10]] } },
            { "type": "Feature", "properties": { "name": "C" }, "geometry": { "type": "Polygon", "coordinates": [
                [[0, 0], [20, 0], [20, 20], [0, 20], [0, 0]],
                [[5, 5], [5, 15], [15, 15], [15, 5], [5, 5]]
            ] } }
        ]
    })
    .to_string()
}

#[test]
fn a_geojson_of_points_lines_and_polygons_imports_to_the_right_entities() {
    let cat = Catalog::current();
    let r = read_geojson(&geojson(), "Site", 500_000).expect("read");
    assert_eq!(r.crs_code, Some(32633.0));
    assert_eq!(r.layers.len(), 3);
    assert_eq!(r.layers.iter().map(|l| l.geom.as_str()).collect::<Vec<_>>(), ["pt", "ln", "pg"]);
    // the reference's multi-kind layer names are its own catalog keys (the 0.12.1 catalog has no such strings)
    assert_eq!(r.layers[0].name, "geojson.layer.pt");
    assert_eq!(r.layers[0].fields.len(), 2);
    assert_eq!(r.layers[0].fields[1].ty, "number");
    assert_eq!(r.layers[1].fields[0].ty, "text");
    assert_eq!(r.layers[2].features[0].g.as_ref().map(|g| g.kind()), Some("pg"));

    let src = Source {
        file: "Site.geojson".into(),
        format: "GeoJSON".into(),
        layers: r.layers,
        src: resolve_src(None, Some(32633)),
        notes: r.notes,
    };
    let mut opts = default_options(std::slice::from_ref(&src), None);
    opts.scale = 1.0;
    let plan = plan_import(std::slice::from_ref(&src), &opts);
    assert!(!plan.need_target);
    assert_eq!(plan.counts.points, 1);
    assert_eq!(plan.counts.lines, 1);
    assert_eq!(plan.counts.areas, 1);
    assert_eq!(plan.counts.rings, 2);
    assert_eq!(plan.items.len(), 4, "a point, a line and two area rings");

    let mut doc = Doc::new();
    let (added, layers, blocks) = apply_import(&mut doc, &plan).expect("apply");
    assert_eq!(added, 4);
    assert_eq!(layers, 3);
    assert_eq!(blocks, 0);
    let mut points = 0;
    let mut polys = 0;
    for e in doc.model() {
        match &e.geo {
            Geo::Point(_) => points += 1,
            Geo::Poly(_) => polys += 1,
            _ => {}
        }
        assert!(e.extra.get("xd").is_some(), "{:?} has no CCGIS extended data", e.layer);
    }
    assert_eq!((points, polys), (1, 3));
    let _ = cat;
}

#[test]
fn a_geojson_that_is_not_geojson_is_refused_with_the_crates_error() {
    for bad in ["{", "[]", "{\"type\":\"FeatureCollection\"}", "{\"type\":\"Point\",\"coordinates\":[1]}}", "{\"type\":\"Nope\"}"] {
        let e = read_geojson(bad, "Bad", 10).expect_err(bad);
        assert!(!e.0.is_empty(), "{bad:?}");
    }
}

#[test]
fn a_shapefile_imports_the_same_and_malformed_bytes_are_refused() {
    let cat = Catalog::current();
    let (shp, dbf) = point_shapefile();
    let set = ShpSet { name: "Sites".into(), shp: Some(shp.clone()), dbf: Some(dbf), ..ShpSet::default() };
    let layer = read_shapefile(&set, 500_000, cat).expect("read shapefile");
    assert_eq!(layer.geom, "pt");
    assert_eq!(layer.features.len(), 2);
    assert_eq!(layer.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["NAME", "N"]);
    let src = Source {
        file: "Sites.shp".into(),
        format: "Shapefile".into(),
        layers: vec![layer],
        src: cc_io_cad::gis_import::Src::None,
        notes: Vec::new(),
    };
    let mut opts = default_options(std::slice::from_ref(&src), None);
    opts.scale = 1.0;
    let plan = plan_import(std::slice::from_ref(&src), &opts);
    assert_eq!(plan.counts.points, 2);
    assert!(plan.notes.iter().any(|n| n.contains("does not say which coordinate system")), "{:?}", plan.notes);
    let mut doc = Doc::new();
    let (added, _, _) = apply_import(&mut doc, &plan).expect("apply");
    assert_eq!(added, 2);
    assert_eq!(doc.model().filter(|e| matches!(&e.geo, Geo::Point(_))).count(), 2);

    // a short file, a wrong header and a cut record are errors, never a panic
    let short = ShpSet { name: "Short".into(), shp: Some(vec![0u8; 50]), ..ShpSet::default() };
    assert!(read_shapefile(&short, 10, cat).is_err());
    let mut bad_header = shp.clone();
    bad_header[3] = 0;
    let set2 = ShpSet { name: "Bad".into(), shp: Some(bad_header), ..ShpSet::default() };
    assert!(read_shapefile(&set2, 10, cat).is_err());
    let cut = ShpSet { name: "Cut".into(), shp: Some(shp.get(..120).unwrap_or(&[]).to_vec()), ..ShpSet::default() };
    let l = read_shapefile(&cut, 10, cat).expect("a cut file reads the shapes it holds");
    assert!(l.notes.iter().any(|n| n.contains("cut short")), "{:?}", l.notes);
    let mut bad_len = shp.clone();
    bad_len[104..108].copy_from_slice(&1i32.to_be_bytes());
    let set4 = ShpSet { name: "Len".into(), shp: Some(bad_len), ..ShpSet::default() };
    assert!(read_shapefile(&set4, 10, cat).is_err());
    // MultiPatch is refused by name
    let mut patch = shp.clone();
    patch[32..36].copy_from_slice(&31i32.to_le_bytes());
    let set3 = ShpSet { name: "Patch".into(), shp: Some(patch), ..ShpSet::default() };
    let e = read_shapefile(&set3, 10, cat).expect_err("multipatch");
    assert!(e.0.contains("multipatch"), "{}", e.0);
}

#[test]
fn read_gis_files_reads_a_geojson_and_reports_a_dropped_geometry() {
    let files = vec![("Site.geojson".to_string(), geojson().into_bytes())];
    let r = read_gis_files(&files, 500_000);
    assert_eq!(r.sources.len(), 1);
    assert_eq!(r.sources[0].format, "GeoJSON");
    assert!(matches!(r.sources[0].src, cc_io_cad::gis_import::Src::Crs(_)));

    let bad = json!({ "type": "FeatureCollection", "features": [
        { "type": "Feature", "geometry": { "type": "Point", "coordinates": ["x", 1] }, "properties": {} },
        { "type": "Feature", "geometry": null, "properties": {} }
    ] })
    .to_string();
    let r = read_geojson(&bad, "Bad", 10).expect("read with notes");
    assert!(r.layers.is_empty());
    assert!(r.notes.iter().any(|n| n.contains("could not be read")), "{:?}", r.notes);
    assert!(r.notes.iter().any(|n| n.contains("no geometry")), "{:?}", r.notes);
}

#[test]
fn a_geographic_file_without_a_target_is_not_imported_and_says_so() {
    let r = read_geojson(
        &json!({ "type": "FeatureCollection", "features": [
            { "type": "Feature", "properties": {}, "geometry": { "type": "Point", "coordinates": [29.0, 41.0] } }
        ] })
        .to_string(),
        "Geo",
        10,
    )
    .expect("read");
    // no crs member: WGS 84
    let src = Source {
        file: "Geo.geojson".into(),
        format: "GeoJSON".into(),
        layers: r.layers,
        src: cc_io_cad::gis_import::Src::Wgs84,
        notes: r.notes,
    };
    let opts = default_options(std::slice::from_ref(&src), None);
    let plan = plan_import(std::slice::from_ref(&src), &opts);
    assert!(plan.need_target);
    assert!(plan.notes.iter().any(|n| n.contains("longitude and latitude")), "{:?}", plan.notes);
    let mut doc = Doc::new();
    let (_, n) = run_import(&mut doc, std::slice::from_ref(&src), &opts).expect("run");
    assert_eq!(n, (0, 0, 0));
    assert_eq!(doc.model().count(), 0);
}

// ---------------------------------------------------------------------------- a tiny shapefile writer

fn point_shapefile() -> (Vec<u8>, Vec<u8>) {
    let points = [((100.0f64, 200.0f64), "A", 1.0f64), ((300.0, 400.0), "B", 2.0)];
    let mut body = Vec::new();
    for (i, ((x, y), _, _)) in points.iter().enumerate() {
        body.extend_from_slice(&(i as i32 + 1).to_be_bytes());
        body.extend_from_slice(&10i32.to_be_bytes()); // 20 bytes = 10 words
        body.extend_from_slice(&1i32.to_le_bytes());
        body.extend_from_slice(&x.to_le_bytes());
        body.extend_from_slice(&y.to_le_bytes());
    }
    let len = 100 + body.len();
    let mut shp = vec![0u8; 100];
    shp[0..4].copy_from_slice(&9994i32.to_be_bytes());
    shp[24..28].copy_from_slice(&((len / 2) as i32).to_be_bytes());
    shp[28..32].copy_from_slice(&1000i32.to_le_bytes());
    shp[32..36].copy_from_slice(&1i32.to_le_bytes());
    for (at, v) in [(36usize, 100.0f64), (44, 200.0), (52, 300.0), (60, 400.0)] {
        shp[at..at + 8].copy_from_slice(&v.to_le_bytes());
    }
    shp.extend_from_slice(&body);

    let mut dbf = vec![0u8; 32];
    dbf[0] = 3;
    dbf[1] = 126;
    dbf[2] = 12;
    dbf[3] = 5;
    dbf[4..8].copy_from_slice(&2u32.to_le_bytes());
    dbf[8..10].copy_from_slice(&97u16.to_le_bytes()); // 32 + 2*32 + 1
    dbf[10..12].copy_from_slice(&21u16.to_le_bytes()); // 1 + 10 + 10
    let mut field = |name: &str, ty: u8, len: u8| {
        let mut f = [0u8; 32];
        for (i, b) in name.bytes().enumerate().take(11) {
            f[i] = b;
        }
        f[11] = ty;
        f[16] = len;
        dbf.extend_from_slice(&f);
    };
    field("NAME", b'C', 10);
    field("N", b'N', 10);
    dbf.push(0x0d);
    for (_, name, n) in &points {
        dbf.push(b' ');
        let mut nv = name.as_bytes().to_vec();
        nv.resize(10, b' ');
        dbf.extend_from_slice(&nv);
        let mut num = format!("{n}").into_bytes();
        num.resize(10, b' ');
        dbf.extend_from_slice(&num);
    }
    dbf.push(0x1a);
    (shp, dbf)
}

#[test]
fn the_plan_counts_an_areas_rings_and_attributes_go_to_extended_data() {
    let cat = Catalog::current();
    let (shp, dbf) = point_shapefile();
    let layer = read_shapefile(&ShpSet { name: "S".into(), shp: Some(shp), dbf: Some(dbf), ..ShpSet::default() }, 10, cat).expect("read");
    let src = Source {
        file: "S.shp".into(),
        format: "Shapefile".into(),
        layers: vec![layer],
        src: cc_io_cad::gis_import::Src::None,
        notes: Vec::new(),
    };
    let mut opts = default_options(std::slice::from_ref(&src), None);
    opts.scale = 1.0;
    let plan = plan_import(std::slice::from_ref(&src), &opts);
    let first = plan.items.first().expect("an item");
    let xd = first.get("xd").and_then(Value::as_object).expect("xd");
    let rows = xd.get("CCGIS").and_then(Value::as_array).expect("CCGIS rows");
    assert!(rows.iter().any(|r| r[1] == "NAME=A"), "{rows:?}");
    assert!(rows.iter().any(|r| r[1] == "N=1"), "{rows:?}");
    assert_eq!(doc_layer_names(&plan), ["S"]);
}

fn doc_layer_names(plan: &cc_io_cad::gis_import::Plan) -> Vec<String> {
    plan.layers.iter().map(|(n, _)| n.clone()).collect()
}
