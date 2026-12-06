//! Two-stage tooltips (0.12.1 `app-tooltips.js`, 0.10 BK.33): a command's tooltip shows its name (and key or typed word)
//! almost at once — 120 ms — and, while the pointer stays, adds its one-line help after 900 ms. A control that does not
//! run a command keeps its one line, and a disabled control keeps its own reason.
//!
//! The stages are a pure function of the hover's age ([`stage`]) so the timing is tested without a GUI; the window draws
//! the stage with egui's own tooltip, anchored to the widget (egui flips it at the window's edges).

use egui::RichText;

/// A command's name and key come after this long under the pointer.
pub const STAGE1_MS: f64 = 120.0;
/// The full help joins them after this long.
pub const STAGE2_MS: f64 = 900.0;

/// What a tooltip shows at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// nothing yet
    Hidden,
    /// the name, its key and the word that runs it
    Name,
    /// name and key, then the full help
    Full,
}

/// The stage at `elapsed_ms` under the pointer. `has_help` = the command has a description to add.
pub fn stage(elapsed_ms: f64, has_help: bool) -> Stage {
    if !elapsed_ms.is_finite() || elapsed_ms < STAGE1_MS {
        Stage::Hidden
    } else if has_help && elapsed_ms >= STAGE2_MS {
        Stage::Full
    } else {
        Stage::Name
    }
}

/// What a tooltip says: the first line (the name, its keys, the typed word) and the help added at stage 2.
pub fn text(name: &str, keys: &[&str], typed: Option<&str>, help: &str, stage: Stage) -> (String, String) {
    let mut first = name.to_string();
    for k in keys.iter().filter(|k| !k.is_empty()).take(2) {
        first.push_str("  ");
        first.push_str(k);
    }
    if let Some(w) = typed.filter(|w| !w.is_empty()) {
        first.push_str("  ");
        first.push_str(w);
    }
    let second = if stage == Stage::Full { help.to_string() } else { String::new() };
    (first, second)
}

/// Draw the two stages for one widget. `id` identifies the hover (one per button); the hover's age is kept in egui's
/// temporary store, so it survives frames and resets when the pointer leaves. `desc` empty = a one-line tip (stage 1).
pub fn two_stage(ui: &egui::Ui, resp: &egui::Response, id: egui::Id, name: &str, keys: &[&str], typed: Option<&str>, desc: &str) {
    let now = ui.input(|i| i.time);
    if !resp.hovered() {
        ui.ctx().data_mut(|d| d.remove::<f64>(id));
        return;
    }
    let start = ui.ctx().data_mut(|d| *d.get_temp_mut_or_insert_with(id, || now));
    let elapsed = (now - start) * 1000.0;
    let stage = stage(elapsed, !desc.is_empty());
    if stage == Stage::Hidden {
        return;
    }
    let (first, second) = text(name, keys, typed, desc, stage);
    egui::Tooltip::for_widget(resp).gap(6.0).show(|ui| {
        ui.label(RichText::new(first).strong());
        if !second.is_empty() {
            ui.label(RichText::new(second).small());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_stages_keep_the_reference_timings() {
        assert_eq!(stage(0.0, true), Stage::Hidden);
        assert_eq!(stage(119.0, true), Stage::Hidden);
        assert_eq!(stage(120.0, true), Stage::Name);
        assert_eq!(stage(899.0, true), Stage::Name);
        assert_eq!(stage(900.0, true), Stage::Full);
        // a control with no help never grows a second stage
        assert_eq!(stage(5000.0, false), Stage::Name);
        // a clock that is not a number never shows a tip
        assert_eq!(stage(f64::NAN, true), Stage::Hidden);
    }

    #[test]
    fn the_first_line_names_the_command_and_its_key() {
        let (a, b) = text("Line", &["L", "Ctrl+L"], Some("LINE"), "Draws a line.", Stage::Name);
        assert_eq!(a, "Line  L  Ctrl+L  LINE");
        assert_eq!(b, "");
        let (a, b) = text("Line", &["L"], Some("LINE"), "Draws a line.", Stage::Full);
        assert_eq!(a, "Line  L  LINE");
        assert_eq!(b, "Draws a line.");
    }

    #[test]
    fn an_empty_key_or_word_is_left_out() {
        let (a, _) = text("Move", &["", ""], Some(""), "", Stage::Name);
        assert_eq!(a, "Move");
    }
}
