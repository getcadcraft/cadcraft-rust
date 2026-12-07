//! dims-ors-cmd.js DIMSPACE / DIMJOGGED / DIMBREAK (CadCraft 0.12.1, 1.0 ORS.6). The models are
//! [`cc_cad_geom::dimspace`], [`cc_cad_geom::dimjog`] and [`cc_cad_geom::dimbreak`]; this module is the command line,
//! with the reference's prompts:
//!
//! ```text
//! DIMJOGGED (DJO)   Select arc or circle; Specify center location override; Specify jog location
//!                   → "Dimension text = R…", remembered as the last dimension
//! DIMBREAK          Select dimensions; Break where other objects cross [Auto/Manual/Remove]
//!      Auto         every visible object crossing the selected dimensions' lines makes a gap
//!      Manual       Specify first break point; Specify second break point (one dimension at a time)
//!      Remove       take the gaps (and an imported block) off
//! DIMSPACE          Select base dimension (linear, aligned, angular or arc length); Select dimensions to space;
//!                   Enter spacing value or Auto (automatic when nothing is typed)
//! ```
//!
//! The reference's `isDim` requires a kind, so a kind-less dimension a file brought is not offered.

use std::rc::Rc;

use cc_cad::entity::{Entity, Geo};
use cc_cad::js;
use cc_cad_geom::dimbreak as brk;
use cc_cad_geom::dimjog;
use cc_cad_geom::dimspace::{self, Spacing};
use cc_cad_geom::geom::{angle_of, polar};

use crate::cmd::dim::{dim_ent, said};
use crate::engine::{Ctx, Opts, R, Reply};
use crate::input::Def;

/// `answer(r)`: the text a prompt gave (`{ option }`, a typed string or a number).
fn answer(r: &Reply) -> String {
    match r {
        Reply::Opt(s) | Reply::Str(s) => s.clone(),
        Reply::Num(n) => js::num_to_string(*n),
        _ => String::new(),
    }
}

/// `/^a(uto)?$/i`, on the trimmed answer.
fn is_auto(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l == "a" || l == "auto"
}

fn dim_kind(e: &Entity) -> &str {
    if let Geo::Dim(d) = &e.geo { d.kind() } else { "" }
}

/// The spaces the plan moves, each with its new `loc`; one undo step.
pub async fn dimspace(c: Ctx) -> R {
    c.set_selection(&[]);
    let base = loop {
        let r = c.entity(c.t("dimx.space.base"), Opts::default()).await?;
        let Reply::Pick { id, .. } = r else { return Ok(()) };
        let Some(e) = c.doc().get(id).cloned() else { continue };
        if matches!(dim_kind(&e), "linear" | "aligned" | "angular" | "arc") {
            break e;
        }
        c.print(&c.t("dimx.space.only"));
    };
    let dims = crate::cmd::dimassoc::pick_dims(&c, c.t("dimx.space.select")).await?;
    if dims.is_empty() {
        c.print(&c.t("dimx.need.dims"));
        return Ok(());
    }
    let r = c.string(c.t("dimx.space.value"), Opts { default: Some(Def::Str("Auto".into())), ..Opts::default() }).await?;
    let s = answer(&r);
    let spacing = if s.is_empty() || is_auto(&s) { Spacing::Auto } else { Spacing::Value(js::str_to_number(&s)) };
    let entities: Vec<Entity> = dims.iter().filter_map(|id| c.doc().get(*id).cloned()).collect();
    let Some(plan) = dimspace::plan_dim_space(&base, &entities, spacing) else {
        c.print(&c.t("dimx.space.bad"));
        return Ok(());
    };
    if plan.is_empty() {
        c.print(&c.t("dimx.space.none"));
        return Ok(());
    }
    c.change("DIMSPACE", |doc| {
        for m in &plan {
            let Some(e) = doc.get(m.id).cloned() else { continue };
            let mut o = e;
            if let Geo::Dim(d) = &mut o.geo {
                d.loc = Some(m.loc);
                d.block = None;
            }
            doc.update(m.id, o)?;
        }
        Ok(())
    })?;
    c.set_selection(&[]);
    c.print(&c.tv("dimx.space.done", &[("n", plan.len().to_string())]));
    Ok(())
}

/// A jogged radius: the curve under the pick, the shown centre, where the jog sits; one undo step.
pub async fn dimjogged(c: Ctx) -> R {
    let (e, at, blocks) = loop {
        let r = c.entity(c.t("dimx.jog.pick"), Opts::default()).await?;
        let Reply::Pick { id, at, .. } = r else { return Ok(()) };
        let Some(e) = c.doc().get(id).cloned() else { continue };
        let blocks = c.doc().blocks.clone();
        if dimjog::curve_under(&e, at, Some(&blocks)).is_some() {
            break (e, at, blocks);
        }
        c.print(&c.t("dimx.jog.only"));
    };
    let Some(k) = dimjog::curve_under(&e, at, Some(&blocks)) else { return Ok(()) };
    let start = polar(k.c, angle_of(k.c, at), k.r);
    let r = c.point(c.t("dimx.jog.override"), Opts { base: Some(start), ..Opts::default() }).await?;
    if r.option().is_some() {
        return Ok(());
    }
    let Some(over) = r.point() else { return Ok(()) };
    {
        let (cc, ee, bb) = (c.clone(), e.clone(), blocks.clone());
        c.preview(Some(Rc::new(move |_, cur| {
            dimjog::jogged_dim_of(&ee, at, over, cur, Some(&bb)).map(|d| vec![dim_ent(&cc, d)]).unwrap_or_default()
        })));
    }
    let r = c.point(c.t("dimx.jog.loc"), Opts::default()).await?;
    c.preview(None);
    if r.option().is_some() {
        return Ok(());
    }
    let Some(jog) = r.point() else { return Ok(()) };
    let Some(d) = dimjog::jogged_dim_of(&e, at, over, jog, Some(&blocks)) else { return Ok(()) };
    let ent = dim_ent(&c, d);
    let made = c.change("DIMJOGGED", |doc| doc.add(ent))?;
    said(&c, &made);
    Ok(())
}

/// Gaps in the selected dimensions' lines: where other objects cross (Auto), between two points (Manual), or removed.
pub async fn dimbreak(c: Ctx) -> R {
    let dims = crate::cmd::dimassoc::pick_dims(&c, c.t("dimx.break.select")).await?;
    if dims.is_empty() {
        c.print(&c.t("dimx.need.dims"));
        return Ok(());
    }
    let options = vec![c.opt("A", "Auto"), c.opt("M", "Manual"), c.opt("R", "Remove")];
    let r = c.keyword(c.t("dimx.break.mode"), Opts { options, default: Some(Def::Str("A".into())), ..Opts::default() }).await?;
    let mode = answer(&r);
    match mode.as_str() {
        "R" => {
            let had: Vec<u64> = dims
                .iter()
                .copied()
                .filter(|id| c.doc().get(*id).is_some_and(|e| e.extra.get("brk").is_some_and(|v| js::truthy(Some(v)))))
                .collect();
            if !had.is_empty() {
                c.change("DIMBREAK", |doc| {
                    for id in &had {
                        let Some(e) = doc.get(*id).cloned() else { continue };
                        doc.update(*id, brk::without_breaks(&e))?;
                    }
                    Ok(())
                })?;
            }
            c.print(&c.tv("dimx.break.removed", &[("n", had.len().to_string())]));
        }
        "M" => {
            if dims.len() != 1 {
                c.print(&c.t("dimx.break.manual.one"));
                return Ok(());
            }
            let Some(id) = dims.first().copied() else { return Ok(()) };
            let a = c.point(c.t("dimx.break.first"), Opts::default()).await?;
            if a.option().is_some() {
                return Ok(());
            }
            let Some(a) = a.point() else { return Ok(()) };
            let b = c.point(c.t("dimx.break.second"), Opts { base: Some(a), ..Opts::default() }).await?;
            if b.option().is_some() {
                return Ok(());
            }
            let Some(b) = b.point() else { return Ok(()) };
            let Some(e) = c.doc().get(id).cloned() else { return Ok(()) };
            let Some(cut) = brk::manual_cut(&e, a, b) else {
                c.print(&c.t("dimx.break.manual.none"));
                return Ok(());
            };
            c.change("DIMBREAK", |doc| {
                doc.update(id, brk::with_breaks(&e, &[cut], false))?;
                Ok(())
            })?;
            c.print(&c.tv("dimx.break.done", &[("n", "1".into()), ("d", "1".into())]));
        }
        _ => {
            let others: Vec<Entity> = {
                let d = c.doc();
                d.entities().filter(|e| d.visible(e)).cloned().collect()
            };
            let blocks = c.doc().blocks.clone();
            let mut n = 0usize;
            c.change("DIMBREAK", |doc| {
                for id in &dims {
                    let Some(e) = doc.get(*id).cloned() else { continue };
                    let cuts = brk::break_cuts(&e, &others, Some(&blocks));
                    n = n.saturating_add(cuts.len());
                    doc.update(*id, brk::with_breaks(&e, &cuts, true))?;
                }
                Ok(())
            })?;
            let vars = [("n", n.to_string()), ("d", dims.len().to_string())];
            c.print(&c.tv("dimx.break.done", &vars));
        }
    }
    c.set_selection(&[]);
    Ok(())
}
