//! Layer states in the window (0.12.1 `layerstates-ui.js`): the drop-down in the Layers panel and the Layer states
//! dialog. The model and its rules are [`cc_cad::layerstates`]; the command line is `LAYERSTATE` / `-LAYERSTATE`.
//!
//! Every action goes through the engine's own prompts (as the Serenity dock does), so each one is a single change and
//! therefore a single undo step, and the messages the person sees are the engine's. The dialog only builds the answers.

use cc_cad::layerstates as model;
use egui::Context;

use crate::Params;
use crate::UiApp;
use crate::lang;

/// What the dialog has open: the save form, a rename/describe target, and the properties a restore takes now (0.12.1's
/// `restoreChoice`, shared by the drop-down and the dialog).
#[derive(Clone, Debug)]
pub struct LayerStatesDlg {
    pub open: bool,
    pub save_name: String,
    pub save_note: String,
    pub rename_from: Option<String>,
    pub rename_to: String,
    pub describe_for: Option<String>,
    pub describe_text: String,
    pub props: Vec<String>,
    pub off_others: bool,
}

impl Default for LayerStatesDlg {
    fn default() -> LayerStatesDlg {
        LayerStatesDlg {
            open: false,
            save_name: String::new(),
            save_note: String::new(),
            rename_from: None,
            rename_to: String::new(),
            describe_for: None,
            describe_text: String::new(),
            props: model::DEFAULT_KEYS.iter().map(|k| (*k).to_string()).collect(),
            off_others: false,
        }
    }
}

/// The property list as the prompt takes it (`layerstate.line.props`).
pub fn props_text(props: &[String]) -> String {
    model::keys(props).join(", ")
}

/// The lines that save the layers as they are now (`-LAYERSTATE`, Save, name, [Replace], note).
pub fn lines_save(name: &str, note: &str, replace: bool) -> Vec<String> {
    let mut v = vec!["-LAYERSTATE".to_string(), "S".to_string(), name.to_string()];
    if replace {
        v.push("Y".to_string());
    }
    v.push(note.to_string());
    v
}

/// The lines that restore a state (`-LAYERSTATE`, Restore, name, All|Choose, [properties], off others?).
pub fn lines_restore(name: &str, props: &[String], off_others: bool) -> Vec<String> {
    let mut v = vec!["-LAYERSTATE".to_string(), "R".to_string(), name.to_string()];
    let keys = model::keys(props);
    if keys.is_empty() || keys == model::keys(&[]) {
        // the default set (or nothing a key matches, which the command then takes as the default): All
        v.push("A".to_string());
    } else {
        v.push("C".to_string());
        v.push(props_text(props));
    }
    v.push(if off_others { "Y" } else { "N" }.to_string());
    v
}

pub fn lines_delete(name: &str) -> Vec<String> {
    vec!["-LAYERSTATE".to_string(), "D".to_string(), name.to_string()]
}

pub fn lines_rename(from: &str, to: &str) -> Vec<String> {
    vec!["-LAYERSTATE".to_string(), "RE".to_string(), from.to_string(), to.to_string()]
}

pub fn lines_describe(name: &str, note: &str) -> Vec<String> {
    vec!["-LAYERSTATE".to_string(), "DE".to_string(), name.to_string(), note.to_string()]
}

/// Type the lines into the command line, one after another (the engine answers each prompt in turn).
fn feed(app: &mut UiApp, lines: &[String]) {
    for l in lines {
        app.run_ui_pub("cmd.line", &Params { name: Some(l.clone()), ..Params::default() });
    }
}

/// The states the drawing holds: the name, 0.12.1's summary line (`stateSummary`) and the note.
pub fn listed(app: &UiApp) -> Vec<(String, String, String)> {
    let Some(ed) = app.editor.as_ref() else { return Vec::new() };
    let d = ed.eng.doc();
    model::states(&d)
        .into_iter()
        .map(|s| {
            let (n, _on, frozen, locked) = model::summary(&s);
            let vars = [("n", n.to_string()), ("frozen", frozen.to_string()), ("locked", locked.to_string())];
            (s.name.clone(), lang::t(&lang::CADCRAFT, "layerstate.item", &vars), s.description.clone())
        })
        .collect()
}

/// The command-line lines a restore of `name` needs, with the properties and the off-others choice in force now.
pub fn restore_lines(app: &UiApp, name: &str) -> Vec<String> {
    lines_restore(name, &app.layer_states.props, app.layer_states.off_others)
}

/// The list of states with their buttons; returns the lines an action needs.
fn list_section(app: &mut UiApp, ui: &mut egui::Ui, states: &[(String, String, String)]) -> Option<Vec<String>> {
    let mut act = None;
    let props = app.layer_states.props.clone();
    let off_others = app.layer_states.off_others;
    if states.is_empty() {
        ui.label(lang::t0(&lang::CADCRAFT, "layerstate.none"));
    }
    egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
        for (name, summary, note) in states {
            ui.horizontal(|ui| {
                if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.act.restore")).clicked() {
                    act = Some(lines_restore(name, &props, off_others));
                }
                if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.act.rename")).clicked() {
                    app.layer_states.rename_from = Some(name.clone());
                    app.layer_states.rename_to = name.clone();
                }
                if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.act.delete")).clicked() {
                    act = Some(lines_delete(name));
                }
                ui.strong(name.clone());
                ui.weak(summary.clone());
                if !note.is_empty() {
                    ui.label(format!("— {note}"));
                }
            });
        }
    });
    act
}

/// Which properties a restore takes (0.12.1's restore-choice checkboxes) and the off-others switch.
fn props_section(app: &mut UiApp, ui: &mut egui::Ui) {
    ui.label(lang::t0(&lang::CADCRAFT, "layerstate.restore.legend"));
    ui.horizontal_wrapped(|ui| {
        for key in model::RESTORE_KEYS {
            if key == "current" {
                continue;
            }
            let mut on = app.layer_states.props.iter().any(|k| k == key);
            let label = lang::t0(&lang::CADCRAFT, &format!("layerstate.prop.{key}"));
            if ui.checkbox(&mut on, label).changed() {
                if on {
                    app.layer_states.props.push(key.to_string());
                } else {
                    app.layer_states.props.retain(|k| k != key);
                }
            }
        }
    });
    ui.checkbox(&mut app.layer_states.off_others, lang::t0(&lang::CADCRAFT, "layerstate.offothers"));
}

/// Save the layers as they are now: a name, a note, and the Replace? answer when the name is taken.
fn save_section(app: &mut UiApp, ui: &mut egui::Ui) -> Option<Vec<String>> {
    ui.label(lang::t0(&lang::CADCRAFT, "layerstate.act.save"));
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut app.layer_states.save_name)
                .hint_text(lang::t0(&lang::CADCRAFT, "layerstate.name.ph"))
                .desired_width(140.0),
        );
        ui.add(
            egui::TextEdit::singleline(&mut app.layer_states.save_note)
                .hint_text(lang::t0(&lang::CADCRAFT, "layerstate.desc.ph"))
                .desired_width(200.0),
        );
    });
    let name = app.layer_states.save_name.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let taken = app.editor.as_ref().is_some_and(|ed| {
        let d = ed.eng.doc();
        model::states(&d).iter().any(|s| s.name.eq_ignore_ascii_case(&name))
    });
    let label = if taken { lang::t0(&lang::CADCRAFT, "layerstate.replace.yes") } else { lang::t0(&lang::CADCRAFT, "layerstate.act.save") };
    if ui.button(label).clicked() {
        let note = app.layer_states.save_note.clone();
        return Some(lines_save(&name, &note, taken));
    }
    None
}

/// Rename and note a state: the target row's own fields.
fn edit_section(app: &mut UiApp, ui: &mut egui::Ui) -> Option<Vec<String>> {
    let mut out: Option<Vec<String>> = None;
    if let Some(from) = app.layer_states.rename_from.clone() {
        ui.horizontal(|ui| {
            ui.label(format!("{from} →"));
            ui.add(egui::TextEdit::singleline(&mut app.layer_states.rename_to).desired_width(140.0));
            if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.act.rename")).clicked() {
                let to = app.layer_states.rename_to.clone();
                app.layer_states.rename_from = None;
                out = Some(lines_rename(&from, &to));
            }
        });
    }
    if out.is_some() {
        return out;
    }
    if let Some(name) = app.layer_states.describe_for.clone() {
        ui.horizontal(|ui| {
            ui.label(format!("{name}:"));
            ui.add(egui::TextEdit::singleline(&mut app.layer_states.describe_text).desired_width(220.0));
            if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.opt.describe")).clicked() {
                let note = app.layer_states.describe_text.clone();
                app.layer_states.describe_for = None;
                out = Some(lines_describe(&name, &note));
            }
        });
    }
    out
}

/// The dialog. One operation per click; each is its own change, hence its own undo step.
pub fn window(app: &mut UiApp, ctx: &Context) {
    if !app.layer_states.open {
        return;
    }
    let mut open = app.layer_states.open;
    let mut act: Option<Vec<String>> = None;
    let states = listed(app);
    egui::Window::new(lang::t0(&lang::CADCRAFT, "layerstate.title"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(460.0)
        .show(ctx, |ui| {
            ui.label(lang::t0(&lang::CADCRAFT, "layerstate.hint"));
            act = list_section(app, ui, &states);
            ui.separator();
            props_section(app, ui);
            ui.separator();
            if let Some(lines) = save_section(app, ui) {
                act = Some(lines);
            }
            if let Some(lines) = edit_section(app, ui) {
                act = Some(lines);
            }
            ui.separator();
            if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.close")).clicked() {
                app.layer_states.open = false;
            }
        });
    if !open {
        app.layer_states.open = false;
    }
    if let Some(lines) = act {
        feed(app, &lines);
    }
}

/// The Layers panel's drop-down (0.12.1 `buildStatesBar`): every state, restoring the one chosen with the properties in
/// force now, then "Save current layers as…" and "Manage states…". Returns the lines to type when a state was chosen.
pub fn bar(app: &mut UiApp, ui: &mut egui::Ui) -> Option<Vec<String>> {
    let states = listed(app);
    let mut restore: Option<Vec<String>> = None;
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("layerstate.pick").selected_text(lang::t0(&lang::CADCRAFT, "layerstate.pick")).show_ui(ui, |ui| {
            for (name, summary, _) in &states {
                if ui.selectable_label(false, format!("{name}  {summary}")).clicked() {
                    restore = Some(restore_lines(app, name));
                }
            }
            ui.separator();
            if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.pick.save")).clicked() {
                app.layer_states.open = true;
            }
            if ui.button(lang::t0(&lang::CADCRAFT, "layerstate.pick.manage")).clicked() {
                app.layer_states.open = true;
            }
        });
    });
    restore
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_restore_types_the_prompts_the_command_asks() {
        assert_eq!(lines_restore("Plan", &[], false), vec!["-LAYERSTATE", "R", "Plan", "A", "N"]);
        assert_eq!(lines_restore("Plan", &["locked".to_string()], true), vec!["-LAYERSTATE", "R", "Plan", "C", "locked", "Y"]);
        // the default set is "all" in the engine's terms, so it takes the A path
        let all: Vec<String> = model::DEFAULT_KEYS.iter().map(|k| (*k).to_string()).collect();
        assert_eq!(lines_restore("Plan", &all, false), vec!["-LAYERSTATE", "R", "Plan", "A", "N"]);
        // a word no key matches is dropped by the model's own key filter, so a nonsense list becomes A
        assert_eq!(lines_restore("Plan", &["nonsense".to_string()], false), vec!["-LAYERSTATE", "R", "Plan", "A", "N"]);
    }

    #[test]
    fn a_save_answers_the_replace_question_only_when_it_is_asked() {
        assert_eq!(lines_save("Plan", "the note", false), vec!["-LAYERSTATE", "S", "Plan", "the note"]);
        assert_eq!(lines_save("Plan", "", true), vec!["-LAYERSTATE", "S", "Plan", "Y", ""]);
    }

    #[test]
    fn the_other_actions_are_their_prompts() {
        assert_eq!(lines_delete("Plan"), vec!["-LAYERSTATE", "D", "Plan"]);
        assert_eq!(lines_rename("A", "B"), vec!["-LAYERSTATE", "RE", "A", "B"]);
        assert_eq!(lines_describe("A", "note"), vec!["-LAYERSTATE", "DE", "A", "note"]);
    }

    #[test]
    fn the_properties_are_written_as_the_prompt_reads_them() {
        assert_eq!(props_text(&["on".to_string(), "locked".to_string()]), "on, locked");
        assert_eq!(props_text(&[]), model::DEFAULT_KEYS.join(", "));
    }
}
