//! `blockparams-cmd.js` and `paramblock-cmd.js` (0.12.1 S7): `BPARAMS` / `-BPARAMS` — the block Parameters manager on the
//! command line — and `PBLOCK` — what the parameters do (actions, grips, size tables and the values a parameter takes).
//!
//! The reference's own prompts, keyword sets, defaults and lines are used. In the block editor the edits belong to the
//! editor (BCLOSE saves them, Discard drops them); outside it each edit is one undo step on the block definition, and a
//! selected reference's own values are one undo step on that reference. `PBEXPORT` (a Library item file) is not part of
//! this port: the Library item format and validator are another slice.

use cc_cad::blockparams::{self as B, BlockParams, Edit, RefBp, StateFill};
use cc_cad::entity::{Entity, Geo};
use cc_cad_geom::geom::{M, insert_matrix, m_apply, m_inverse};
use cc_geom::P2;
use serde_json::Value;
use serde_json::json;

use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::Def;

/// The answer a prompt gave as text.
fn answer(r: &Reply) -> String {
    match r {
        Reply::Opt(k) | Reply::Str(k) => k.clone(),
        Reply::Num(n) => cc_cad::js::num_to_string(*n),
        _ => String::new(),
    }
}

/// A typed answer; Enter (nothing typed) takes the default the prompt shows (`askText`).
async fn ask(c: &Ctx, key: &str, def: Option<String>) -> R<String> {
    let r = c.string(c.t(key), Opts { default: def.clone().map(Def::Str), ..Opts::default() }).await?;
    let v = answer(&r);
    let v = cc_cad::js::trim(&v);
    Ok(if v.is_empty() { def.unwrap_or_default() } else { v.to_string() })
}

/// A keyword answer's key.
async fn keyword(c: &Ctx, key: &str, options: Vec<crate::input::Opt>, default: &str) -> R<String> {
    let r = c.keyword(c.t(key), Opts { options, default: Some(Def::Str(default.into())), ..Opts::default() }).await?;
    Ok(r.option().unwrap_or(default).to_string())
}

/// `say(c, r)`: a failed edit prints the reference's line and returns false.
fn say<T>(c: &Ctx, r: &Edit<T>) -> bool {
    if r.ok {
        return true;
    }
    let err = r.error.as_deref().unwrap_or("");
    let (key, arg) = err.split_once(':').unwrap_or((err, ""));
    let why =
        if key.starts_with("blockparams.") { c.tv(key, &[("list", r.by.join(", ")), ("v", arg.to_string())]) } else { err.to_string() };
    let line = c.tv("blockparams.say.error", &[("why", why)]);
    c.print(&line);
    false
}

/// `num(v)`: the reference's six-decimal text for a point.
fn r6(v: f64) -> String {
    cc_cad::expr::format_number((v * 1e6).round() / 1e6)
}

/// Save the definition: the editor's copy while BEDIT is open, else the block itself (one undo step).
fn save(c: &Ctx, name: &str, bp: &BlockParams) {
    if let Some(be) = c.st().memo.block_edit.as_mut()
        && be.name == name
    {
        be.bp = Some(bp.clone());
        return;
    }
    let Some(mut blk) = c.doc().blocks.get(name).cloned() else { return };
    blk.bp = B::has_bp(Some(bp)).then(|| bp.clone());
    let _ = c.change("BPARAMS", |d| d.define_block(&blk).map(|_| ()));
}

/// The block a command works on: the one BEDIT has open, else a selected reference's, else a typed name.
async fn the_block(c: &Ctx) -> R<Option<(String, Option<u64>)>> {
    if let Some(be) = c.st().memo.block_edit.clone() {
        return Ok(Some((be.name, None)));
    }
    let selected: Option<(String, u64)> = {
        let d = c.doc();
        c.sh().host.borrow().selection().into_iter().find_map(|id| {
            let e = d.get(id)?;
            let Geo::Insert(i) = &e.geo else { return None };
            d.blocks.get(&i.block).filter(|b| B::takes_bp(b)).map(|_| (i.block.clone(), id))
        })
    };
    if let Some((name, id)) = selected {
        return Ok(Some((name, Some(id))));
    }
    let def = c.st().memo.last_block.clone();
    let name = ask(c, "blockparams.ask.block", def).await?;
    if name.is_empty() {
        return Ok(None);
    }
    Ok(Some((name, None)))
}

/// The reference's edit of a placed block, as an entity.
fn with_ref_bp(e: &Entity, bp: Option<RefBp>) -> Entity {
    let mut out = e.clone();
    if let Geo::Insert(i) = &mut out.geo {
        i.bp = bp;
    }
    out
}

fn reference_entity(c: &Ctx, id: u64) -> Option<Entity> {
    c.doc().get(id).cloned().filter(|e| matches!(e.geo, Geo::Insert(_)))
}

fn reference_bp(c: &Ctx, id: Option<u64>) -> Option<RefBp> {
    id.and_then(|i| reference_entity(c, i)).and_then(|e| match e.geo {
        Geo::Insert(i) => i.bp,
        _ => None,
    })
}

fn store_reference(c: &Ctx, id: u64, edit: &Edit<Option<RefBp>>) {
    let Some(e) = reference_entity(c, id) else { return };
    let e = with_ref_bp(&e, edit.value.clone().unwrap_or(None));
    let _ = c.change("BPARAMS", |d| d.update(id, e).map(|_| ()));
}

fn prompt_kind(k: &str) -> String {
    match k {
        "L" => "length",
        "A" => "angle",
        "C" => "count",
        "Y" => "yesno",
        _ => "number",
    }
    .to_string()
}

/// `BPARAMS` / `-BPARAMS`: the Parameters manager.
pub async fn bparams(c: Ctx, dialog: bool) -> R {
    let Some((name, ref_id)) = the_block(&c).await? else { return Ok(()) };
    let Some(blk) = c.doc().blocks.get(&name).cloned() else {
        c.print(&c.tv("blockparams.say.noblock", &[("name", name)]));
        return Ok(());
    };
    if !B::takes_bp(&blk) {
        c.print(&c.tv("blockparams.say.dyn", &[("name", name)]));
        return Ok(());
    }
    if dialog {
        let opened = c.sh().host.borrow_mut().block_params(&name, ref_id);
        if opened {
            return Ok(());
        }
    }
    let in_editor = c.st().memo.block_edit.as_ref().is_some_and(|b| b.name == name);
    let mut bp = if in_editor {
        c.st().memo.block_edit.as_ref().and_then(|b| b.bp.clone()).or_else(|| blk.bp.clone()).unwrap_or_default()
    } else {
        blk.bp.clone().unwrap_or_default()
    };
    let store = |c: &Ctx, bp: &BlockParams| {
        if in_editor {
            if let Some(be) = c.st().memo.block_edit.as_mut() {
                be.bp = Some(bp.clone());
            }
        } else {
            save(c, &name, bp);
        }
    };
    loop {
        let r = B::resolve_bp(&bp, reference_bp(&c, ref_id).as_ref());
        c.print(&c.tv("blockparams.say.head", &[("name", name.clone())]));
        for p in &bp.params {
            let value = r.value(&p.name).map_or_else(|| "?".to_string(), |v| cc_cad::expr::format_number((v * 1e6).round() / 1e6));
            c.print(&format!(
                "  {}",
                c.tv(
                    "blockparams.say.param",
                    &[
                        ("name", p.name.clone()),
                        ("expr", p.expr.clone()),
                        ("kind", c.t(&format!("blockparams.kind.{}", p.kind_str()))),
                        ("value", value),
                    ],
                )
            ));
        }
        for v in &bp.vis {
            c.print(&format!(
                "  {}",
                c.tv(
                    "blockparams.say.vis",
                    &[
                        ("name", v.name.clone()),
                        ("now", r.state(&v.name).unwrap_or("").to_string()),
                        ("list", v.states.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ")),
                        ("n", v.objects.len().to_string()),
                        ("expr", v.expr.clone().unwrap_or_else(|| "-".into())),
                    ],
                )
            ));
        }
        let options = vec![
            c.opt("P", "Parameter"),
            c.opt("V", "Visibility"),
            c.opt("S", "State"),
            c.opt("A", "Assign"),
            c.opt("R", "Reference"),
            c.opt("D", "Done"),
        ];
        let o = keyword(&c, "blockparams.ask.what", options, "D").await?;
        if o == "D" {
            break;
        }
        if o == "P" {
            let n = ask(&c, "blockparams.ask.pname", None).await?;
            if n.is_empty() {
                continue;
            }
            let have = bp.params.iter().find(|p| p.name == n).cloned();
            if have.is_some() {
                let opts = vec![c.opt("E", "Edit"), c.opt("X", "Remove")];
                if keyword(&c, "blockparams.ask.pdel", opts, "E").await? == "X" {
                    let r = B::remove_param(&mut bp, &n);
                    if say(&c, &r) {
                        store(&c, &bp);
                    }
                    continue;
                }
            }
            let expr = ask(&c, "blockparams.ask.pexpr", have.as_ref().map(|p| p.expr.clone())).await?;
            if expr.is_empty() {
                continue;
            }
            let opts = vec![c.opt("N", "Number"), c.opt("L", "Length"), c.opt("A", "Angle"), c.opt("C", "Count"), c.opt("Y", "Yes/no")];
            let kk = keyword(&c, "blockparams.ask.pkind", opts, "N").await?;
            let r = B::set_param(&mut bp, &n, &expr, Some(&prompt_kind(&kk)));
            if say(&c, &r) {
                store(&c, &bp);
            }
        } else if o == "V" {
            let n = ask(&c, "blockparams.ask.vname", None).await?;
            if n.is_empty() {
                continue;
            }
            if !bp.vis.iter().any(|v| v.name == n) {
                let r = B::add_vis(&mut bp, &n, "");
                if say(&c, &r) {
                    store(&c, &bp);
                }
                continue;
            }
            let opts = vec![c.opt("F", "Formula"), c.opt("R", "Rename"), c.opt("X", "Remove")];
            let w = keyword(&c, "blockparams.ask.vact", opts, "F").await?;
            let r = if w == "X" {
                B::remove_vis(&mut bp, &n)
            } else if w == "R" {
                let to = ask(&c, "blockparams.ask.vname", None).await?;
                B::rename_vis(&mut bp, &n, &to)
            } else {
                let cur = bp.vis.iter().find(|v| v.name == n).and_then(|v| v.expr.clone()).unwrap_or_default();
                let e = ask(&c, "blockparams.ask.vexpr", Some(cur)).await?;
                B::set_vis_expr(&mut bp, &n, &e)
            };
            if say(&c, &r) {
                store(&c, &bp);
            }
        } else if o == "S" {
            let vn = ask(&c, "blockparams.ask.vname", bp.vis.first().map(|v| v.name.clone())).await?;
            if !bp.vis.iter().any(|v| v.name == vn) {
                c.print(&c.tv("blockparams.say.novis", &[("name", vn)]));
                continue;
            }
            let opts = vec![c.opt("N", "New"), c.opt("R", "Rename"), c.opt("X", "Remove"), c.opt("W", "When")];
            let w = keyword(&c, "blockparams.ask.sact", opts, "N").await?;
            let sn = ask(&c, "blockparams.ask.sname", None).await?;
            if sn.is_empty() {
                continue;
            }
            let r = if w == "R" {
                let to = ask(&c, "blockparams.ask.sname", None).await?;
                B::rename_state(&mut bp, &vn, &sn, &to)
            } else if w == "X" {
                B::remove_state(&mut bp, &vn, &sn)
            } else if w == "W" {
                let t = ask(&c, "blockparams.ask.swhen", None).await?;
                if t.is_empty() {
                    B::set_state_when(&mut bp, &vn, &sn, None)
                } else {
                    match t.parse::<f64>().ok().filter(|v| v.is_finite()) {
                        Some(v) => B::set_state_when(&mut bp, &vn, &sn, Some(v)),
                        None => {
                            c.print(&c.t("blockparams.err.when"));
                            continue;
                        }
                    }
                }
            } else {
                let from =
                    bp.vis.iter().find(|v| v.name == vn).and_then(|v| v.def.clone().or_else(|| v.states.first().map(|s| s.name.clone())));
                B::add_state(&mut bp, &vn, &sn, StateFill::Copy, from.as_deref(), None)
            };
            if say(&c, &r) {
                store(&c, &bp);
            }
        } else if o == "A" {
            if !in_editor {
                c.print(&c.t("blockparams.say.neededitor"));
                continue;
            }
            let vn = ask(&c, "blockparams.ask.vname", bp.vis.first().map(|v| v.name.clone())).await?;
            let sn = ask(&c, "blockparams.ask.sname", None).await?;
            let opts = vec![c.opt("S", "Show"), c.opt("H", "Hide"), c.opt("F", "Free")];
            let how = keyword(&c, "blockparams.ask.ashow", opts, "S").await?;
            let ids = c.select(Some(c.t("blockparams.ask.select")), false).await?;
            if ids.is_empty() {
                continue;
            }
            let id_list: Vec<u64> = ids.0.clone();
            let mut next = {
                let d = c.doc();
                let space = c.st().memo.block_edit.as_ref().map(|b| b.space);
                space.map_or(0, |s| B::next_key(&d.space_entities(s).cloned().collect::<Vec<_>>(), Some(&bp)))
            };
            let mut keys: Vec<i64> = Vec::new();
            for id in &id_list {
                let Some(mut e) = c.doc().get(*id).cloned() else { continue };
                let mut key = B::bpk(&e);
                if key.is_none() {
                    key = Some(next);
                    next = next.saturating_add(1);
                    e.extra.insert("bpk".into(), Value::from(next.saturating_sub(1)));
                    if let Some(space) = c.st().memo.block_edit.as_ref().map(|b| b.space) {
                        let _ = c.change("BPARAMS", |d| d.update_in(*id, e.clone(), space).map(|_| ()));
                    }
                }
                if let Some(k) = key {
                    keys.push(k);
                }
            }
            let r =
                if how == "F" { B::release_objects(&mut bp, &vn, &keys) } else { B::assign_objects(&mut bp, &vn, &sn, &keys, how != "H") };
            if say(&c, &r) {
                c.print(&c.tv("blockparams.say.assigned", &[("n", keys.len().to_string()), ("vis", vn), ("state", sn)]));
                store(&c, &bp);
            }
        } else if o == "R" {
            let Some(id) = ref_id else {
                c.print(&c.t("blockparams.say.needref"));
                continue;
            };
            let what = ask(&c, "blockparams.ask.rname", None).await?;
            let r = if bp.params.iter().any(|p| p.name == what) {
                let cur = B::ref_value_text(&bp, reference_bp(&c, ref_id).as_ref(), &what).to_string();
                let e = ask(&c, "blockparams.ask.pexpr", Some(cur)).await?;
                B::ref_set_value(reference_bp(&c, ref_id).as_ref(), &bp, &what, &e)
            } else if bp.vis.iter().any(|v| v.name == what) {
                let e = ask(&c, "blockparams.ask.sname", None).await?;
                B::ref_set_state(reference_bp(&c, ref_id).as_ref(), &bp, &what, &e)
            } else {
                c.print(&c.tv("blockparams.say.novis", &[("name", what)]));
                continue;
            };
            if say(&c, &r) {
                store_reference(&c, id, &r);
            }
        }
    }
    Ok(())
}

/// `BPARAMS` (BPM, BLOCKPARAMS): the manager dialog where the window has one, else the prompts.
pub async fn bparams_cmd(c: Ctx) -> R {
    bparams(c, true).await
}
/// `-BPARAMS`: the prompts, always.
pub async fn bparams_line(c: Ctx) -> R {
    bparams(c, false).await
}

// ------------------------------------------------------------------------------------------------------------ PBLOCK

/// The reference's "select some block objects" for an action; returns their keys (in the editor only).
async fn act_keys(c: &Ctx, bp: &BlockParams, in_editor: bool) -> R<Option<Vec<i64>>> {
    if !in_editor {
        return Ok(None);
    }
    let ids = c.select(Some(c.t("pb.ask.objects")), false).await?;
    if ids.is_empty() {
        return Ok(None);
    }
    let id_list: Vec<u64> = ids.0.clone();
    let mut next = {
        let d = c.doc();
        let space = c.st().memo.block_edit.as_ref().map(|b| b.space);
        space.map_or(0, |s| B::next_key(&d.space_entities(s).cloned().collect::<Vec<_>>(), Some(bp)))
    };
    let mut keys: Vec<i64> = Vec::new();
    for id in &id_list {
        let Some(mut e) = c.doc().get(*id).cloned() else { continue };
        let mut key = B::bpk(&e);
        if key.is_none() {
            key = Some(next);
            next = next.saturating_add(1);
            e.extra.insert("bpk".into(), Value::from(next.saturating_sub(1)));
            if let Some(space) = c.st().memo.block_edit.as_ref().map(|b| b.space) {
                let _ = c.change("PBLOCK", |d| d.update_in(*id, e.clone(), space).map(|_| ()));
            }
        }
        if let Some(k) = key {
            keys.push(k);
        }
    }
    Ok((!keys.is_empty()).then_some(keys))
}

fn pt_opt(r: &Reply, inv: Option<&M>) -> Option<P2> {
    r.point().map(|p| inv.map_or(p, |m| m_apply(m, p)))
}

/// A clone of the block's bp with `keys` (when some objects were picked for the action).
fn with_keys(v: Value, keys: Option<&Vec<i64>>) -> Value {
    let mut o = v;
    if let (Some(o), Some(k)) = (o.as_object_mut(), keys) {
        o.insert("keys".into(), Value::Array(k.iter().map(|k| Value::from(*k)).collect()));
    }
    o
}

/// `PBLOCK` (PARAMBLOCK, PBK): what a block's parameters do.
pub async fn pblock(c: Ctx) -> R {
    let Some((name, ref_id)) = the_block(&c).await? else { return Ok(()) };
    let Some(blk) = c.doc().blocks.get(&name).cloned() else {
        c.print(&c.tv("blockparams.say.noblock", &[("name", name)]));
        return Ok(());
    };
    if !B::takes_bp(&blk) {
        c.print(&c.tv("blockparams.say.dyn", &[("name", name)]));
        return Ok(());
    }
    let in_editor = c.st().memo.block_edit.as_ref().is_some_and(|b| b.name == name);
    let mut bp = if in_editor {
        c.st().memo.block_edit.as_ref().and_then(|b| b.bp.clone()).or_else(|| blk.bp.clone()).unwrap_or_default()
    } else {
        blk.bp.clone().unwrap_or_default()
    };
    // points are picked in the block's own coordinates: the editor's already are; on a reference the point goes back
    // through its place, turn and scale
    let inv: Option<M> = if !in_editor {
        ref_id
            .and_then(|id| reference_entity(&c, id))
            .and_then(|e| match &e.geo {
                Geo::Insert(i) => Some(insert_matrix(i, &blk)),
                _ => None,
            })
            .and_then(|m| m_inverse(&m))
    } else {
        None
    };
    if !in_editor && ref_id.is_none() {
        c.print(&c.t("pb.say.blockcoords"));
    }
    let store = |c: &Ctx, bp: &BlockParams| {
        if in_editor {
            if let Some(be) = c.st().memo.block_edit.as_mut() {
                be.bp = Some(bp.clone());
            }
        } else {
            save(c, &name, bp);
        }
    };
    async fn pick_pt(c: &Ctx, key: &'static str, inv: Option<M>) -> R<Option<P2>> {
        let r = c.point(c.t(key), Opts::default()).await?;
        Ok(pt_opt(&r, inv.as_ref()))
    }
    loop {
        c.print(&c.tv(
            "pb.say.head",
            &[
                ("name", name.clone()),
                (
                    "params",
                    if bp.params.is_empty() { "-".into() } else { bp.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(", ") },
                ),
            ],
        ));
        for (i, a) in bp.acts.iter().enumerate() {
            c.print(&format!(
                "  {}",
                c.tv("pb.say.act", &[("i", (i.saturating_add(1)).to_string()), ("what", B::describe_dyn("acts", Some(a), None, None))])
            ));
        }
        for (i, g) in bp.grips.iter().enumerate() {
            c.print(&format!(
                "  {}",
                c.tv("pb.say.grip", &[("i", (i.saturating_add(1)).to_string()), ("what", B::describe_dyn("grips", None, Some(g), None))])
            ));
        }
        for t in &bp.tables {
            c.print(&format!("  {}", c.tv("pb.say.table", &[("what", B::describe_dyn("tables", None, None, Some(t)))])));
        }
        if bp.params.is_empty() {
            c.print(&c.t("pb.say.noparams"));
            return Ok(());
        }
        let options = vec![
            c.opt("S", &c.t("pb.opt.stretch")),
            c.opt("M", &c.t("pb.opt.move")),
            c.opt("R", "Rotate"),
            c.opt("C", "sCale"),
            c.opt("I", &c.t("pb.opt.mirror")),
            c.opt("A", "Array"),
            c.opt("P", "Polar"),
            c.opt("G", &c.t("pb.opt.grip")),
            c.opt("T", "Table"),
            c.opt("V", &c.t("pb.opt.values")),
            c.opt("X", "remove"),
            c.opt("D", "Done"),
        ];
        let o = keyword(&c, "pb.ask.what", options, "D").await?;
        if o == "D" {
            break;
        }
        let keys = act_keys(&c, &bp, in_editor).await?;
        let mut r: Option<Edit<()>> = None;
        if o == "S" {
            let Some(a) = pick_pt(&c, "pb.ask.frame1", inv).await? else { continue };
            let Some(b) = pick_pt(&c, "pb.ask.frame2", inv).await? else { continue };
            let dx = ask(&c, "pb.ask.dx", Some("0".into())).await?;
            let dy = ask(&c, "pb.ask.dy", Some("0".into())).await?;
            let act = with_keys(
                json!({ "t": "stretch", "x0": r6(a.x), "y0": r6(a.y), "x1": r6(b.x), "y1": r6(b.y), "dx": dx, "dy": dy }),
                keys.as_ref(),
            );
            r = Some(B::add_act(&mut bp, act));
        } else if o == "M" {
            let dx = ask(&c, "pb.ask.dx", Some("0".into())).await?;
            let dy = ask(&c, "pb.ask.dy", Some("0".into())).await?;
            r = Some(B::add_act(&mut bp, with_keys(json!({ "t": "move", "dx": dx, "dy": dy }), keys.as_ref())));
        } else if o == "R" || o == "C" {
            let Some(p) = pick_pt(&c, "pb.ask.centre", inv).await? else { continue };
            let act = if o == "R" {
                let a = ask(&c, "pb.ask.angle", None).await?;
                json!({ "t": "rotate", "a": a, "cx": r6(p.x), "cy": r6(p.y) })
            } else {
                let s = ask(&c, "pb.ask.factor", None).await?;
                json!({ "t": "scale", "s": s, "cx": r6(p.x), "cy": r6(p.y) })
            };
            r = Some(B::add_act(&mut bp, with_keys(act, keys.as_ref())));
        } else if o == "I" {
            let Some(a) = pick_pt(&c, "pb.ask.mirror1", inv).await? else { continue };
            let Some(b) = pick_pt(&c, "pb.ask.mirror2", inv).await? else { continue };
            let when = ask(&c, "pb.ask.when", None).await?;
            let mut act = json!({ "t": "mirror", "x0": r6(a.x), "y0": r6(a.y), "x1": r6(b.x), "y1": r6(b.y) });
            if !when.is_empty()
                && let Some(o) = act.as_object_mut()
            {
                o.insert("when".into(), Value::String(when));
            }
            r = Some(B::add_act(&mut bp, with_keys(act, keys.as_ref())));
        } else if o == "A" {
            let n = ask(&c, "pb.ask.count", None).await?;
            let dx = ask(&c, "pb.ask.dx", Some("0".into())).await?;
            let dy = ask(&c, "pb.ask.dy", Some("0".into())).await?;
            r = Some(B::add_act(&mut bp, with_keys(json!({ "t": "array", "n": n, "dx": dx, "dy": dy }), keys.as_ref())));
        } else if o == "P" {
            let Some(p) = pick_pt(&c, "pb.ask.centre", inv).await? else { continue };
            let n = ask(&c, "pb.ask.count", None).await?;
            let step = ask(&c, "pb.ask.step", Some(format!("360 / ({n})"))).await?;
            r = Some(B::add_act(
                &mut bp,
                with_keys(json!({ "t": "polar", "n": n, "cx": r6(p.x), "cy": r6(p.y), "a": step }), keys.as_ref()),
            ));
        } else if o == "G" {
            let opts = vec![c.opt("L", "Linear"), c.opt("A", "Angle"), c.opt("F", &c.t("pb.opt.flip")), c.opt("S", "liSt")];
            let gt = keyword(&c, "pb.ask.griptype", opts, "L").await?;
            let gt = match gt.as_str() {
                "A" => "angle",
                "F" => "flip",
                "S" => "list",
                _ => "linear",
            };
            let what = if gt == "list" { ask(&c, "pb.ask.listof", None).await? } else { ask(&c, "blockparams.ask.pname", None).await? };
            if what.is_empty() {
                continue;
            }
            let mut g = json!({ "t": gt });
            let is_table = bp.tables.iter().any(|t| t.name == what);
            let is_vis = bp.vis.iter().any(|v| v.name == what);
            if let Some(o) = g.as_object_mut() {
                if gt == "list" && is_table {
                    o.insert("table".into(), Value::String(what.clone()));
                } else if gt == "list" && is_vis {
                    o.insert("vis".into(), Value::String(what.clone()));
                } else {
                    o.insert("param".into(), Value::String(what.clone()));
                }
            }
            if gt == "linear" {
                let opts = vec![c.opt("R", "Right"), c.opt("L", "Left"), c.opt("U", &c.t("pb.opt.up")), c.opt("D", &c.t("pb.opt.down"))];
                let dir = keyword(&c, "pb.ask.dir", opts, "R").await?;
                let (ax, ay) = match dir.as_str() {
                    "L" => (-1.0, 0.0),
                    "U" => (0.0, 1.0),
                    "D" => (0.0, -1.0),
                    _ => (1.0, 0.0),
                };
                let m = ask(&c, "pb.ask.mult", Some("1".into())).await?;
                if let Some(o) = g.as_object_mut() {
                    o.insert("ax".into(), json!(ax));
                    o.insert("ay".into(), json!(ay));
                    if !m.is_empty() && m != "1" {
                        o.insert(
                            "m".into(),
                            match cc_cad::expr::literal(&m) {
                                Some(v) => Value::from(v),
                                None => Value::String(m),
                            },
                        );
                    }
                }
            }
            let opts = vec![c.opt("P", "Pick"), c.opt("T", &c.t("pb.opt.type"))];
            let how = keyword(&c, "pb.ask.gwhere", opts, "P").await?;
            if how != "T" {
                let Some(p) = pick_pt(&c, "pb.ask.gpoint", inv).await? else { continue };
                let now = if gt == "list" { None } else { B::resolve_bp(&bp, None).value(&what) };
                let mult = g.get("m").and_then(Value::as_f64);
                let follow = |v: f64, a: f64| -> String {
                    match (gt, now, mult) {
                        ("linear", Some(now), Some(mult)) if mult != 0.0 => {
                            format!("{} + ({} - {}) * {}", r6(v), what, r6(now), r6(a / mult))
                        }
                        _ => r6(v),
                    }
                };
                let (ax, ay) = (g.get("ax").and_then(Value::as_f64).unwrap_or(1.0), g.get("ay").and_then(Value::as_f64).unwrap_or(0.0));
                if let Some(o) = g.as_object_mut() {
                    o.insert("x".into(), Value::String(follow(p.x, ax)));
                    o.insert("y".into(), Value::String(follow(p.y, ay)));
                }
            } else {
                let gx = ask(&c, "pb.ask.gx", Some("0".into())).await?;
                let gy = ask(&c, "pb.ask.gy", Some("0".into())).await?;
                if let Some(o) = g.as_object_mut() {
                    o.insert("x".into(), Value::String(gx));
                    o.insert("y".into(), Value::String(gy));
                }
            }
            if gt == "angle" {
                let Some(p) = pick_pt(&c, "pb.ask.centre", inv).await? else { continue };
                if let Some(o) = g.as_object_mut() {
                    o.insert("cx".into(), Value::String(r6(p.x)));
                    o.insert("cy".into(), Value::String(r6(p.y)));
                }
            }
            r = Some(B::add_grip(&mut bp, g));
        } else if o == "T" {
            let tn = ask(&c, "pb.ask.tname", None).await?;
            if tn.is_empty() {
                continue;
            }
            let cols: Vec<String> =
                ask(&c, "pb.ask.tcols", None).await?.split([',', ' ', '\t']).filter(|s| !s.is_empty()).map(str::to_string).collect();
            let mut rows: Vec<Value> = Vec::new();
            loop {
                let line = ask(&c, "pb.ask.trow", None).await?;
                if line.is_empty() {
                    break;
                }
                let Some((rn, vals)) = line.split_once('=') else {
                    c.print(&c.t("pb.say.trow"));
                    continue;
                };
                let vals: Vec<Value> = vals.split([',', ';']).map(|v| Value::String(cc_cad::js::trim(v).to_string())).collect();
                rows.push(json!({ "name": cc_cad::js::trim(rn), "vals": vals }));
            }
            r = Some(B::set_table(&mut bp, json!({ "name": tn, "cols": cols, "rows": rows })));
        } else if o == "V" {
            let pn = ask(&c, "blockparams.ask.pname", None).await?;
            let Some(p) = bp.params.iter().find(|p| p.name == pn) else {
                c.print(&c.t("blockparams.err.noparam"));
                continue;
            };
            let input = ask(&c, "pb.ask.values", Some(B::value_set_input(p))).await?;
            match B::parse_value_set(&input) {
                Ok(set) => r = Some(B::set_value_set(&mut bp, &pn, &set)),
                Err(()) => {
                    c.print(&c.t("pb.say.values"));
                    continue;
                }
            }
        } else if o == "X" {
            let opts = vec![c.opt("A", &c.t("pb.opt.action")), c.opt("G", &c.t("pb.opt.grip")), c.opt("T", "Table")];
            let which = keyword(&c, "pb.ask.remove", opts, "A").await?;
            if which == "T" {
                let id = ask(&c, "pb.ask.tname", None).await?;
                r = Some(B::remove_table(&mut bp, &id));
            } else {
                let id = ask(&c, "pb.ask.number", None).await?;
                match id.trim().parse::<usize>() {
                    Ok(n) => {
                        let at = n.saturating_sub(1);
                        r = Some(if which == "G" { B::remove_grip(&mut bp, at) } else { B::remove_act(&mut bp, at) });
                    }
                    Err(_) => {
                        c.print(&c.t("blockparams.err.dyn"));
                        continue;
                    }
                }
            }
        }
        if let Some(r) = r
            && say(&c, &r)
        {
            store(&c, &bp);
            c.print(&c.t("pb.say.done"));
        }
    }
    // a PBLOCK that only picks grips on a reference edits the reference, not the definition
    let _ = ref_id;
    Ok(())
}
