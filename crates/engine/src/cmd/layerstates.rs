//! LAYERSTATE and -LAYERSTATE (`layerstates-cmd.js`, CadCraft 0.12.1, ORS3.8): save what every layer is set to under a
//! name, and bring it back later. The record and its rules are [`cc_cad::layerstates`]; this module is the command line:
//!
//! ```text
//! LAYERSTATE (LAS)   the dialog when the window has one, else the prompts below
//! -LAYERSTATE        ? (list), Save, Restore, Rename, Delete, Describe
//!      Save     name, then Replace? (when the name is taken), then a note (Enter for none)
//!      Restore  name, then Which properties [All / Choose a list], then Turn off layers that are not in the
//!               state? [Yes / No]; one undo step
//!      Rename   name, new name      Delete   name      Describe   name, new note
//! ```
//!
//! A state is kept with the drawing (`doc.meta.layerStates`, the classes block of DXF and DWG).

use cc_cad::js;
use cc_cad::layerstates as model;

use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::Def;

/// `iso(ms)`: the reference's `new Date().toISOString()` shape, UTC, to the millisecond (a drawing records when a
/// state was saved; the engine reads the clock the session hands it, never the system's).
#[allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_possible_wrap, clippy::cast_sign_loss)]
pub fn iso(ms: f64) -> String {
    if !ms.is_finite() {
        return String::new();
    }
    // ECMAScript's date range, which is also the reference's (`new Date()`): +-8.64e15 ms, so every operation below is a
    // 64-bit integer that cannot overflow and the casts are exact after `round`.
    let ms = ms.clamp(-8.64e15, 8.64e15).round();
    // Howard Hinnant's civil_from_days
    let z = (ms.div_euclid(86_400_000.0)).floor() as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    let day_ms = ms - (ms.div_euclid(86_400_000.0)).floor() * 86_400_000.0;
    let total = day_ms.floor() as i64;
    let (hh, mm, ss, milli) = (total / 3_600_000, (total / 60_000) % 60, (total / 1000) % 60, total % 1000);
    format!("{year:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}.{milli:03}Z")
}

/// The answer a prompt gave as text (`{ option: key }`, a typed string, or a number).
fn answer(r: &Reply) -> String {
    match r {
        Reply::Opt(k) | Reply::Str(k) => k.clone(),
        Reply::Num(n) => js::num_to_string(*n),
        _ => String::new(),
    }
}

/// 0.12.1 `parseProps`: "on, frozen" → the property keys named, and the words no key matches. A word matches a key's
/// start (two letters or more) or one of the reference's spellings.
pub fn parse_props(text: &str) -> (Vec<String>, Vec<String>) {
    let mut keys: Vec<String> = Vec::new();
    let mut bad: Vec<String> = Vec::new();
    for w in text.split([',', ';', ' ']).map(|x| x.trim().to_lowercase()).filter(|w| !w.is_empty()) {
        if w == "all" {
            return (model::DEFAULT_KEYS.iter().map(|k| (*k).to_string()).collect(), Vec::new());
        }
        let alias = match w.as_str() {
            "off" => Some("on"),
            "freeze" | "thaw" => Some("frozen"),
            "lock" => Some("locked"),
            "colour" => Some("color"),
            "ltype" => Some("linetype"),
            "lw" => Some("lineweight"),
            "vp" => Some("vpfreeze"),
            "plotstyle" | "style" => Some("pstyle"),
            "note" => Some("description"),
            _ => None,
        };
        let hit = alias.map(str::to_string).or_else(|| {
            model::RESTORE_KEYS
                .iter()
                .find(|k| **k == w.as_str())
                .map(|k| (*k).to_string())
                .or_else(|| model::RESTORE_KEYS.iter().find(|k| w.len() >= 2 && k.starts_with(&w)).map(|k| (*k).to_string()))
        });
        match hit {
            Some(k) => {
                if !keys.contains(&k) {
                    keys.push(k);
                }
            }
            None => bad.push(w),
        }
    }
    (keys, bad)
}

fn list(c: &Ctx) {
    let states = model::states(&c.doc());
    if states.is_empty() {
        c.print(&c.t("layerstate.none"));
        return;
    }
    for s in states {
        let (layers, _on, frozen, locked) = model::summary(&s);
        let vars = [("name", s.name.clone()), ("n", layers.to_string()), ("frozen", frozen.to_string()), ("locked", locked.to_string())];
        let mut line = format!("  {}  {}", s.name, c.tv("layerstate.item", &vars));
        if !s.description.is_empty() {
            line.push_str("  ");
            line.push_str(&s.description);
        }
        c.print(&line);
    }
}

/// Ask for a state's name; `?` lists the states and asks again, and `must_exist` refuses a name the drawing does not
/// have (printing the reference's message) by asking again.
async fn ask_name(c: &Ctx, prompt: &str, must_exist: bool) -> R<String> {
    let mut prompt = prompt.to_string();
    loop {
        let r = c.string(prompt.clone(), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?;
        let n = answer(&r).trim().to_string();
        if n.is_empty() {
            return Ok(String::new());
        }
        if n == "?" {
            list(c);
            continue;
        }
        if !must_exist {
            return Ok(n);
        }
        let states = model::states(&c.doc());
        match model::get(&states, &n) {
            Some(s) => return Ok(s.name.clone()),
            None => {
                c.print(&c.tv("layerstate.err.missing", &[("name", n.clone())]));
                prompt = prompt.split_whitespace().next().unwrap_or("").to_string();
                if prompt.is_empty() {
                    return Ok(String::new());
                }
            }
        }
    }
}

async fn yes_no(c: &Ctx, prompt: &str, default: &str) -> R<bool> {
    let options = vec![c.opt("Y", &c.t("opt.yes")), c.opt("N", &c.t("opt.no"))];
    let r = c.keyword(prompt.to_string(), Opts { options, default: Some(Def::Str(default.into())), ..Opts::default() }).await?;
    Ok(answer(&r).eq_ignore_ascii_case("Y"))
}

async fn save(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerstate.line.name"), false).await?;
    if name.is_empty() {
        return Ok(());
    }
    let states = model::states(&c.doc());
    let mut overwrite = false;
    if let Some(existing) = model::get(&states, &name) {
        let prompt = c.tv("layerstate.line.replace", &[("name", existing.name.clone())]);
        if !yes_no(c, &prompt, "N").await? {
            return Ok(());
        }
        overwrite = true;
    }
    let note = answer(&c.string(c.t("layerstate.line.desc"), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?);
    let saved = iso(c.sh.st.borrow().clock.map(|(ms, _)| ms).unwrap_or(0.0));
    let outcome = {
        let mut result = None;
        c.change("LAYERSTATE", |d| {
            result = Some(model::save(d, &name, &note, overwrite, &saved));
            Ok(())
        })?;
        match result {
            Some(r) => r,
            None => return Ok(()),
        }
    };
    match outcome {
        Ok(s) => {
            let key = if s.replaced { "layerstate.replaced" } else { "layerstate.saved" };
            let vars = [("name", s.name), ("n", s.layers.to_string())];
            c.print(&c.tv(key, &vars));
        }
        Err(model::SaveError::Name) => c.print(&c.t("layerstate.err.name")),
        Err(model::SaveError::Exists(n)) => c.print(&c.tv("layerstate.err.exists", &[("name", n)])),
        Err(model::SaveError::Many) => c.print(&c.t("layerstate.err.many")),
    }
    Ok(())
}

async fn restore(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerstate.line.name"), true).await?;
    if name.is_empty() {
        return Ok(());
    }
    let which_options = vec![c.opt("A", &c.t("opt.all")), c.opt("C", &c.t("layerstate.opt.choose"))];
    let which = answer(
        &c.keyword(c.t("layerstate.line.which"), Opts { options: which_options, default: Some(Def::Str("A".into())), ..Opts::default() })
            .await?,
    );
    let mut props: Vec<String> = Vec::new();
    if which.eq_ignore_ascii_case("C") {
        let default = model::DEFAULT_KEYS.join(", ");
        let prompt = c.tv("layerstate.line.props", &[("list", model::RESTORE_KEYS.join(", ")), ("default", default.clone())]);
        let text = answer(&c.string(prompt, Opts { default: Some(Def::Str(default)), ..Opts::default() }).await?);
        let (keys, bad) = parse_props(&text);
        if !bad.is_empty() {
            c.print(&c.tv("layerstate.err.props", &[("list", bad.join(", "))]));
            return Ok(());
        }
        props = keys;
    }
    let off = yes_no(c, &c.t("layerstate.line.off"), "N").await?;
    let outcome = {
        let mut result = None;
        c.change("LAYERSTATE", |d| {
            result = Some(model::restore(d, &name, &props, off));
            Ok(())
        })?;
        match result {
            Some(r) => r,
            None => return Ok(()),
        }
    };
    match outcome {
        Ok(r) => {
            let vars = [("name", name.clone()), ("n", r.restored.to_string()), ("changed", r.changed.to_string())];
            c.print(&c.tv("layerstate.restored", &vars));
            if !r.missing.is_empty() {
                let vars = [("n", r.missing.len().to_string()), ("list", r.missing.join(", "))];
                c.print(&c.tv("layerstate.missing", &vars));
            }
            if !r.off.is_empty() {
                let vars = [("n", r.off.len().to_string()), ("list", r.off.join(", "))];
                c.print(&c.tv("layerstate.turnedoff", &vars));
            }
            if !r.kept.is_empty() {
                c.print(&c.tv("layerstate.kept", &[("name", r.kept.join(", "))]));
            }
        }
        Err(e) => c.print(&e.to_string()),
    }
    Ok(())
}

async fn rename(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerstate.line.name"), true).await?;
    if name.is_empty() {
        return Ok(());
    }
    let to = answer(&c.string(c.t("layerstate.line.newname"), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?);
    let to = to.trim().to_string();
    let mut done = false;
    c.change("LAYERSTATE", |d| {
        done = model::rename(d, &name, &to).unwrap_or(false);
        Ok(())
    })?;
    if done {
        c.print(&c.tv("layerstate.renamed", &[("from", name), ("to", to)]));
    } else {
        c.print(&c.tv("layerstate.err.taken", &[("name", to)]));
    }
    Ok(())
}

async fn delete(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerstate.line.name"), true).await?;
    if name.is_empty() {
        return Ok(());
    }
    let mut done = false;
    c.change("LAYERSTATE", |d| {
        done = model::delete(d, &name).unwrap_or(false);
        Ok(())
    })?;
    if done {
        c.print(&c.tv("layerstate.deleted", &[("name", name.clone())]));
    } else {
        c.print(&c.tv("layerstate.err.missing", &[("name", name)]));
    }
    Ok(())
}

async fn describe(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerstate.line.name"), true).await?;
    if name.is_empty() {
        return Ok(());
    }
    let note = answer(&c.string(c.t("layerstate.line.desc"), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?);
    let mut done = false;
    c.change("LAYERSTATE", |d| {
        done = model::describe(d, &name, &note).unwrap_or(false);
        Ok(())
    })?;
    if done {
        c.print(&c.tv("layerstate.described", &[("name", name)]));
    }
    Ok(())
}

/// `-LAYERSTATE`: the prompts, for scripts and for a window with no layer-states dialog.
pub async fn layerstate_line(c: Ctx) -> R {
    list(&c);
    let options = vec![
        c.opt("?", "?"),
        c.opt("S", &c.t("layerstate.act.save")),
        c.opt("R", &c.t("layerstate.act.restore")),
        c.opt("RE", &c.t("layerstate.act.rename")),
        c.opt("D", &c.t("layerstate.act.delete")),
        c.opt("DE", &c.t("layerstate.opt.describe")),
    ];
    let k = answer(&c.keyword(c.t("layerstate.line.option"), Opts { options, none: true, ..Opts::default() }).await?);
    match k.to_uppercase().as_str() {
        "" | "?" => {
            if k == "?" {
                list(&c);
            }
        }
        "S" => save(&c).await?,
        "R" => restore(&c).await?,
        "RE" => rename(&c).await?,
        "D" => delete(&c).await?,
        "DE" => describe(&c).await?,
        _ => {}
    }
    Ok(())
}

/// `LAYERSTATE` (LAS): the window's dialog when it has one (the same prompts otherwise). A session with a dialog puts
/// the request on the host and the command ends, so each save in the dialog is its own undo step.
pub async fn layerstate(c: Ctx) -> R {
    // 0.12.1: the window's dialog when it has one (`host.layerStates({ focusName })`), else the same prompts
    if c.sh.host.borrow_mut().layer_states(None) {
        return Ok(());
    }
    layerstate_line(c).await
}

/// The commands' answers, for a session that prints the reference's words.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_iso_date_is_utc_to_the_millisecond() {
        assert_eq!(iso(0.0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_000.0), "1970-01-01T00:00:01.000Z");
        // 2026-12-04T00:00:00Z
        let ms = 1_796_342_400_000.0;
        assert_eq!(iso(ms), "2026-12-04T00:00:00.000Z");
    }

    #[test]
    fn the_property_words_match_the_reference_spellings() {
        assert_eq!(parse_props("on, frozen").0, vec!["on".to_string(), "frozen".to_string()]);
        assert_eq!(parse_props("off lock").0, vec!["on".to_string(), "locked".to_string()]);
        assert_eq!(parse_props("A").1, vec!["a".to_string()], "one letter is too short to match a key");
        assert_eq!(parse_props("all").0.len(), model::DEFAULT_KEYS.len());
        assert_eq!(parse_props("colour ltype").0, vec!["color".to_string(), "linetype".to_string()]);
        let (keys, bad) = parse_props("on, colour, badword");
        assert_eq!(keys, vec!["on".to_string(), "color".to_string()]);
        assert_eq!(bad, vec!["badword".to_string()]);
    }
}
