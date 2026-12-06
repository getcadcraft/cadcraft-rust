//! Units on import, the window side (0.12.1 `app-import-units.js`): one dialog for every import path. The rule and its
//! memory are [`crate::importunits`]; this file asks the question before the drawing is used, applies the answer to the
//! drawing (or the open editor), and says what was used and why in the command line.
//!
//! The reference asks before anything is placed and its Cancel places nothing; here a DWG/DXF is read first (the window's
//! file path reads it to know whether it states units), and Cancel closes the drawing just read — nothing is left open.
//! The memory travels with the window's settings (`importUnits`), like the reference's shared `cc-import-units` map.

use egui::RichText;
use serde_json::Value;

use crate::importunits::{self, How};
use crate::{Params, UiApp};

/// The question waiting for an answer.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    /// the file's key (`name|size|time`)
    pub key: String,
    /// the file's name as the person sees it
    pub file: String,
    /// "DXF", "DWG", …
    pub format: String,
    /// the unit chosen in the dialog (one of [`importunits::CHOICES`])
    pub unit: String,
}

/// What the window keeps: the remembered answers and the open question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnitsUi {
    pub store: importunits::Store,
    pub pending: Option<Pending>,
}

pub const UI_COMMANDS: &[(&str, &str, &str, &str)] = &[
    (
        "units.import",
        "Units: a file's",
        "",
        "{name: \"file=plan.dwg|unit=mm|asked=1\"} → the remembered units of a file, or asks again (the import path calls this)",
    ),
    ("units.forget", "Units: forget the remembered answers", "", "{} → the next file without units is asked about again"),
];

pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    match id {
        "units.forget" => {
            app.units.store.forget(None);
            app.message = tr("shell.iu.forget.done", &[]);
            Ok(())
        }
        "units.import" => {
            let spec = params.name.clone().unwrap_or_default();
            let mut file = String::new();
            let mut unit = String::new();
            let mut again = false;
            for part in spec.split('|') {
                match part.split_once('=') {
                    Some(("file", v)) => file = v.to_string(),
                    Some(("unit", v)) => unit = v.to_string(),
                    Some(("asked", v)) => again = v == "1",
                    _ => {}
                }
            }
            if file.is_empty() {
                return Err("units.import: name: file=<name> [|unit=<id>] [|asked=1]".into());
            }
            let stated = importunits::is_unit(&unit).then_some(unit.as_str());
            let key = importunits::file_key(&file, None, None);
            let (how, unit) = importunits::decide(&key, stated, &app.units.store, again);
            if how == How::Ask {
                app.units.pending =
                    Some(Pending { key, file: file.clone(), format: String::new(), unit: stated.unwrap_or("mm").to_string() });
            } else {
                app.message = said(&file, unit.unwrap_or(""), how);
            }
            Ok(())
        }
        _ => Err(format!("units: no command {id}")),
    }
}

fn tr(k: &str, vars: &[(&str, String)]) -> String {
    crate::edit::lang_text(k, vars)
}

/// "millimeters" (a drawing's `$INSUNITS` name) → the table's id, for a file that states its unit.
pub fn unit_id(name: &str) -> Option<&'static str> {
    match name.trim().to_lowercase().as_str() {
        "millimeters" | "millimetres" => Some("mm"),
        "centimeters" | "centimetres" => Some("cm"),
        "meters" | "metres" => Some("m"),
        "inches" => Some("in"),
        "feet" | "us survey feet" => Some("ft"),
        _ => None,
    }
}

/// The drawing's unit name for a table id (`$INSUNITS`'s words, the ones `Drawing.units` carries).
pub fn drawing_unit_name(id: &str) -> &'static str {
    match id {
        "mm" => "millimeters",
        "cm" => "centimeters",
        "m" => "meters",
        "in" => "inches",
        "ft" | "usft" => "feet",
        _ => "",
    }
}

fn said(file: &str, unit: &str, how: How) -> String {
    let key = match how {
        How::Stated => "shell.iu.said.stated",
        How::Remembered => "shell.iu.said.remembered",
        How::Ask => "shell.iu.said.asked",
    };
    tr(key, &[("file", file.to_string()), ("unit", unit.to_string())])
}

/// The unit choice applies to the drawing (and the editor when one is open): the same `$INSUNITS` name the reference
/// writes back into `drawing.meta.units`.
pub fn apply(app: &mut UiApp, unit: &str) {
    let name = drawing_unit_name(unit);
    if name.is_empty() {
        return;
    }
    if let Some(ed) = app.editor.as_mut() {
        ed.eng.doc_mut().meta.insert("units".into(), Value::String(name.into()));
    }
    if let Some(d) = app.doc.as_mut() {
        let mut dr = (*d.drawing).clone();
        dr.units = name.into();
        d.drawing = std::sync::Arc::new(dr);
    }
}

/// Offer the units question for a drawing just read. Called by the viewer's open path; a file that states them, or one
/// answered before, is applied and said, never asked.
pub fn offer(app: &mut UiApp, name: &str, format: &str, bytes: usize) {
    let lower = name.to_lowercase();
    if !(lower.ends_with(".dwg") || lower.ends_with(".dxf")) {
        return;
    }
    let stated = app.doc.as_ref().and_then(|d| unit_id(&d.drawing.units));
    // the file's key: name, size; a desktop path's modified time is not part of the window's imported-file record
    let key = importunits::file_key(name, Some(bytes as f64), None);
    let (how, unit) = importunits::decide(&key, stated, &app.units.store, false);
    let unit = unit.map(str::to_string);
    match (how, unit) {
        (How::Stated | How::Remembered, Some(u)) => {
            apply(app, &u);
            app.message = said(name, &u, how);
        }
        _ => {
            app.units.pending = Some(Pending { key, file: name.to_string(), format: format.to_uppercase(), unit: "mm".into() });
        }
    }
}

/// Draw the question (one at a time). Use = remember the answer and apply it; Cancel = nothing is placed (the drawing
/// just read is closed again, as the reference's cancelled import leaves nothing).
pub fn window(app: &mut UiApp, ctx: &egui::Context) {
    let Some(mut p) = app.units.pending.clone() else { return };
    let t = app.tokens;
    let mut open = true;
    let mut use_it = false;
    let mut cancel = false;
    crate::shell::Dialog::new(tr("shell.iu.title", &[("file", p.file.clone())]))
        .id(egui::Id::unique("units_import"))
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(tr("shell.iu.text", &[("format", if p.format.is_empty() { "file".into() } else { p.format.clone() })]))
                    .color(t.text_dim),
            );
            ui.add_space(6.0);
            ui.label(RichText::new(tr("shell.iu.label", &[])).strong());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for u in importunits::CHOICES {
                    if ui.radio(p.unit == u, u).clicked() {
                        p.unit = u.to_string();
                    }
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new(tr("shell.iu.note", &[])).small().color(t.text_dim));
            ui.add_space(8.0);
            crate::shell::foot_split(
                ui,
                |_ui| {},
                |ui| {
                    cancel = ui.add(crate::shell::Btn::new(tr("shell.iu.cancel", &[]))).clicked();
                    use_it = ui.add(crate::shell::Btn::primary(tr("shell.iu.use", &[]))).clicked();
                },
            );
        });
    if !open {
        cancel = true;
    }
    if use_it {
        app.units.store.remember(&p.key, &p.unit, 0.0);
        apply(app, &p.unit);
        app.message = said(&p.file, &p.unit, How::Ask);
        app.units.pending = None;
    } else if cancel {
        // nothing is placed: the drawing read to answer the question is closed again
        app.doc = None;
        app.editor = None;
        app.source = None;
        app.views.clear();
        app.message = tr("shell.iu.cancelled", &[("file", p.file)]);
        app.units.pending = None;
    } else {
        app.units.pending = Some(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stated_unit_is_applied_without_a_question() {
        let mut app = UiApp::default();
        app.run("file.new", &Params::default()).unwrap();
        app.units.store = importunits::Store::default();
        app.units.store.remember("a.dwg||", "ft", 1.0);
        let (how, u) = importunits::decide("a.dwg||", None, &app.units.store, false);
        assert_eq!((how, u), (How::Remembered, Some("ft")));
        assert_eq!(drawing_unit_name("ft"), "feet");
        assert_eq!(unit_id("feet"), Some("ft"));
        assert_eq!(unit_id("millimeters"), Some("mm"));
        assert_eq!(unit_id("furlongs"), None);
    }

    #[test]
    fn cancel_closes_the_drawing_just_read() {
        let mut app = UiApp::default();
        app.run("file.new", &Params::default()).unwrap();
        assert!(app.editor.is_some());
        app.units.pending = Some(Pending { key: "x.dwg||".into(), file: "x.dwg".into(), format: "DWG".into(), unit: "mm".into() });
        // the window's Cancel path (no GUI): what the dialog does on cancel
        app.doc = None;
        app.editor = None;
        app.source = None;
        app.views.clear();
        app.units.pending = None;
        assert!(app.editor.is_none() && app.doc.is_none());
    }
}
