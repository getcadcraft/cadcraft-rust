//! XDLIST, XDATA and REGAPP (`xdata-cmd.js`, CadCraft 0.12.1, ORS2.11): an object's extended data, listed and edited
//! from the command line, over [`cc_cad::xdata`] (the store `e.xd`, the drawing's `doc.meta.regapps` and the 16 KB
//! measure). 0.12.1 has no other command for it and no Properties-panel editor; this is the reference's whole set.
//!
//! ```text
//! XDLIST (XDL)   select objects: each one's extended data by application, CadCraft's own records too (read-only)
//! XDATA          select objects, name an application, then Add / Replace / Edit an item / Remove / List.
//!                Items: String, Real, Integer, Long, Point, lAyer, Handle, Begin, End, Done. A new name is
//!                registered first (REGAPP).
//! REGAPP         register an application name; Enter alone lists the registered ones
//! ```
//!
//! Two reference behaviours are kept as they are: the application is registered **before** the items are validated (a
//! rejected list leaves the registration, its own undo step), and removing an item number past a list's end reports the
//! removal while changing nothing.

use cc_cad::entity::Entity;
use cc_cad::js;
use cc_cad::xdata as model;

use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::{Def, Opt};

/// The answer a prompt gave as text.
fn answer(r: &Reply) -> String {
    match r {
        Reply::Opt(k) | Reply::Str(k) => k.clone(),
        Reply::Num(n) => js::num_to_string(*n),
        _ => String::new(),
    }
}

/// A number answer; Enter gives `default`.
async fn ask_number(c: &Ctx, prompt: String, default: f64) -> R<f64> {
    let r = c.number(prompt, Opts { default: Some(Def::Num(default)), ..Opts::default() }).await?;
    Ok(match r {
        Reply::Num(n) => n,
        Reply::Typed(n) => n,
        _ => default,
    })
}

/// A rounded reply as an item number; `0` when it is not a positive whole number inside `usize` (a typed `1e12`).
/// The cast is exact: only a whole number in range gets past the guards.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn item_number(x: f64) -> usize {
    if !x.is_finite() || x < 1.0 || x > 1_000_000_000.0 {
        return 0;
    }
    x as usize
}

fn word(c: &Ctx, kind: model::Kind) -> String {
    c.t(&format!("xd.kind.{}", kind.key()))
}

/// The lines of one application's items (`xd.item`).
fn print_items(c: &Ctx, items: &[model::Item]) {
    for (i, it) in items.iter().enumerate() {
        let vars =
            [("n", i.saturating_add(1).to_string()), ("code", it.code().to_string()), ("kind", word(c, it.kind())), ("text", it.shown())];
        c.print(&c.tv("xd.item", &vars));
    }
}

/// An application's header and its items (`xd.app` / `xd.app.own`).
fn print_app(c: &Ctx, app: &str, items: &[model::Item], own: bool) {
    let vars = [("app", app.to_string()), ("n", items.len().to_string()), ("bytes", model::size_of(items, Some(app)).to_string())];
    c.print(&c.tv(if own { "xd.app.own" } else { "xd.app" }, &vars));
    print_items(c, items);
}

/// The item kinds XDATA offers (`ITEM_OPTIONS`).
fn item_options(c: &Ctx) -> Vec<Opt> {
    vec![
        c.opt("S", &c.t("xd.o.string")),
        c.opt("R", &c.t("xd.o.real")),
        c.opt("I", &c.t("xd.o.integer")),
        c.opt("L", &c.t("xd.o.long")),
        c.opt("P", &c.t("xd.o.point")),
        c.opt("A", &c.t("xd.o.layer")),
        c.opt("H", &c.t("xd.o.handle")),
        c.opt("B", &c.t("xd.o.begin")),
        c.opt("E", &c.t("xd.o.end")),
        c.opt("D", &c.t("xd.o.done")),
    ]
}

/// One item's key and group code (`ITEMS`), for the prompt and the refusal words.
fn code_of(key: &str) -> i64 {
    match key {
        "R" => 1040,
        "I" => 1070,
        "L" => 1071,
        "P" => 1010,
        "A" => 1003,
        "H" => 1005,
        "B" | "E" => 1002,
        _ => 1000,
    }
}

/// The item key to ask for when EDIT keeps a code (`ITEMS` reversed, with a point or real code's fallback).
fn key_of(code: i64) -> Option<&'static str> {
    match code {
        1000 => Some("S"),
        1003 => Some("A"),
        1005 => Some("H"),
        1010..=1013 => Some("P"),
        1040..=1042 => Some("R"),
        1070 => Some("I"),
        1071 => Some("L"),
        _ => None,
    }
}

fn bad_value(c: &Ctx, key: &str) {
    let kind = model::Kind::of(code_of(key));
    c.print(&c.tv("xd.bad.value", &[("kind", word(c, kind))]));
}

/// One typed or picked item (`askText` / `askItem`); `None` when the value is refused (the refusal is printed).
async fn ask_item(c: &Ctx, key: &str) -> R<Option<model::Item>> {
    match key {
        "B" => return Ok(Some(model::Item::brace(true))),
        "E" => return Ok(Some(model::Item::brace(false))),
        "S" => {
            let s = answer(&c.string(c.t("xd.ask.string"), Opts::default()).await?);
            return Ok(match model::Item::text(&s) {
                Some(it) => Some(it),
                None => {
                    bad_value(c, key);
                    None
                }
            });
        }
        "A" => {
            let s = answer(&c.string(c.t("xd.ask.layer"), Opts::default()).await?).trim().to_string();
            if s.is_empty() {
                return Ok(None);
            }
            if c.doc().layers.get(&s).is_none() {
                c.print(&c.tv("xd.bad.layer", &[("name", s)]));
                return Ok(None);
            }
            return Ok(match model::Item::layer(&s) {
                Some(it) => Some(it),
                None => {
                    bad_value(c, key);
                    None
                }
            });
        }
        "H" => {
            let s = answer(&c.string(c.t("xd.ask.handle"), Opts::default()).await?).trim().to_string();
            if s.is_empty() {
                return Ok(None);
            }
            let id = u64::from_str_radix(&s, 16).ok().filter(|id| c.doc().get(*id).is_some());
            if id.is_none() {
                c.print(&c.tv("xd.bad.handle", &[("handle", s)]));
                return Ok(None);
            }
            return Ok(match model::Item::handle(&s) {
                Some(it) => Some(it),
                None => {
                    bad_value(c, key);
                    None
                }
            });
        }
        "P" => {
            let r = c.point(c.t("xd.ask.point"), Opts::default()).await?;
            let Some(p) = r.point() else { return Ok(None) };
            return Ok(match model::Item::point([p.x, p.y, 0.0]) {
                Some(it) => Some(it),
                None => {
                    bad_value(c, key);
                    None
                }
            });
        }
        _ => {}
    }
    let prompt = match key {
        "R" => c.t("xd.ask.real"),
        "I" => c.t("xd.ask.int"),
        "L" => c.t("xd.ask.long"),
        _ => c.t("xd.ask.string"),
    };
    let r = c.number(prompt, Opts::default()).await?;
    let Reply::Num(n) = r else { return Ok(None) };
    let item = match key {
        "R" => model::Item::real(n),
        "I" => model::Item::integer(n),
        "L" => model::Item::long(n),
        _ => model::Item::real(n),
    };
    Ok(match item {
        Some(it) => Some(it),
        None => {
            bad_value(c, key);
            None
        }
    })
}

/// Items until Done (`askItems`).
async fn ask_items(c: &Ctx) -> R<Vec<model::Item>> {
    let mut items: Vec<model::Item> = Vec::new();
    loop {
        let vars = [("n", items.len().saturating_add(1).to_string())];
        let default = if items.is_empty() { "S" } else { "D" };
        let options = item_options(c);
        let r =
            c.keyword(c.tv("xd.item.prompt", &vars), Opts { options, default: Some(Def::Str(default.into())), ..Opts::default() }).await?;
        let k = answer(&r).to_uppercase();
        if k.is_empty() || k == "D" {
            break;
        }
        if let Some(it) = ask_item(c, &k).await? {
            items.push(it);
        }
    }
    Ok(items)
}

/// The reference's refusal words for a [`model::XdError`] a change returned.
fn failure(c: &Ctx, r: &model::XdError, app: &str) {
    match r {
        model::XdError::Readonly => c.print(&c.tv("xd.err.readonly", &[("app", app.to_string())])),
        model::XdError::Braces { .. } => c.print(&c.t("xd.err.braces")),
        model::XdError::Room { over } => {
            c.print(&c.tv("xd.err.room", &[("over", over.to_string()), ("limit", model::XD_LIMIT.to_string())]))
        }
        model::XdError::Name => c.print(&c.t("xd.err.name")),
    }
}

/// Apply `make` to every target, refusing all of them when one refuses, then update them in one undo step
/// (`change(label, …)` in the reference). `None` when it was refused.
fn commit(
    c: &Ctx,
    app: &str,
    targets: &[u64],
    make: impl Fn(&Entity, &[model::Item]) -> Result<Entity, model::XdError>,
) -> R<Option<usize>> {
    let mut changes: Vec<(u64, Entity)> = Vec::new();
    {
        let d = c.doc();
        for id in targets {
            let Some(e) = d.get(*id).cloned() else { continue };
            let cur = model::items_of(&e, app).unwrap_or_default();
            match make(&e, &cur) {
                Ok(next) => changes.push((*id, next)),
                Err(err) => {
                    failure(c, &err, app);
                    return Ok(None);
                }
            }
        }
    }
    let n = changes.len();
    c.change("XDATA", |d| {
        for (id, e) in changes {
            d.update(id, e)?;
        }
        Ok(())
    })?;
    Ok(Some(n))
}

/// Register a name if it is not registered yet (the reference's `reg()`; its own undo step, as `registerApp` is).
fn register(c: &Ctx, app: &str) -> R<()> {
    if model::is_registered(&c.doc(), app) {
        return Ok(());
    }
    let (mut added, mut full) = (false, false);
    c.change("REGAPP", |d| {
        match model::register_app(d, app) {
            Ok(r) => added = r.added,
            Err(model::RegError::Full) => full = true,
            Err(model::RegError::Name) => {}
            Err(model::RegError::Doc(e)) => return Err(e),
        }
        Ok(())
    })?;
    if added {
        c.print(&c.tv("xd.regapp.added", &[("app", app.to_string())]));
    } else if full {
        c.print(&c.t("xd.err.many"));
    }
    Ok(())
}

/// `XDLIST` (`XDL`): each selected object's extended data, or the "no extended data" line.
pub async fn xdlist(c: Ctx) -> R {
    let ids = c.select(Some(c.t("xd.select")), false).await?;
    if ids.is_empty() {
        return Ok(());
    }
    let mut shown = 0usize;
    {
        let d = c.doc();
        for id in &ids.0 {
            let Some(e) = d.get(*id) else { continue };
            let list = model::list_of(e);
            if list.is_empty() {
                continue;
            }
            shown = shown.saturating_add(1);
            let vars = [("type", crate::cmd::inquiry::type_name(&c, e)), ("id", format!("{id:X}")), ("room", model::room(e).to_string())];
            c.print(&c.tv("xd.object", &vars));
            for a in &list {
                print_app(&c, &a.app, &a.items, a.own);
            }
        }
    }
    if shown == 0 {
        c.print(&c.tv("xd.none", &[("n", ids.len().to_string())]));
    }
    Ok(())
}

/// `REGAPP`: register a name; Enter alone lists the registered ones.
pub async fn regapp(c: Ctx) -> R {
    let name = answer(&c.string(c.t("xd.regapp.prompt"), Opts::default()).await?).trim().to_string();
    if name.is_empty() {
        let mut list: Vec<String> = vec!["ACAD".to_string(), "CADCRAFT".to_string()];
        list.extend(model::registered(&c.doc()));
        let vars = [("n", list.len().to_string()), ("list", list.join(", "))];
        c.print(&c.tv("xd.regapp.list", &vars));
        return Ok(());
    }
    let (mut added, mut full, mut bad) = (false, false, false);
    c.change("REGAPP", |d| {
        match model::register_app(d, &name) {
            Ok(r) => added = r.added,
            Err(model::RegError::Full) => full = true,
            Err(model::RegError::Name) => bad = true,
            Err(model::RegError::Doc(e)) => return Err(e),
        }
        Ok(())
    })?;
    if bad {
        c.print(&c.t("xd.err.name"));
    } else if added {
        c.print(&c.tv("xd.regapp.added", &[("app", name)]));
    } else if full {
        c.print(&c.t("xd.err.many"));
    } else {
        c.print(&c.tv("xd.regapp.had", &[("app", name)]));
    }
    Ok(())
}

/// `XDATA`: select objects, name an application, then Add / Replace / Edit an item / Remove / List.
pub async fn xdata(c: Ctx) -> R {
    let sel = c.select(Some(c.t("xd.select")), false).await?;
    if sel.is_empty() {
        return Ok(());
    }
    let targets: Vec<u64> = {
        let d = c.doc();
        sel.0.iter().copied().filter(|id| d.get(*id).is_some_and(|e| d.editable(e))).collect()
    };
    if targets.is_empty() {
        c.print(&c.t("xd.locked"));
        return Ok(());
    }
    let app = answer(&c.string(c.t("xd.app.prompt"), Opts::default()).await?).trim().to_string();
    if app.is_empty() {
        return Ok(());
    }
    if !model::check_name(&app) {
        c.print(&c.t("xd.err.name"));
        return Ok(());
    }
    if model::is_own(&app) || model::is_acad(&app) {
        c.print(&c.tv("xd.err.readonly", &[("app", app)]));
        return Ok(());
    }
    let options = vec![
        c.opt("A", &c.t("xd.o.add")),
        c.opt("R", &c.t("xd.o.replace")),
        c.opt("E", &c.t("xd.o.edit")),
        c.opt("X", &c.t("xd.o.remove")),
        c.opt("L", &c.t("xd.o.list")),
    ];
    let option = answer(&c.keyword(c.t("xd.option"), Opts { options, default: Some(Def::Str("A".into())), ..Opts::default() }).await?)
        .to_uppercase();
    match option.as_str() {
        "L" => {
            let d = c.doc();
            for id in &targets {
                let Some(e) = d.get(*id) else { continue };
                let items = model::items_of(e, &app).unwrap_or_default();
                print_app(&c, &app, &items, false);
            }
        }
        "X" => {
            let n = ask_number(&c, c.t("xd.remove.which"), 0.0).await?;
            let idx = if n.is_finite() { js::round(n) } else { 0.0 };
            let which = if idx > 0.0 { Some(item_number(idx)) } else { None };
            let done = commit(&c, &app, &targets, |e, cur| match which {
                Some(k) if k >= 1 && k <= cur.len() => {
                    let at = k.saturating_sub(1);
                    let next: Vec<model::Item> = cur.iter().enumerate().filter(|(i, _)| *i != at).map(|(_, it)| it.clone()).collect();
                    model::with_app(e, &app, &next)
                }
                // a number past the end changes nothing, as the reference leaves `{ ...e }`
                Some(_) => Ok(e.clone()),
                None => model::with_app(e, &app, &[]),
            })?;
            if let Some(done) = done {
                let vars = [("n", done.to_string()), ("app", app.clone()), ("item", js::num_to_string(idx))];
                c.print(&c.tv(if idx > 0.0 { "xd.removed.item" } else { "xd.removed" }, &vars));
            }
        }
        "E" => {
            let first = {
                let d = c.doc();
                targets.first().and_then(|id| d.get(*id).cloned())
            };
            let cur = first.as_ref().map(|e| model::items_of(e, &app).unwrap_or_default()).unwrap_or_default();
            if cur.is_empty() {
                c.print(&c.tv("xd.noapp", &[("app", app.clone())]));
                return Ok(());
            }
            print_items(&c, &cur);
            let n = ask_number(&c, c.t("xd.edit.which"), 1.0).await?;
            let n = if n.is_finite() { js::round(n) } else { 0.0 };
            let k = item_number(n);
            if k == 0 || k > cur.len() {
                let shown = if n == 0.0 || !n.is_finite() { 0.0 } else { n };
                c.print(&c.tv("xd.err.item", &[("n", js::num_to_string(shown))]));
                return Ok(());
            }
            let Some(orig) = cur.get(k.saturating_sub(1)) else { return Ok(()) };
            let code = orig.code();
            let Some(key) = key_of(code) else {
                c.print(&c.t("xd.edit.brace"));
                return Ok(());
            };
            if code == 1002 {
                c.print(&c.t("xd.edit.brace"));
                return Ok(());
            }
            let Some(new) = ask_item(&c, key).await? else { return Ok(()) };
            let done = commit(&c, &app, &targets, |e, list| {
                if list.len() < k {
                    return Ok(e.clone());
                }
                let next: Vec<model::Item> = list
                    .iter()
                    .enumerate()
                    .filter_map(|(i, it)| if i.saturating_add(1) == k { it.with_same_kind(&new) } else { Some(it.clone()) })
                    .collect();
                model::with_app(e, &app, &next)
            })?;
            if let Some(done) = done {
                let vars = [("n", done.to_string()), ("app", app.clone()), ("item", k.to_string())];
                c.print(&c.tv("xd.edited", &vars));
            }
        }
        "A" | "R" => {
            let added = option == "A";
            let items = ask_items(&c).await?;
            if items.is_empty() && added {
                c.print(&c.t("xd.nothing"));
                return Ok(());
            }
            register(&c, &app)?;
            let done = commit(&c, &app, &targets, |e, cur| {
                let mut list: Vec<model::Item> = if added { cur.to_vec() } else { Vec::new() };
                list.extend(items.iter().cloned());
                model::with_app(e, &app, &list)
            })?;
            if let Some(done) = done {
                let vars = [("n", done.to_string()), ("app", app.clone())];
                c.print(&c.tv(if added { "xd.added" } else { "xd.replaced" }, &vars));
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edits_item_key_keeps_the_codes_the_reference_keeps() {
        assert_eq!(key_of(1000), Some("S"));
        assert_eq!(key_of(1003), Some("A"));
        assert_eq!(key_of(1005), Some("H"));
        for code in 1010..=1013 {
            assert_eq!(key_of(code), Some("P"), "every point code asks for a point");
        }
        for code in 1040..=1042 {
            assert_eq!(key_of(code), Some("R"), "every real code asks for a real");
        }
        assert_eq!(key_of(1070), Some("I"));
        assert_eq!(key_of(1071), Some("L"));
        assert_eq!(key_of(1002), None, "a control brace cannot be edited");
        assert_eq!(key_of(1004), None);
    }

    #[test]
    fn an_item_key_names_the_code_the_reference_gives_it() {
        assert_eq!(code_of("S"), 1000);
        assert_eq!(code_of("R"), 1040);
        assert_eq!(code_of("I"), 1070);
        assert_eq!(code_of("L"), 1071);
        assert_eq!(code_of("P"), 1010);
        assert_eq!(code_of("A"), 1003);
        assert_eq!(code_of("H"), 1005);
        assert_eq!(code_of("B"), 1002);
        assert_eq!(code_of("E"), 1002);
    }
}
