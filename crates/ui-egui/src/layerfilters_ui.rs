//! Layer filters in the window (0.12.1 `layerfilters-ui.js`): the Layers panel's filter bar - one drop-down (All layers,
//! then the saved filters), a button that opens the rule form (name, layer names, colour, linetype, on, frozen, locked,
//! plot; Save, Delete, Close) and a count of what matches. The model is [`cc_cad::layerfilters`]; saving a rule goes
//! through the engine's `LAYERFILTER` prompts, so it is one undo step like every other edit.

use cc_cad::layerfilters as model;
use egui::Context;

use crate::Params;
use crate::UiApp;
use crate::lang;

/// The bar's state: the filter in use (0.12.1 keeps it in memory, not in the drawing), the form's fields, and whether
/// the form is open.
#[derive(Clone, Debug, Default)]
pub struct LayerFiltersUi {
    /// the name of the filter in use, or None for "All layers"
    pub active: Option<String>,
    pub open: bool,
    pub name: String,
    pub pattern: String,
    pub color: String,
    pub linetype: String,
    pub on: Option<bool>,
    pub frozen: Option<bool>,
    pub locked: Option<bool>,
    pub plot: Option<bool>,
}

/// "Any / Yes / No" as a rule switch: 0 = any, 1 = yes, 2 = no.
fn tri_value(v: Option<bool>) -> usize {
    match v {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    }
}

fn from_tri(i: usize) -> Option<bool> {
    match i {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// The lines that save the form's rule (`-LAYERFILTER`, Save, name, names, colour, linetype, on, frozen, locked, plot).
pub fn lines_save(f: &LayerFiltersUi) -> Vec<String> {
    let tri = |v: Option<bool>| match v {
        None => String::new(),
        Some(true) => "Y".to_string(),
        Some(false) => "N".to_string(),
    };
    vec![
        "-LAYERFILTER".to_string(),
        "S".to_string(),
        f.name.trim().to_string(),
        f.pattern.trim().to_string(),
        f.color.trim().to_string(),
        f.linetype.trim().to_string(),
        tri(f.on),
        tri(f.frozen),
        tri(f.locked),
        tri(f.plot),
    ]
}

pub fn lines_delete(name: &str) -> Vec<String> {
    vec!["-LAYERFILTER".to_string(), "D".to_string(), name.to_string()]
}

/// Fill the form's fields from a saved filter (so "change" starts from the rule it has).
pub fn fill_from(f: &mut LayerFiltersUi, filter: &model::Filter) {
    f.name = filter.name.clone();
    f.pattern = filter.rule.pattern.clone();
    f.color = match &filter.rule.color {
        Some(model::ColorKey::Num(n)) => n.to_string(),
        Some(model::ColorKey::Hex(h)) => h.clone(),
        None => String::new(),
    };
    f.linetype = filter.rule.linetype.clone().unwrap_or_default();
    f.on = filter.rule.on;
    f.frozen = filter.rule.frozen;
    f.locked = filter.rule.locked;
    f.plot = filter.rule.plot;
}

/// The names the filter in use lets through (all of them when none is in use) - the layer list is narrowed with this.
pub fn visible(app: &UiApp, names: &[String]) -> Vec<String> {
    let Some(ed) = app.editor.as_ref() else { return names.to_vec() };
    let d = ed.eng.doc();
    model::visible_by_filter(&d, app.layer_filters.active.as_deref(), names)
}

/// How many of the drawing's layers the filter in use lets through (0.12.1's match count).
fn match_count(app: &UiApp) -> (usize, usize) {
    let Some(ed) = app.editor.as_ref() else { return (0, 0) };
    let d = ed.eng.doc();
    let names: Vec<String> = d.layers.keys().cloned().collect();
    let shown = visible(app, &names);
    (shown.len(), names.len())
}

fn tri_box(ui: &mut egui::Ui, label: &str, v: &mut Option<bool>) {
    let mut sel = tri_value(*v);
    egui::ComboBox::from_id_salt(format!("lf.{label}"))
        .selected_text(match sel {
            1 => lang::t0(&lang::CADCRAFT, "layerfilter.yes"),
            2 => lang::t0(&lang::CADCRAFT, "layerfilter.no"),
            _ => lang::t0(&lang::CADCRAFT, "layerfilter.any"),
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut sel, 0, lang::t0(&lang::CADCRAFT, "layerfilter.any"));
            ui.selectable_value(&mut sel, 1, lang::t0(&lang::CADCRAFT, "layerfilter.yes"));
            ui.selectable_value(&mut sel, 2, lang::t0(&lang::CADCRAFT, "layerfilter.no"));
        });
    *v = from_tri(sel);
}

/// The bar: the drop-down, the funnel button and the count of what matches.
pub fn bar(app: &mut UiApp, ui: &mut egui::Ui) {
    let filters = {
        let Some(ed) = app.editor.as_ref() else { return };
        let d = ed.eng.doc();
        model::filters(&d)
    };
    let mut chosen: Option<Option<String>> = None;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("layerfilter.pick")
            .selected_text(app.layer_filters.active.clone().unwrap_or_else(|| lang::t0(&lang::CADCRAFT, "layerfilter.all")))
            .show_ui(ui, |ui| {
                if ui.selectable_label(app.layer_filters.active.is_none(), lang::t0(&lang::CADCRAFT, "layerfilter.all")).clicked() {
                    chosen = Some(None);
                }
                for f in &filters {
                    if ui.selectable_label(app.layer_filters.active.as_deref() == Some(f.name.as_str()), &f.name).clicked() {
                        chosen = Some(Some(f.name.clone()));
                    }
                }
            });
        if ui.button("🔍").on_hover_text(lang::t0(&lang::CADCRAFT, "layerfilter.edit")).clicked() {
            app.layer_filters.open = !app.layer_filters.open;
            if app.layer_filters.open
                && let Some(f) = app.layer_filters.active.clone()
                && let Some(saved) = model::get(&filters, &f)
            {
                fill_from(&mut app.layer_filters, saved);
            }
        }
        let (n, total) = match_count(app);
        let vars = [("n", n.to_string()), ("total", total.to_string())];
        ui.weak(lang::t(&lang::CADCRAFT, "layerfilter.count", &vars));
    });
    if let Some(a) = chosen {
        app.layer_filters.active = a;
    }
}

/// The rule form: the fields, Save, Delete and Close. Save and Delete type the `LAYERFILTER` prompts (one change each).
pub fn form(app: &mut UiApp, ui: &mut egui::Ui) {
    if !app.layer_filters.open {
        return;
    }
    let mut act: Option<Vec<String>> = None;
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(lang::t0(&lang::CADCRAFT, "layerfilter.name"));
            ui.add(egui::TextEdit::singleline(&mut app.layer_filters.name).desired_width(120.0));
        });
        ui.horizontal(|ui| {
            ui.label(lang::t0(&lang::CADCRAFT, "layerfilter.pattern"));
            ui.add(egui::TextEdit::singleline(&mut app.layer_filters.pattern).hint_text("WALL*, *-DIM").desired_width(160.0));
        });
        ui.horizontal(|ui| {
            ui.label(lang::t0(&lang::CADCRAFT, "layerfilter.color"));
            ui.add(egui::TextEdit::singleline(&mut app.layer_filters.color).hint_text("7 / #rrggbb").desired_width(80.0));
            ui.label(lang::t0(&lang::CADCRAFT, "layerfilter.linetype"));
            ui.add(egui::TextEdit::singleline(&mut app.layer_filters.linetype).desired_width(100.0));
        });
        ui.horizontal(|ui| {
            tri_box(ui, "on", &mut app.layer_filters.on);
            tri_box(ui, "frozen", &mut app.layer_filters.frozen);
            tri_box(ui, "locked", &mut app.layer_filters.locked);
            tri_box(ui, "plot", &mut app.layer_filters.plot);
        });
        ui.horizontal(|ui| {
            if ui.button(lang::t0(&lang::CADCRAFT, "layerfilter.save")).clicked() && !app.layer_filters.name.trim().is_empty() {
                act = Some(lines_save(&app.layer_filters));
            }
            let name = app.layer_filters.name.trim().to_string();
            if ui.button(lang::t0(&lang::CADCRAFT, "layerfilter.delete")).clicked() && !name.is_empty() {
                act = Some(lines_delete(&name));
            }
            if ui.button(lang::t0(&lang::CADCRAFT, "layerfilter.close")).clicked() {
                app.layer_filters.open = false;
            }
        });
    });
    if let Some(lines) = act {
        for l in lines {
            app.run_ui_pub("cmd.line", &Params { name: Some(l), ..Params::default() });
        }
    }
}

/// The form as a window (the panel's bar opens it); the dialog keeps the panel from growing.
pub fn window(app: &mut UiApp, ctx: &Context) {
    if !app.layer_filters.open {
        return;
    }
    let mut open = app.layer_filters.open;
    egui::Window::new(lang::t0(&lang::CADCRAFT, "layerfilter.edit"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(360.0)
        .show(ctx, |ui| form(app, ui));
    app.layer_filters.open = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_form_types_the_prompts_the_command_asks() {
        let f = LayerFiltersUi {
            name: " Walls ".to_string(),
            pattern: "WALL*".to_string(),
            color: "#AABBCC".to_string(),
            linetype: "DASHED".to_string(),
            on: Some(true),
            ..LayerFiltersUi::default()
        };
        assert_eq!(lines_save(&f), vec!["-LAYERFILTER", "S", "Walls", "WALL*", "#AABBCC", "DASHED", "Y", "", "", ""]);
        assert_eq!(lines_delete("Walls"), vec!["-LAYERFILTER", "D", "Walls"]);
    }

    #[test]
    fn a_saved_filter_fills_the_form_field_for_field() {
        let filter = model::Filter {
            name: "Walls".to_string(),
            rule: model::clean_rule(
                &serde_json::json!({"pattern": "W*", "color": "#aabbcc", "linetype": "DASHED", "on": true, "frozen": false}),
            ),
        };
        let mut f = LayerFiltersUi::default();
        fill_from(&mut f, &filter);
        assert_eq!(f.name, "Walls");
        assert_eq!(f.pattern, "W*");
        assert_eq!(f.color, "#aabbcc");
        assert_eq!(f.linetype, "DASHED");
        assert_eq!(f.on, Some(true));
        assert_eq!(f.frozen, Some(false));
        assert_eq!(f.locked, None, "a switch the rule leaves open stays Any");
        // and the lines it types put the same rule back
        let lines = lines_save(&f);
        assert_eq!(lines[6], "Y", "on");
        assert_eq!(lines[7], "N", "frozen");
        assert_eq!(lines[8], "", "locked stays Any");
    }
}
