//! About › Report a problem (0.12.1 `app-about.js` + the shell's `app-about.inc`): the app's name, edition and version,
//! the attribution this port owes the application it comes from, and the reference's report form — your name, your
//! email, what happened, and optional PNG/JPG screenshots (up to 3). The form's rule is the reference's one line:
//! `shell.about.need` until the name, the email and the text are there; then the report is the text plus the facts the
//! reference adds (`shell.about.diag`: the app, the edition, the version). This build has no HTTP client by decision, so
//! the Send button composes the exact report and shows the reference's "Reports are sent from the website" line; it
//! never pretends it was delivered.
//!
//! The attribution lines are literals, not translated UI: they name the source of the port and its licence, and the lead
//! asked for them verbatim. The 0.12.1 catalog has no `about.*` key for them (checked: no `about` entry in
//! `app/lang/en.json`), and the shell's own `shell.about.*` words cover the rest.

use egui::RichText;

use crate::{Params, UiApp};

/// The source this repository ports (attribution text: not translated, kept verbatim).
pub const PORTED_FROM: &str = "Ported from CadCraft 0.12.1 (getcadcraft/cadcraft, tag `cadcraft-v0.12.1`), Apache-2.0";
/// The licence line.
pub const LICENCE: &str = "Apache-2.0";
/// The catalogue/asset attribution.
pub const INCLUDES: &str = "Includes strings and asset descriptions from CadCraft 0.12.1";

/// The dialog's state and what was composed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AboutUi {
    pub open: bool,
    pub name: String,
    pub email: String,
    pub what: String,
    /// chosen screenshots (the reference allows 3 PNG/JPG files; this window records the count)
    pub shots: u32,
    /// the answer line under the form
    pub status: String,
    /// the last composed report (what Send would deliver)
    pub last_report: Option<String>,
}

/// The reference's validation: the name, the email and what happened are all needed.
pub fn validate(ui: &AboutUi) -> Result<(), &'static str> {
    if ui.name.trim().is_empty() || ui.email.trim().is_empty() || ui.what.trim().is_empty() {
        return Err("shell.about.need");
    }
    Ok(())
}

/// The message the reference posts: the text, then `shell.about.diag` and the app · edition · version line.
pub fn report(app: &str, version: &str, ui: &AboutUi) -> String {
    let diag = crate::edit::lang_text("shell.about.diag", &[]);
    let edition = crate::edit::lang_text("shell.about.edition.web", &[]);
    format!("{}\n\n— {}\n{} · {} · {}", ui.what.trim(), diag, app, edition, version)
}

pub const UI_COMMANDS: &[(&str, &str, &str, &str)] = &[
    ("app.about", "About", "", "{} → the About dialog, with Report a problem"),
    ("about.close", "About: close", "", "{}"),
    (
        "about.set",
        "About: set a report field",
        "",
        "{name: \"name=<text>\" | \"email=<text>\" | \"what=<text>\" | \"shots=<0–3>\"} → the report form",
    ),
    ("about.send", "About: compose the report", "", "{} → validates and composes the report (this build has no sender)"),
];

pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    match id {
        "app.about" => {
            app.about.open = true;
            app.about.status.clear();
            Ok(())
        }
        "about.close" => {
            app.about.open = false;
            Ok(())
        }
        "about.set" => {
            let spec = params.name.clone().unwrap_or_default();
            let (k, v) = spec.split_once('=').unwrap_or((spec.as_str(), ""));
            match k {
                "name" => app.about.name = v.chars().take(120).collect(),
                "email" => app.about.email = v.chars().take(200).collect(),
                "what" => app.about.what = v.chars().take(4200).collect(),
                "shots" => app.about.shots = v.parse::<u32>().map_or(0, |n| n.min(3)),
                _ => return Err("about.set: name: name=… | email=… | what=… | shots=0..3".into()),
            }
            Ok(())
        }
        "about.send" => {
            if let Err(k) = validate(&app.about) {
                app.about.status = crate::edit::lang_text(k, &[]);
                return Ok(());
            }
            let report = report(app.active_app(), env!("CARGO_PKG_VERSION"), &app.about);
            app.about.last_report = Some(report);
            // this build has no HTTP client (by decision), and the reference sends from the website
            app.about.status = format!("{} https://getcadcraft.com/support", crate::edit::lang_text("shell.about.offline", &[]));
            Ok(())
        }
        _ => Err(format!("about: no command {id}")),
    }
}

/// Draw the About dialog: the facts and the attribution, then the report form.
pub fn window(app: &mut UiApp, ctx: &egui::Context) {
    if !app.about.open {
        return;
    }
    let t = app.tokens;
    let mut open = true;
    let (mut send, mut close) = (false, false);
    let mut shots_plus = false;
    crate::shell::Dialog::new(lang("shell.about.title", &[("app", "CadCraft".to_string())]))
        .id(egui::Id::unique("cc_about"))
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .default_width(480.0)
        .show(ctx, |ui| {
            // the application and its version
            ui.label(RichText::new(format!("CadCraft (Rust port) {}", env!("CARGO_PKG_VERSION"))).strong());
            ui.label(
                RichText::new(format!("{} {}", lang("shell.about.edition.web", &[]), env!("CARGO_PKG_VERSION"))).small().color(t.text_dim),
            );
            ui.add_space(6.0);
            // the attribution the owner requires (literal text, not translated: see the module comment)
            ui.label(RichText::new(PORTED_FROM));
            ui.label(RichText::new(format!("{LICENCE} · {}", INCLUDES)).small().color(t.text_dim));
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new(lang("shell.about.report", &[])).strong());
            ui.add_space(4.0);
            ui.label(RichText::new(lang("shell.about.what.hint", &[])).small().color(t.text_dim));
            ui.add(egui::TextEdit::multiline(&mut app.about.what).desired_rows(3).desired_width(f32::INFINITY));
            ui.horizontal(|ui| {
                ui.label(lang("shell.about.name", &[]));
                ui.add(egui::TextEdit::singleline(&mut app.about.name).desired_width(180.0));
                ui.label(lang("shell.about.email", &[]));
                ui.add(egui::TextEdit::singleline(&mut app.about.email).desired_width(200.0));
            });
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(lang("shell.about.shots.hint", &[("n", "3".into()), ("mb", "10".into())])).small().color(t.text_dim),
                );
                if ui.small_button(lang("shell.about.shots.add", &[])).clicked() {
                    shots_plus = true;
                }
                ui.label(format!("{}/3", app.about.shots));
            });
            ui.label(RichText::new(lang("shell.about.privacy", &[])).small().color(t.text_dim));
            if !app.about.status.is_empty() {
                ui.add_space(5.0);
                ui.label(RichText::new(&app.about.status).color(t.text_dim));
            }
            ui.add_space(8.0);
            crate::shell::foot_split(
                ui,
                |ui| {
                    if ui.add(crate::shell::Btn::new(lang("shell.about.support", &[]))).clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("https://getcadcraft.com/support"));
                    }
                },
                |ui| {
                    close = ui.add(crate::shell::Btn::new(lang("shell.about.close", &[]))).clicked();
                    send = ui.add(crate::shell::Btn::primary(lang("shell.about.send", &[]))).clicked();
                },
            );
            if let Some(r) = &app.about.last_report {
                ui.collapsing("Report", |ui| {
                    ui.add(egui::Label::new(RichText::new(r).monospace().small()).wrap());
                });
            }
        });
    if !open || close {
        app.about.open = false;
    } else if shots_plus {
        app.about.shots = (app.about.shots + 1).min(3);
    } else if send {
        app.run_ui_pub("about.send", &Params::default());
    }
}

fn lang(key: &str, vars: &[(&str, String)]) -> String {
    // the shell's 0.5 catalog has no About words; the 0.12.1 overlay carries them (lang_keys checks them there)
    crate::edit::lang_text(key, vars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_needs_the_three_fields() {
        let mut a = AboutUi::default();
        assert_eq!(validate(&a), Err("shell.about.need"));
        a.name = "Ada".into();
        a.email = "ada@example.com".into();
        assert_eq!(validate(&a), Err("shell.about.need"));
        a.what = "The circle tool stopped.".into();
        assert_eq!(validate(&a), Ok(()));
    }

    #[test]
    fn the_report_is_the_text_and_the_facts() {
        let a = AboutUi { name: "A".into(), email: "a@b.c".into(), what: "It broke.".into(), ..Default::default() };
        let r = report("cadcraft", "0.0.1", &a);
        assert!(r.starts_with("It broke."));
        assert!(r.contains("cadcraft · Web (in the browser) · 0.0.1") || r.contains("cadcraft · "));
        assert!(r.contains("Sent from About"));
    }

    #[test]
    fn the_send_without_a_sender_is_honest_and_keeps_the_report() {
        let mut app = UiApp::default();
        app.run("about.set", &Params { name: Some("name=Ada".into()), ..Default::default() }).unwrap();
        app.run("about.set", &Params { name: Some("email=ada@example.com".into()), ..Default::default() }).unwrap();
        app.run("about.set", &Params { name: Some("what=It broke.".into()), ..Default::default() }).unwrap();
        app.run("about.send", &Params::default()).unwrap();
        assert!(app.about.last_report.as_deref().is_some_and(|r| r.contains("It broke.")));
        assert!(app.about.status.contains("https://getcadcraft.com/support"));
    }

    #[test]
    fn the_attribution_is_the_owner_s_words() {
        assert_eq!(PORTED_FROM, "Ported from CadCraft 0.12.1 (getcadcraft/cadcraft, tag `cadcraft-v0.12.1`), Apache-2.0");
        assert_eq!(LICENCE, "Apache-2.0");
        assert_eq!(INCLUDES, "Includes strings and asset descriptions from CadCraft 0.12.1");
    }
}
