//! DIMREASSOCIATE / DIMDISASSOCIATE (`dims-ors-cmd.js`, CadCraft 0.12.1, 1.0 ORS.6): tie a dimension's points to the
//! objects they measure, or free them. The record and its rules are [`cc_cad::dimassoc`]; this module is the command
//! line, with the reference's prompts:
//!
//! ```text
//! DIMREASSOCIATE (DRE)   Select dimensions
//!      linear/aligned/angular: Specify first extension line origin on an object (Enter keeps it)
//!                              Specify second extension line origin on an object (Enter keeps it)
//!                              Specify the vertex on an object (Enter keeps it)     (angular)
//!      radius/diameter/…:      Select arc or circle (Enter skips this dimension)
//! DIMDISASSOCIATE (DDA)  Select dimensions
//! ```
//!
//! The points go to the features at once (the reference's `reassociate`), so a point picked near a line's middle lands
//! on the middle, and the dimension then follows that object.

use cc_cad::dimassoc as model;
use cc_cad::dimassoc::PointPick;
use cc_cad::entity::Geo;

use crate::engine::{Ctx, Opts, R, Reply};

/// The dimensions among the selected (or asked-for) objects that can be edited (`pickDims`).
pub(crate) async fn pick_dims(c: &Ctx, prompt: String) -> R<Vec<u64>> {
    let ids = c.select(Some(prompt), false).await?;
    let d = c.doc();
    let mut out = Vec::new();
    for id in ids.0.iter().copied() {
        let Some(e) = d.get(id) else { continue };
        // `isDim`: a dimension with a kind; the reference does not offer a kind-less one to these commands
        if matches!(&e.geo, Geo::Dim(dm) if !dm.kind().is_empty()) && d.editable(e) {
            out.push(id);
        }
    }
    Ok(out)
}

/// `{ p1|p2|c: { id, g } }` for the points whose prompt was answered.
fn point_pick(key: &str, id: u64, g: String) -> PointPick {
    PointPick { key: key.to_string(), id, g }
}

pub async fn dimreassociate(c: Ctx) -> R {
    let dims = pick_dims(&c, c.t("dimx.assoc.select")).await?;
    if dims.is_empty() {
        c.print(&c.t("dimx.need.dims"));
        return Ok(());
    }
    c.set_selection(&[]);
    let mut tied = 0usize;
    for id in dims {
        let Some(d0) = c.doc().get(id).cloned() else { continue };
        let Some(dd) = (if let Geo::Dim(d) = &d0.geo { Some(d.clone()) } else { None }) else { continue };
        let radial = matches!(dd.kind(), "radius" | "diameter" | "jogged" | "arc");
        if radial {
            let r = c.entity(c.t("dimx.assoc.curve"), Opts { none: true, ..Opts::default() }).await?;
            let Reply::Pick { id: host, .. } = r else { continue };
            let host_ok = c.doc().get(host).is_some_and(|h| matches!(h.geo, Geo::Circle(_) | Geo::Arc(_)));
            if !host_ok {
                c.print(&c.t("dimx.assoc.curve.only"));
                continue;
            }
            let r = c.change("DIMREASSOCIATE", |doc| Ok(model::reassociate(doc, id, &model::Picks::Object(host))))?;
            if r.ok {
                tied = tied.saturating_add(r.links);
            }
            continue;
        }
        let mut picks: Vec<PointPick> = Vec::new();
        for key in ["p1", "p2", "c"] {
            let Some(base) = dd.point(key) else { continue };
            if key == "c" && dd.kind() == "ordinate" {
                continue;
            }
            let r = c.point(c.t(&format!("dimx.assoc.{key}")), Opts { none: true, base: Some(base), ..Opts::default() }).await?;
            if r.option().is_some() {
                continue;
            }
            let Some(p) = r.point() else { continue }; // Enter keeps this point as it is
            let Some((host, g)) = model::host_at(&c.doc(), p, Some(id)) else {
                c.print(&c.t("dimx.assoc.nohost"));
                continue;
            };
            picks.push(point_pick(key, host, g));
        }
        if picks.is_empty() {
            continue;
        }
        let r = c.change("DIMREASSOCIATE", |doc| Ok(model::reassociate(doc, id, &model::Picks::Points(picks))))?;
        if r.ok {
            tied = tied.saturating_add(r.links);
        }
    }
    c.print(&c.tv("dimx.assoc.done", &[("n", tied.to_string())]));
    Ok(())
}

pub async fn dimdisassociate(c: Ctx) -> R {
    let dims = pick_dims(&c, c.t("dimx.assoc.select")).await?;
    if dims.is_empty() {
        c.print(&c.t("dimx.need.dims"));
        return Ok(());
    }
    let had: Vec<u64> = {
        let d = c.doc();
        dims.iter().copied().filter(|id| d.get(*id).is_some_and(|e| model::link_count(e) > 0)).collect()
    };
    if !had.is_empty() {
        c.change("DIMDISASSOCIATE", |doc| Ok(model::disassociate(doc, &had)))?;
    }
    c.set_selection(&[]);
    let vars = [("n", had.len().to_string()), ("skipped", dims.len().saturating_sub(had.len()).to_string())];
    c.print(&c.tv("dimx.assoc.freed", &vars));
    Ok(())
}
