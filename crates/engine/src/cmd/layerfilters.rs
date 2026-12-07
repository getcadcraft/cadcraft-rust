//! LAYERFILTER (`layerfilters-cmd.js` is not a thing in 0.12.1: the filters live in the Layers panel's filter bar.
//! The command exists so scripts and agents reach the same model headlessly — the panel's form and this share
//! `cc_cad::layerfilters`):
//!
//! ```text
//! -LAYERFILTER   ? (list), Save, Delete, Rename, Match
//!      Save    name, then the rule: layer names (WALL*, *-DIM), colour (number or #rrggbb), linetype,
//!              and on / frozen / locked / plot as Any, Yes or No (Enter for Any)
//!      Match   name: prints the layers it matches now (a new layer joins by itself)
//! ```

use cc_cad::js;
use cc_cad::layerfilters as model;

use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::Def;

/// The answer a prompt gave as text.
fn answer(r: &Reply) -> String {
    match r {
        Reply::Opt(k) | Reply::Str(k) => k.clone(),
        Reply::Num(n) => js::num_to_string(*n),
        _ => String::new(),
    }
}

fn list(c: &Ctx) {
    let filters = model::filters(&c.doc());
    if filters.is_empty() {
        c.print(&c.t("layerfilter.edit"));
        return;
    }
    for f in filters {
        let n = model::matching_layers(&c.doc(), &f.rule).len();
        let vars = [("name", f.name.clone()), ("n", n.to_string()), ("total", c.doc().layers.len().to_string())];
        c.print(&c.tv("layerfilter.count", &vars));
    }
}

/// `?` lists; `must_exist` re-asks for a name the drawing does not have.
async fn ask_name(c: &Ctx, prompt: &str, must_exist: bool) -> R<String> {
    loop {
        let r = c.string(prompt.to_string(), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?;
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
        let filters = model::filters(&c.doc());
        match model::get(&filters, &n) {
            Some(f) => return Ok(f.name.clone()),
            None => c.print(&c.tv("layerfilter.err.name", &[])),
        }
    }
}

/// One switch of the rule: Any (Enter), Yes or No.
async fn any_of(c: &Ctx, prompt: &str) -> R<Option<bool>> {
    let options = vec![c.opt("Y", &c.t("layerfilter.yes")), c.opt("N", &c.t("layerfilter.no"))];
    let r = c.keyword(prompt.to_string(), Opts { options, default: Some(Def::Str(String::new())), ..Opts::default() }).await?;
    Ok(match answer(&r).to_uppercase().as_str() {
        "Y" => Some(true),
        "N" => Some(false),
        _ => None,
    })
}

async fn save(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerfilter.name"), false).await?;
    if name.is_empty() {
        return Ok(());
    }
    let rule = model::Rule {
        pattern: answer(&c.string(c.t("layerfilter.pattern"), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?),
        ..model::Rule::default()
    };
    let mut rule = rule;
    let color = answer(&c.string(c.t("layerfilter.color"), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?);
    rule.color = match color.trim() {
        "" => None,
        c if c.starts_with('#') => Some(model::ColorKey::Hex(c.to_lowercase())),
        c => c.parse::<i64>().ok().filter(|i| (0..=256).contains(i)).map(model::ColorKey::Num),
    };
    let lt = answer(&c.string(c.t("layerfilter.linetype"), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?);
    rule.linetype = Some(lt).filter(|s| !s.is_empty());
    rule.on = any_of(c, &c.t("layerfilter.on")).await?;
    rule.frozen = any_of(c, &c.t("layerfilter.frozen")).await?;
    rule.locked = any_of(c, &c.t("layerfilter.locked")).await?;
    rule.plot = any_of(c, &c.t("layerfilter.plot")).await?;
    let mut result = None;
    c.change("LAYERFILTER", |d| {
        result = Some(model::save(d, &name, &rule));
        Ok(())
    })?;
    match result {
        Some(Ok(saved)) => {
            let n = model::matching_named(&c.doc(), &saved.name).len();
            let vars = [("name", saved.name), ("n", n.to_string())];
            c.print(&c.tv("layerfilter.saved", &vars));
        }
        Some(Err(model::SaveError::Name)) => c.print(&c.t("layerfilter.err.name")),
        Some(Err(model::SaveError::Many)) => c.print(&c.t("layerfilter.err.many")),
        None => {}
    }
    Ok(())
}

async fn describe_match(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerfilter.name"), true).await?;
    if name.is_empty() {
        return Ok(());
    }
    let names = model::matching_named(&c.doc(), &name);
    for n in names {
        c.print(&n);
    }
    Ok(())
}

async fn delete(c: &Ctx) -> R {
    let name = ask_name(c, &c.t("layerfilter.name"), true).await?;
    if name.is_empty() {
        return Ok(());
    }
    let mut done = false;
    c.change("LAYERFILTER", |d| {
        done = model::delete(d, &name).unwrap_or(false);
        Ok(())
    })?;
    if done {
        c.print(&c.tv("layerfilter.deleted", &[("name", name)]));
    }
    Ok(())
}

async fn rename(c: &Ctx) -> R {
    let from = ask_name(c, &c.t("layerfilter.name"), true).await?;
    if from.is_empty() {
        return Ok(());
    }
    let to = answer(&c.string(c.t("layerfilter.name"), Opts { default: Some(Def::Str(String::new())), ..Opts::default() }).await?);
    let mut done = false;
    c.change("LAYERFILTER", |d| {
        done = model::rename(d, &from, &to).unwrap_or(false);
        Ok(())
    })?;
    if !done {
        c.print(&c.t("layerfilter.err.name"));
    }
    Ok(())
}

/// `LAYERFILTER` / `-LAYERFILTER`.
pub async fn layerfilter(c: Ctx) -> R {
    list(&c);
    let options = vec![
        c.opt("?", "?"),
        c.opt("S", &c.t("layerfilter.save")),
        c.opt("D", &c.t("layerfilter.delete")),
        c.opt("R", &c.t("layerfilter.name")),
        c.opt("M", &c.t("layerfilter.pick")),
    ];
    let k = answer(&c.keyword(c.t("layerfilter.edit"), Opts { options, none: true, ..Opts::default() }).await?);
    match k.to_uppercase().as_str() {
        "?" => list(&c),
        "S" => save(&c).await?,
        "D" => delete(&c).await?,
        "R" => rename(&c).await?,
        "M" => describe_match(&c).await?,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_answer_is_a_number_or_a_hex_value() {
        // the parsing the command does, without the prompts
        let parse = |c: &str| match c.trim() {
            "" => None,
            c if c.starts_with('#') => Some(model::ColorKey::Hex(c.to_lowercase())),
            c => c.parse::<i64>().ok().filter(|i| (0..=256).contains(i)).map(model::ColorKey::Num),
        };
        assert_eq!(parse(""), None);
        assert_eq!(parse("7"), Some(model::ColorKey::Num(7)));
        assert_eq!(parse("300"), None);
        assert_eq!(parse("#AABBCC"), Some(model::ColorKey::Hex("#aabbcc".to_string())));
        assert_eq!(parse("red"), None);
    }
}
