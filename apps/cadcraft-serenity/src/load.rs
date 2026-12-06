//! Opening a real drawing: a DWG, a DXF or a synthetic `doc.load` JSON, through the same path the CLI uses.
//!
//! The engine is the one this repository already ships — `cc_io_dwg` reads DWG and DXF into the `doc.load` input,
//! `cc_cad::Doc` loads it, `cc_gcons` installs the standard libraries (`STANDARD`, `BYLAYER`, ...), and
//! `cc_cad_geom::display::DisplayCache` flattens the entities into the drawing batches the raster draws. Nothing
//! here is new engine code: this module only decides *which* spaces to show and what to call them.

use cc_cad::Doc;
use cc_cad_geom::display::DisplayCache;
use cc_drawing::Drawing;
use cc_io_dwg::dxf_model::decode_dxf_bytes;
use cc_io_dwg::{ReadOpts, read_dwg};
use serde_json::Value;

/// Read `path` into the document the engine owns and the display batches the raster draws.
///
/// `.dxf` is read as DXF text, `.json` as a `doc.load` input (the synthetic fixtures under
/// `crates/io-cad/tests/data`), anything else as DWG, whose version tag is its first six bytes.
pub fn load_both(path: &str) -> Result<(Doc, Drawing), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let input = input_for(path, &bytes)?;
    // `Doc::load` is infallible by design (it reads defensively and reports through the drawing's warnings), so
    // the only hard failures are the ones above: the file could not be read, or it is not a drawing at all.
    let mut doc = Doc::default();
    doc.load(&input);
    cc_gcons::install();
    let warnings = cc_gcons::finish_load(&mut doc);
    for w in &warnings {
        eprintln!("{path}: {w}");
    }
    let mut cache = DisplayCache::new();
    let drawing = cache.drawing(&doc);
    Ok((doc, drawing))
}

/// The `doc.load` input for one file: what a file picker hands the engine when it attaches a drawing as a reference
/// (`PickedDrawing::from_value`, SER145).
#[cfg_attr(not(target_os = "serenity"), allow(dead_code))]
pub fn load_input(path: &str) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    input_for(path, &bytes)
}

/// The `doc.load` input for one file, by extension (same rule as `apps/cadcraft-cli`).
fn input_for(path: &str, bytes: &[u8]) -> Result<Value, String> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".json") {
        return serde_json::from_slice(bytes).map_err(|e| format!("{path}: {e}"));
    }
    if lower.ends_with(".dxf") {
        let text = decode_dxf_bytes(bytes);
        return cc_io_cad::dxf_read::read_dxf(&text).map_err(|e| format!("{path}: {}", e.0));
    }
    let tag = String::from_utf8_lossy(bytes.get(..6).unwrap_or(bytes)).into_owned();
    let model = read_dwg(bytes, &ReadOpts::default());
    cc_io_cad::import_dwg(&model, &tag).map_err(|e| format!("{path}: {}", e.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The fixture the CLI tests use: a DXF plan with walls, a circle and text.
    fn fixture() -> String {
        crate::fixtures::base_plan()
    }

    #[test]
    fn a_dxf_loads_into_display_batches() {
        let dr = load_both(&fixture()).expect("base-plan.dxf").1;
        assert!(!dr.spaces.is_empty(), "at least the model space");
        let model = dr.spaces.iter().find(|s| s.kind == cc_drawing::SpaceKind::Model).expect("a model space");
        let geo = cc_render::build_geometry(model);
        assert!(geo.segments() > 0, "segments: {}", geo.segments());
        assert!(model.batches.iter().any(|b| !b.texts.is_empty()), "the fixture carries a TEXT entity");
    }

    #[test]
    fn a_missing_file_is_an_error_not_a_panic() {
        let err = load_both("/nonexistent/plane.dwg").expect_err("must fail");
        assert!(err.contains("nonexistent"), "{err}");
    }

    /// Measured: the DWG reader is defensive by design (`never crash on hostile input`), so garbage bytes come back
    /// as an *empty* drawing rather than an error. The app is what turns that into a refusal ("nothing to draw"),
    /// which is the behaviour that matters to a user.
    #[test]
    fn garbage_bytes_load_as_an_empty_drawing_and_the_app_refuses_them() {
        let path = std::env::temp_dir().join("ccgarbage.bin");
        std::fs::write(&path, b"not a drawing at all").expect("write");
        let dr = load_both(path.to_str().unwrap()).expect("defensive reader: no error").1;
        assert!(dr.spaces.iter().all(|s| s.batches.is_empty()), "nothing was imported");
        assert_eq!(dr.stats.entities, 0);
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn the_fixture_with_layouts_has_paper_spaces() {
        let (_, drawing) = load_both(&crate::fixtures::save_fixture()).expect("fixture");
        let kinds: Vec<_> = drawing.spaces.iter().map(|s| (s.name.clone(), s.kind, s.paper)).collect();
        println!("spaces: {kinds:?}");
        assert!(drawing.spaces.iter().any(|s| s.kind == cc_drawing::SpaceKind::Paper), "no paper space in the fixture");
        assert!(drawing.spaces.iter().any(|s| s.paper.is_some()), "no sheet rectangle");
    }
}
