//! dims-assoc.js (CadCraft 0.12.1, 1.0 ORS.6): dimensions tied to the objects they measure, and what happens when those
//! objects move or are erased.
//!
//! The record is the reference's, field for field. An object that a dimension is tied to carries a token in its extended
//! data under [`DSRC`] (like a hatch's boundary, `hatch-assoc.js`):
//!
//! ```text
//! e.xd.CADCRAFT_DSRC = [[1000, "d…"]]                       the object's token
//! dim.assoc = { p1|p2|c: { t: token, g: "p1"|"p2"|"m"|… },  one link per defining point
//!               o: { t: token } }                           a radial dimension tied to its whole curve
//! ```
//!
//! The dimension lists the token and the named feature (`g`) of the object it is tied to, so the tie survives DWG and
//! DXF, where object ids do not. An object offers the features [`features`] gives: a line's ends and middle, a polyline
//! corner, an arc's centre, ends and middle, a circle's centre, a point/insert/text's point. [`feature_point`] gives the
//! point of one such feature, [`host_at`] the feature at a snapped point.
//!
//! The update rules are the reference's, in the same order and with the same tests:
//!
//! * the object moves or is reshaped → the dimension's tied points follow in the same undo step, and the dimension
//!   measures again;
//! * the dimension's tied point is moved on its own in the same step → that tie ends (the dimension stays where it was
//!   put);
//! * the object is erased → the tie ends;
//! * a copy of the object gets a token of its own, and a copy of the dimension is tied to the copy at its point;
//! * when every tie moved the same way, the dimension line (or an ordinate's leader end) comes along;
//! * a corner/T on a plan wall is a feature of the wall's centre line — plan2d's walls are not part of this port, so an
//!   insert offers only its point (see `docs/gaps.md`).
//!
//! [`reassociate`] (DIMREASSOCIATE) and [`disassociate`] (DIMDISASSOCIATE) are the one-change operations the commands
//! are thin over. [`install`] turns the update on for the drawing: `Doc::change` then runs [`sync_map`] before it records
//! the step, so a tie follows in the same undo step as the move, exactly as `installDimAssoc(Doc)` does in the app.
//!
//! What a file carries is hostile input: only the four link keys, a token of 1 to 40 `[A-Za-z0-9_-]` characters and a
//! feature name of the reference's shape are read, at most four links, so a drawing cannot make the port hold an
//! unbounded record. The reference's own file cleaning (`dims-file.js`) is the file side's; these caps are the port's,
//! marked where they differ.

use core::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::string::{String, ToString};
use std::vec::Vec;

use cc_geom::P2;
use serde_json::{Map, Value};

use crate::doc::{Doc, DocError, MODEL, SpaceId};
use crate::entity::{Entity, Geo, Obj};
use crate::js;

/// Where an object keeps its dimension token (`e.xd.CADCRAFT_DSRC`).
pub const DSRC: &str = "CADCRAFT_DSRC";
/// The four keys a dimension's `assoc` record may have, in the reference's reading order (`dims-file.js`).
pub const LINK_KEYS: [&str; 4] = ["p1", "p2", "c", "o"];
/// A token: 1 to 40 `[A-Za-z0-9_-]` characters (`dims-file.js` `TOKEN`).
pub const TOKEN_MAX: usize = 40;
/// The largest fraction a wall centre-line feature `wt…` names (`dims-assoc.js` `PARTS`).
const PARTS: f64 = 1e15;

/// Is a character allowed in a token?
fn token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// A file's token, or a generated one, kept to what the reference writes and the file side reads.
pub fn clean_token(s: &str) -> Option<String> {
    let n = s.chars().count();
    if n == 0 || n > TOKEN_MAX || !s.chars().all(token_char) {
        return None;
    }
    Some(s.to_string())
}

/// `^([a-z]{1,3}\d{0,6}|wt\d{1,15})$` — the feature names `dims-file.js` accepts back.
fn clean_feature(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    if bytes.starts_with(b"wt") {
        let rest = bytes.get(2..)?;
        if !rest.is_empty() && rest.len() <= 15 && rest.iter().all(u8::is_ascii_digit) {
            return Some(s.to_string());
        }
    }
    let mut letters = 0usize;
    let mut digits = 0usize;
    for b in bytes {
        if b.is_ascii_lowercase() {
            if digits > 0 {
                return None;
            }
            letters = letters.saturating_add(1);
            if letters > 3 {
                return None;
            }
        } else if b.is_ascii_digit() {
            digits = digits.saturating_add(1);
            if digits > 6 {
                return None;
            }
        } else {
            return None;
        }
    }
    if letters == 0 {
        return None;
    }
    Some(s.to_string())
}

/// The object's token, if it has one.
pub fn token_of(e: &Entity) -> Option<String> {
    let xd = e.extra.get("xd")?.as_object()?;
    let items = xd.get(DSRC)?.as_array()?;
    let first = items.first()?.as_array()?;
    if first.len() < 2 {
        return None;
    }
    clean_token(first.get(1)?.as_str()?)
}

/// `withToken(e, tok)`: the object with its token set, keeping its other extended data.
pub fn with_token(e: &Entity, tok: &str) -> Entity {
    let mut o = e.clone();
    let mut xd = match o.extra.get("xd") {
        Some(Value::Object(m)) => m.clone(),
        _ => Obj::new(),
    };
    xd.insert(DSRC.to_string(), Value::Array(vec![Value::Array(vec![Value::from(1000), Value::String(tok.to_string())])]));
    o.extra.insert("xd".to_string(), Value::Object(xd));
    o
}

static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

/// A token no object of the drawing has (`newToken`; the reference draws from `Math.random`, the port counts, so a
/// drawing reads back the same and two objects can never share one by accident).
pub fn new_token(doc: &Doc) -> String {
    loop {
        let n = NEXT_TOKEN.fetch_add(1, Ordering::Relaxed);
        let tok = format!("d{n:x}");
        if !token_used(doc, &tok) {
            return tok;
        }
    }
}

fn token_used(doc: &Doc, tok: &str) -> bool {
    let mut spaces: Vec<SpaceId> = Vec::new();
    for s in core::iter::once(MODEL).chain(core::iter::once(doc.space)).chain(doc.layouts.iter().map(|l| l.space)) {
        if !spaces.contains(&s) {
            spaces.push(s);
        }
    }
    spaces.into_iter().any(|s| doc.space_entities(s).any(|e| token_of(e).as_deref() == Some(tok)))
}

/// One named feature an object offers: `{ g, x, y }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub g: String,
    pub p: P2,
}

fn feature(g: &str, x: f64, y: f64) -> Feature {
    Feature { g: g.to_string(), p: P2::new(x, y) }
}

fn norm_angle(a: f64) -> f64 {
    let mut a = a % (2.0 * core::f64::consts::PI);
    if a < 0.0 {
        a += 2.0 * core::f64::consts::PI;
    }
    a
}

fn polar(c: P2, a: f64, r: f64) -> P2 {
    P2::new(c.x + r * a.cos(), c.y + r * a.sin())
}

fn angle_of(c: P2, p: P2) -> f64 {
    (p.y - c.y).atan2(p.x - c.x)
}

/// The named features an object offers (`features`).
pub fn features(e: &Entity) -> Vec<Feature> {
    match &e.geo {
        Geo::Line(l) => vec![feature("p1", l.x1, l.y1), feature("p2", l.x2, l.y2), feature("m", (l.x1 + l.x2) / 2.0, (l.y1 + l.y2) / 2.0)],
        Geo::Circle(c) => vec![feature("c", c.cx, c.cy)],
        Geo::Ellipse(el) => vec![feature("c", el.cx, el.cy)],
        Geo::Arc(a) => {
            let c = P2::new(a.cx, a.cy);
            let sw = norm_angle(a.a1 - a.a0);
            let mut out = vec![feature("c", a.cx, a.cy), feature("a0", polar(c, a.a0, a.r).x, polar(c, a.a0, a.r).y)];
            out.push(feature("a1", polar(c, a.a1, a.r).x, polar(c, a.a1, a.r).y));
            let m = polar(c, a.a0 + sw / 2.0, a.r);
            out.push(feature("m", m.x, m.y));
            out
        }
        Geo::Poly(pl) => pl.pts.iter().enumerate().map(|(i, v)| feature(&format!("v{i}"), v.x, v.y)).collect(),
        Geo::Point(q) => vec![feature("p", q.x, q.y)],
        Geo::Insert(q) => vec![feature("p", q.x, q.y)],
        Geo::Text(q) => vec![feature("p", q.x, q.y)],
        // a plan wall is a block reference whose centre line plan2d offers; without plan2d an insert is its point
        _ => Vec::new(),
    }
}

/// The point of an object's named feature, or None (`featurePoint`). A wall's `wt<fraction>` feature is not offered
/// without plan2d's wall model.
pub fn feature_point(e: &Entity, g: &str) -> Option<P2> {
    if let Some(rest) = g.strip_prefix("wt")
        && !rest.is_empty()
        && rest.len() <= 15
        && rest.bytes().all(|b| b.is_ascii_digit())
    {
        // a wall centre line: plan2d is not part of this port
        let _ = PARTS;
        return None;
    }
    features(e).into_iter().find(|f| f.g == g).map(|f| f.p)
}

/// One link of a dimension's `assoc` record.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub t: String,
    pub g: Option<String>,
}

fn clean_link(v: &Value) -> Option<Link> {
    let o = v.as_object()?;
    let t = clean_token(o.get("t")?.as_str()?)?;
    let g = match o.get("g") {
        Some(Value::String(s)) => Some(clean_feature(s)?),
        None => None,
        _ => return None,
    };
    Some(Link { t, g })
}

/// A dimension's links, in the reference's reading order, cleaned for a hostile file (`dimxApply`).
pub fn assoc_links(e: &Entity) -> Vec<(String, Link)> {
    let Some(o) = e.extra.get("assoc").and_then(Value::as_object) else { return Vec::new() };
    let mut out = Vec::new();
    for k in LINK_KEYS {
        if let Some(v) = o.get(k)
            && let Some(l) = clean_link(v)
        {
            out.push((k.to_string(), l));
        }
    }
    out
}

/// How many objects a dimension is tied to (`linkCount`).
pub fn link_count(e: &Entity) -> usize {
    assoc_links(e).len()
}

fn link_at(assoc: &[(String, Link)], k: &str) -> Option<Link> {
    assoc.iter().find(|(x, _)| x == k).map(|(_, l)| l.clone())
}

/// `assoc[k] = link`, keeping the key's place when it is already there.
fn set_link(assoc: &mut Vec<(String, Link)>, k: &str, link: Link) {
    if let Some((_, l)) = assoc.iter_mut().find(|(x, _)| x == k) {
        *l = link;
    } else {
        assoc.push((k.to_string(), link));
    }
}

fn drop_link(assoc: &mut Vec<(String, Link)>, k: &str) -> bool {
    let n = assoc.len();
    assoc.retain(|(x, _)| x != k);
    n != assoc.len()
}

fn write_links(e: &mut Entity, assoc: &[(String, Link)]) {
    if assoc.is_empty() {
        e.extra.remove("assoc");
        return;
    }
    let mut m = Obj::new();
    for (k, l) in assoc {
        let mut o = Map::new();
        o.insert("t".to_string(), Value::String(l.t.clone()));
        if let Some(g) = &l.g {
            o.insert("g".to_string(), Value::String(g.clone()));
        }
        m.insert(k.clone(), Value::Object(o));
    }
    e.extra.insert("assoc".to_string(), Value::Object(m));
}

fn tol_of(p: P2) -> f64 {
    1e-6 * js::max(js::max(1.0, p.x.abs()), p.y.abs())
}

/// `same(a, b)`: the same point within `tolOf(a)`.
fn same(a: P2, b: P2) -> bool {
    a.dist(b) <= tol_of(a)
}

fn dim_of(e: &Entity) -> Option<&crate::entity::Dim> {
    if let Geo::Dim(d) = &e.geo { Some(d) } else { None }
}

fn dim_of_mut(e: &mut Entity) -> Option<&mut crate::entity::Dim> {
    if let Geo::Dim(d) = &mut e.geo { Some(d) } else { None }
}

fn dim_point(e: &Entity, k: &str) -> Option<P2> {
    dim_of(e)?.point(k)
}

fn set_dim_point(e: &mut Entity, k: &str, p: P2) {
    if let Some(d) = dim_of_mut(e) {
        d.set_point(k, p);
    }
}

/// The object's feature at a snapped point: the nearest one within a hair, dimensions, multileaders and viewports and
/// the excepted object aside (`hostAt`).
pub fn host_at(doc: &Doc, p: P2, except_id: Option<u64>) -> Option<(u64, String)> {
    let mut best: Option<(u64, String)> = None;
    let mut bd = tol_of(p) * 10.0;
    for e in doc.entities() {
        let Some(id) = e.id else { continue };
        if Some(id) == except_id || matches!(e.geo, Geo::Dim(_) | Geo::Mleader(_) | Geo::Viewport(_)) || !doc.visible(e) {
            continue;
        }
        for f in features(e) {
            let d = f.p.dist(p);
            if d <= bd {
                bd = d;
                best = Some((id, f.g));
            }
        }
    }
    best
}

/// What a count of objects has to do with curves: a radial dimension is tied to its whole circle or arc.
fn curve_kind(kind: &str) -> bool {
    matches!(kind, "radius" | "diameter" | "jogged" | "arc")
}

/// `onCurve`: a radial dimension on its circle or arc — the centre, the point on the curve at the angle it had, the
/// text carried along.
fn on_curve(d: &Entity, host: &Entity) -> Option<Entity> {
    let dd = dim_of(d)?;
    let (hc, hr, host_arc) = match &host.geo {
        Geo::Circle(c) => (P2::new(c.cx, c.cy), c.r, None),
        Geo::Arc(a) => (P2::new(a.cx, a.cy), a.r, Some(a)),
        _ => return None,
    };
    let dc = dd.c?;
    let mut o = d.clone();
    let nd = dim_of_mut(&mut o)?;
    let mv = |q: P2| P2::new(q.x + hc.x - dc.x, q.y + hc.y - dc.y);
    if dd.kind() == "arc" {
        let host_arc = host_arc?;
        let loc = dd.loc?;
        let p1 = dd.p1?;
        let k = loc.dist(dc) / js::max(p1.dist(dc), 1e-12);
        let sw = norm_angle(host_arc.a1 - host_arc.a0);
        nd.c = Some(hc);
        nd.p1 = Some(polar(hc, host_arc.a0, hr));
        nd.p2 = Some(polar(hc, host_arc.a1, hr));
        nd.loc = Some(polar(hc, host_arc.a0 + sw / 2.0, hr * k));
    } else {
        let a = angle_of(dc, dd.p1?);
        nd.c = Some(hc);
        nd.p1 = Some(polar(hc, a, hr));
        nd.loc = dd.loc.map(mv);
        if dd.kind() == "jogged"
            && let Some(p2) = dd.p2
        {
            nd.p2 = Some(mv(p2));
        }
    }
    nd.block = None;
    Some(o)
}

/// `curveFits`: the dimension still measures the host's curve.
fn curve_fits(d: &Entity, host: &Entity) -> bool {
    let Some(dd) = dim_of(d) else { return false };
    let (hc, hr, a0, a1) = match &host.geo {
        Geo::Circle(c) => (P2::new(c.cx, c.cy), c.r, 0.0, 0.0),
        Geo::Arc(a) => (P2::new(a.cx, a.cy), a.r, a.a0, a.a1),
        _ => return false,
    };
    let (Some(c), Some(p1)) = (dd.c, dd.p1) else { return false };
    if !same(c, hc) || (p1.dist(c) - hr).abs() > tol_of(p1) {
        return false;
    }
    if dd.kind() != "arc" {
        return true;
    }
    match (dd.p2, host_arc_of(host)) {
        (Some(p2), Some(_)) => same(p1, polar(hc, a0, hr)) && same(p2, polar(hc, a1, hr)),
        _ => false,
    }
}

fn host_arc_of(e: &Entity) -> Option<&crate::entity::Arc> {
    if let Geo::Arc(a) = &e.geo { Some(a) } else { None }
}

/// One point a DIMREASSOCIATE prompt answered: the dimension's key, the object and the feature.
#[derive(Clone, Debug, PartialEq)]
pub struct PointPick {
    pub key: String,
    pub id: u64,
    pub g: String,
}

/// What a DIMREASSOCIATE call ties: named points, or one whole curve for a radial dimension.
#[derive(Clone, Debug, PartialEq)]
pub enum Picks {
    Points(Vec<PointPick>),
    Object(u64),
}

/// What [`reassociate`] did (`{ ok, links }`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reassoc {
    pub ok: bool,
    pub links: usize,
}

/// The token of the object, made and stored when it has none (`tokFor`).
fn token_for(doc: &mut Doc, id: u64) -> Option<String> {
    let h = doc.get(id)?.clone();
    if let Some(t) = token_of(&h) {
        return Some(t);
    }
    let tok = new_token(doc);
    doc.update(id, with_token(&h, &tok)).ok()?;
    Some(tok)
}

/// Tie a dimension's points to object features, moving the points to them, in one undo step (`reassociate`).
pub fn reassociate(doc: &mut Doc, dim_id: u64, picks: &Picks) -> Reassoc {
    let Some(d0) = doc.get(dim_id) else { return Reassoc { ok: false, links: 0 } };
    // `!d || d.type !== 'dim' || !d.kind`
    if dim_of(d0).is_none() || dim_of(d0).is_some_and(|d| d.kind.as_deref().is_none_or(str::is_empty)) {
        return Reassoc { ok: false, links: 0 };
    }
    let mut links = 0usize;
    let changed = doc.change("DIMREASSOCIATE", |doc| {
        let Some(cur) = doc.get(dim_id).cloned() else { return Ok(()) };
        let mut next = cur.clone();
        let mut assoc = assoc_links(&next);
        match picks {
            Picks::Object(id) => {
                let host = doc.get(*id).cloned();
                if let Some(h) = host {
                    let radial = dim_of(&next).is_some_and(|d| curve_kind(d.kind()));
                    if radial
                        && matches!(h.geo, Geo::Circle(_) | Geo::Arc(_))
                        && let Some(moved) = on_curve(&next, &h)
                        && let Some(tok) = token_for(doc, *id)
                    {
                        next = moved;
                        assoc = vec![("o".to_string(), Link { t: tok, g: None })];
                        links = 1;
                    }
                }
            }
            Picks::Points(list) => {
                for pk in list {
                    if dim_point(&next, &pk.key).is_none() {
                        continue;
                    }
                    let Some(h) = doc.get(pk.id).cloned() else { continue };
                    let Some(fp) = feature_point(&h, &pk.g) else { continue };
                    let Some(tok) = token_for(doc, pk.id) else { continue };
                    set_dim_point(&mut next, &pk.key, fp);
                    set_link(&mut assoc, &pk.key, Link { t: tok, g: Some(pk.g.clone()) });
                    drop_link(&mut assoc, "o");
                    links = links.saturating_add(1);
                }
            }
        }
        if links > 0 {
            if let Some(o) = dim_of_mut(&mut next) {
                o.block = None;
            }
            write_links(&mut next, &assoc);
            doc.update(dim_id, next)?;
        }
        Ok(())
    });
    let ok = changed.is_ok();
    Reassoc { ok, links: if ok { links } else { 0 } }
}

/// Free dimensions from the objects they are tied to, in one undo step; the count freed (`disassociate`).
pub fn disassociate(doc: &mut Doc, ids: &[u64]) -> usize {
    let mut n = 0usize;
    let _ = doc.change("DIMDISASSOCIATE", |doc| {
        for &id in ids {
            let Some(e) = doc.get(id).cloned() else { continue };
            if link_count(&e) == 0 {
                continue;
            }
            let mut o = e;
            if let Some(d) = dim_of_mut(&mut o) {
                d.block = None;
            }
            o.extra.remove("assoc");
            doc.update(id, o)?;
            n = n.saturating_add(1);
        }
        Ok(())
    });
    n
}

static ON: AtomicBool = AtomicBool::new(false);

/// Turn the update on (`installDimAssoc(Doc)`): after this, `Doc::change` runs [`sync_map`] before it records a step.
pub fn install() {
    ON.store(true, Ordering::Relaxed);
}

/// Is the update on? (The engine installs it once; a bare `cc-cad` document does not run it.)
pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// `dims-assoc.js` `syncMap`'s other half, given by cc-cad-geom: the automatic break gaps (`brk.auto`) of every
/// dimension in a space are worked out again after an object changed. It updates inside the change, so the new gaps
/// are part of its undo step.
pub type AutoBreakHook = fn(&mut Doc, SpaceId) -> Result<(), DocError>;

static AUTO_BREAK: std::sync::OnceLock<AutoBreakHook> = std::sync::OnceLock::new();

/// Install the automatic-break pass (once; later calls change nothing). The engine installs it beside [`install`].
pub fn install_auto_breaks(h: AutoBreakHook) {
    let _ = AUTO_BREAK.set(h);
}

fn auto_breaks(doc: &mut Doc, space: SpaceId) -> Result<(), DocError> {
    match AUTO_BREAK.get() {
        Some(h) => h(doc, space),
        None => Ok(()),
    }
}

/// The first-before record of a changed object: `None` = the change added it (`added(id)`).
pub type Recs = std::collections::BTreeMap<u64, Option<Entity>>;

fn added(recs: &Recs, id: Option<u64>) -> bool {
    id.is_some_and(|id| recs.get(&id).is_some_and(Option::is_none))
}

fn was_touched(recs: &Recs, id: Option<u64>) -> bool {
    id.is_some_and(|id| recs.contains_key(&id))
}

/// Sync one space's dimensions after a change (`syncMap`): the tied points follow their objects, ties that no longer
/// fit end, and a copied object gets a token of its own. Runs inside the change, so every update is part of its step.
///
/// `recs` maps each object the change touched to its first object before the change (`None` when it was added).
pub fn sync_map(doc: &mut Doc, space: SpaceId, recs: &Recs) -> Result<(), DocError> {
    let ents: Vec<Entity> = doc.space_entities(space).cloned().collect();
    let dims: Vec<Entity> = ents.iter().filter(|e| matches!(e.geo, Geo::Dim(_)) && link_count(e) > 0).cloned().collect();
    // dims-assoc.js: a dimension with `brk.auto` has its gaps worked out again on every change, even with no ties
    let auto = ents
        .iter()
        .any(|e| matches!(e.geo, Geo::Dim(_)) && e.extra.get("brk").and_then(|b| b.get("auto")).is_some_and(|v| js::truthy(Some(v))));
    if dims.is_empty() {
        return if auto { auto_breaks(doc, space) } else { Ok(()) };
    }
    let mut hosts: std::collections::BTreeMap<String, Vec<Entity>> = std::collections::BTreeMap::new();
    for e in &ents {
        if let Some(tk) = token_of(e) {
            hosts.entry(tk).or_default().push(e.clone());
        }
    }
    // copies made in this change: a copied object gets a token of its own; a copied dimension is tied to the copy at
    // its point
    let mut fresh: std::collections::BTreeMap<String, Vec<Entity>> = std::collections::BTreeMap::new();
    let keys: Vec<String> = hosts.keys().cloned().collect();
    for tk in keys {
        let Some(list) = hosts.get(&tk).cloned() else { continue };
        if list.len() < 2 {
            continue;
        }
        let olds: Vec<Entity> = list.iter().filter(|e| !added(recs, e.id)).cloned().collect();
        let mut news: Vec<Entity> = list.iter().filter(|e| added(recs, e.id)).cloned().collect();
        let Some(keep) = olds.first().cloned().or_else(|| if news.is_empty() { None } else { Some(news.remove(0)) }) else {
            continue;
        };
        let mut renamed: Vec<Entity> = Vec::new();
        for e in olds.iter().skip(1).chain(news.iter()) {
            let Some(id) = e.id else { continue };
            let tok = new_token(doc);
            let n = with_token(e, &tok);
            doc.update_in(id, n.clone(), space)?;
            renamed.push(n);
        }
        hosts.insert(tk.clone(), vec![keep]);
        fresh.insert(tk, renamed.clone());
        for n in &renamed {
            if let Some(t) = token_of(n) {
                hosts.insert(t, vec![n.clone()]);
            }
        }
    }
    for d0 in &dims {
        let Some(dim_id) = d0.id else { continue };
        let mine = was_touched(recs, Some(dim_id));
        let is_new = added(recs, Some(dim_id));
        let before = recs.get(&dim_id).and_then(|b| b.as_ref());
        let mut d = d0.clone();
        let mut assoc = assoc_links(&d);
        let mut changed = false;
        // a radial dimension on its curve
        if let Some(mut q) = link_at(&assoc, "o") {
            let mut host = hosts.get(&q.t).and_then(|v| v.first()).cloned();
            if is_new && let Some(f) = fresh.get(&q.t) {
                let mut cands: Vec<Entity> = Vec::new();
                if let Some(h) = &host {
                    cands.push(h.clone());
                }
                cands.extend(f.iter().cloned());
                if let Some(alt) = cands.into_iter().find(|h| matches!(h.geo, Geo::Circle(_) | Geo::Arc(_)) && curve_fits(&d, h)) {
                    host = Some(alt.clone());
                    if token_of(&alt) != Some(q.t.clone())
                        && let Some(t) = token_of(&alt)
                    {
                        q.t = t;
                        set_link(&mut assoc, "o", q.clone());
                        changed = true;
                    }
                }
            }
            match host {
                Some(h) if matches!(h.geo, Geo::Circle(_) | Geo::Arc(_)) => {
                    if !curve_fits(&d, &h) {
                        if was_touched(recs, h.id) && !is_new {
                            if let Some(m) = on_curve(&d, &h) {
                                d = m;
                                changed = true;
                            } else {
                                drop_link(&mut assoc, "o");
                                changed = true;
                            }
                        } else {
                            drop_link(&mut assoc, "o");
                            changed = true;
                        }
                    }
                }
                _ => {
                    drop_link(&mut assoc, "o");
                    changed = true;
                }
            }
        }
        let mut deltas: Vec<P2> = Vec::new();
        for k in ["p1", "p2", "c"] {
            let Some(mut q) = link_at(&assoc, k) else { continue };
            let Some(kp) = dim_point(&d, k) else { continue };
            let g = q.g.clone().unwrap_or_default();
            let mut host = hosts.get(&q.t).and_then(|v| v.first()).cloned();
            if is_new && let Some(f) = fresh.get(&q.t) {
                let mut cands: Vec<Entity> = Vec::new();
                if let Some(h) = &host {
                    cands.push(h.clone());
                }
                cands.extend(f.iter().cloned());
                if let Some(alt) = cands.into_iter().find(|h| feature_point(h, &g).is_some_and(|p| same(p, kp))) {
                    host = Some(alt.clone());
                    if token_of(&alt) != Some(q.t.clone())
                        && let Some(t) = token_of(&alt)
                    {
                        q.t = t;
                        set_link(&mut assoc, k, q.clone());
                        changed = true;
                    }
                }
            }
            let Some(fp) = host.as_ref().and_then(|h| feature_point(h, &g)) else {
                if drop_link(&mut assoc, k) {
                    changed = true;
                }
                continue;
            };
            if same(fp, kp) {
                deltas.push(P2::new(0.0, 0.0));
                continue;
            }
            let host_touched = was_touched(recs, host.as_ref().and_then(|h| h.id));
            let before_point = before.and_then(|b| dim_point(b, k));
            let moved_by_hand = mine && !before_point.is_some_and(|b| same(b, kp));
            // the object moved (and this point was not moved by hand in the same step): follow
            if host_touched && !is_new && !moved_by_hand {
                deltas.push(P2::new(fp.x - kp.x, fp.y - kp.y));
                set_dim_point(&mut d, k, fp);
                changed = true;
            } else if drop_link(&mut assoc, k) {
                changed = true;
            }
        }
        // everything it is tied by moved the same way: the dimension line (or an ordinate's leader end) comes along
        let need = match dim_of(&d).map(crate::entity::Dim::kind).unwrap_or("") {
            "ordinate" => 1,
            "linear" | "aligned" => 2,
            _ => 3,
        };
        if let Some(first) = deltas.first().copied() {
            let all = deltas.iter().all(|v| js::hypot(v.x - first.x, v.y - first.y) <= 1e-9);
            if deltas.len() >= need
                && all
                && js::hypot(first.x, first.y) > 0.0
                && let Some(loc) = dim_of(&d).and_then(|x| x.loc)
            {
                set_dim_point(&mut d, "loc", P2::new(loc.x + first.x, loc.y + first.y));
            }
        }
        if !changed {
            continue;
        }
        if let Some(o) = dim_of_mut(&mut d) {
            o.block = None;
        }
        write_links(&mut d, &assoc);
        doc.update_in(dim_id, d, space)?;
    }
    if auto { auto_breaks(doc, space) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::Doc;
    use crate::entity::pt;
    use serde_json::json;

    fn line(doc: &mut Doc, x1: f64, y1: f64, x2: f64, y2: f64) -> u64 {
        doc.change("t", |d| d.add(Entity::from_value(&json!({ "type": "line", "layer": "0", "x1": x1, "y1": y1, "x2": x2, "y2": y2 }))))
            .unwrap()
            .id
            .unwrap()
    }
    fn circle(doc: &mut Doc, cx: f64, cy: f64, r: f64) -> u64 {
        doc.change("t", |d| d.add(Entity::from_value(&json!({ "type": "circle", "layer": "0", "cx": cx, "cy": cy, "r": r }))))
            .unwrap()
            .id
            .unwrap()
    }
    fn dim(doc: &mut Doc, kind: &str, p1: P2, p2: Option<P2>, c: Option<P2>, loc: P2) -> u64 {
        let mut v = json!({ "type": "dim", "layer": "0", "kind": kind, "p1": pt(p1), "loc": pt(loc), "rot": 0, "text": "" });
        let m = match v.as_object_mut() {
            Some(m) => m,
            None => return 0,
        };
        if let Some(p2) = p2 {
            m.insert("p2".into(), pt(p2));
        }
        if let Some(c) = c {
            m.insert("c".into(), pt(c));
        }
        doc.change("t", |d| d.add(Entity::from_value(&v))).unwrap().id.unwrap()
    }
    fn p(x: f64, y: f64) -> P2 {
        P2::new(x, y)
    }
    fn setup() -> (Doc, u64, u64) {
        install();
        let mut doc = Doc::new();
        let l = line(&mut doc, 0.0, 0.0, 100.0, 0.0);
        let d = dim(&mut doc, "linear", p(0.0, 0.0), Some(p(100.0, 0.0)), None, p(0.0, 20.0));
        (doc, l, d)
    }

    #[test]
    fn features_are_the_reference_ones() {
        let mut doc = Doc::new();
        let l = line(&mut doc, 0.0, 0.0, 10.0, 0.0);
        let e = doc.get(l).unwrap();
        assert_eq!(features(e).iter().map(|f| f.g.as_str()).collect::<Vec<_>>(), ["p1", "p2", "m"]);
        assert_eq!(feature_point(e, "m"), Some(p(5.0, 0.0)));
        assert_eq!(feature_point(e, "nope"), None);
        let c = circle(&mut doc, 3.0, 4.0, 5.0);
        assert_eq!(features(doc.get(c).unwrap()), vec![feature("c", 3.0, 4.0)]);
        let poly = doc
            .change("t", |d| {
                d.add(Entity::from_value(
                    &json!({ "type": "poly", "layer": "0", "pts": [{"x": 0, "y": 0}, {"x": 1, "y": 0}, {"x": 1, "y": 1}] }),
                ))
            })
            .unwrap()
            .id
            .unwrap();
        let gs: Vec<String> = features(doc.get(poly).unwrap()).into_iter().map(|f| f.g).collect();
        assert_eq!(gs, ["v0", "v1", "v2"]);
    }

    #[test]
    fn reassociate_ties_the_points_and_the_token_travels_with_the_file() {
        let (mut doc, l, d) = setup();
        let r = reassociate(
            &mut doc,
            d,
            &Picks::Points(vec![
                PointPick { key: "p1".into(), id: l, g: "p1".into() },
                PointPick { key: "p2".into(), id: l, g: "p2".into() },
            ]),
        );
        assert_eq!(r, Reassoc { ok: true, links: 2 });
        let dim = doc.get(d).unwrap();
        assert_eq!(link_count(dim), 2);
        let tok = token_of(doc.get(l).unwrap()).unwrap();
        assert_eq!(
            assoc_links(dim).iter().map(|(k, l)| (k.as_str(), l.g.as_deref().unwrap())).collect::<Vec<_>>(),
            [("p1", "p1"), ("p2", "p2")]
        );
        // the token is the reference's record: e.xd.CADCRAFT_DSRC = [[1000, tok]]
        let xd = doc.get(l).unwrap().extra.get("xd").unwrap();
        assert_eq!(xd[DSRC][0][0], json!(1000));
        assert_eq!(xd[DSRC][0][1], json!(tok));
    }

    #[test]
    fn a_moved_object_carries_the_dimension_and_its_line() {
        let (mut doc, l, d) = setup();
        reassociate(
            &mut doc,
            d,
            &Picks::Points(vec![
                PointPick { key: "p1".into(), id: l, g: "p1".into() },
                PointPick { key: "p2".into(), id: l, g: "p2".into() },
            ]),
        );
        doc.change("MOVE", |doc| {
            let e = doc.get(l).unwrap().clone();
            let mut n = e;
            if let Geo::Line(x) = &mut n.geo {
                (x.x1, x.y1, x.x2, x.y2) = (10.0, 5.0, 110.0, 5.0);
            }
            doc.update(l, n)
        })
        .unwrap();
        let dim = doc.get(d).unwrap();
        assert_eq!(dim_point(dim, "p1"), Some(p(10.0, 5.0)));
        assert_eq!(dim_point(dim, "p2"), Some(p(110.0, 5.0)));
        // both ties moved the same way: the dimension line comes along
        assert_eq!(dim_point(dim, "loc"), Some(p(10.0, 25.0)));
        assert_eq!(link_count(dim), 2);
    }

    #[test]
    fn one_tied_point_moves_but_the_line_stays() {
        let (mut doc, l, d) = setup();
        reassociate(&mut doc, d, &Picks::Points(vec![PointPick { key: "p1".into(), id: l, g: "p1".into() }]));
        doc.change("MOVE", |doc| {
            let mut n = doc.get(l).unwrap().clone();
            if let Geo::Line(x) = &mut n.geo {
                (x.y1, x.y2) = (5.0, 5.0);
            }
            doc.update(l, n)
        })
        .unwrap();
        let dim = doc.get(d).unwrap();
        assert_eq!(dim_point(dim, "p1"), Some(p(0.0, 5.0)));
        // a linear dimension needs both ties to know the line came along
        assert_eq!(dim_point(dim, "loc"), Some(p(0.0, 20.0)));
    }

    #[test]
    fn a_point_moved_by_hand_ends_its_own_tie_only() {
        let (mut doc, l, d) = setup();
        reassociate(
            &mut doc,
            d,
            &Picks::Points(vec![
                PointPick { key: "p1".into(), id: l, g: "p1".into() },
                PointPick { key: "p2".into(), id: l, g: "p2".into() },
            ]),
        );
        // one step: the object moves and the dimension's p1 is dragged somewhere else
        doc.change("MOVE", |doc| {
            let mut n = doc.get(l).unwrap().clone();
            if let Geo::Line(x) = &mut n.geo {
                (x.x1, x.y1, x.x2, x.y2) = (10.0, 5.0, 110.0, 5.0);
            }
            doc.update(l, n.clone())?;
            let mut e = doc.get(d).unwrap().clone();
            set_dim_point(&mut e, "p1", p(-5.0, 0.0));
            doc.update(d, e)
        })
        .unwrap();
        let dim = doc.get(d).unwrap();
        assert_eq!(dim_point(dim, "p1"), Some(p(-5.0, 0.0)));
        assert_eq!(dim_point(dim, "p2"), Some(p(110.0, 5.0)));
        let keys: Vec<String> = assoc_links(dim).into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["p2"]);
    }

    #[test]
    fn erasing_the_object_ends_the_tie() {
        let (mut doc, l, d) = setup();
        reassociate(
            &mut doc,
            d,
            &Picks::Points(vec![
                PointPick { key: "p1".into(), id: l, g: "p1".into() },
                PointPick { key: "p2".into(), id: l, g: "p2".into() },
            ]),
        );
        doc.change("ERASE", |doc| doc.remove(l)).unwrap();
        assert_eq!(link_count(doc.get(d).unwrap()), 0);
        assert_eq!(doc.get(d).unwrap().extra.get("assoc"), None);
    }

    #[test]
    fn disassociate_frees_and_counts() {
        let (mut doc, l, d) = setup();
        reassociate(&mut doc, d, &Picks::Points(vec![PointPick { key: "p1".into(), id: l, g: "p1".into() }]));
        assert_eq!(link_count(doc.get(d).unwrap()), 1);
        assert_eq!(disassociate(&mut doc, &[d]), 1);
        assert_eq!(link_count(doc.get(d).unwrap()), 0);
        // a dimension with no tie is not counted
        assert_eq!(disassociate(&mut doc, &[d]), 0);
    }

    #[test]
    fn a_copied_dimension_is_tied_to_the_copied_object() {
        let (mut doc, l, d) = setup();
        reassociate(
            &mut doc,
            d,
            &Picks::Points(vec![
                PointPick { key: "p1".into(), id: l, g: "p1".into() },
                PointPick { key: "p2".into(), id: l, g: "p2".into() },
            ]),
        );
        let orig_token = token_of(doc.get(l).unwrap()).unwrap();
        let (new_l, new_d) = doc
            .change("COPY", |doc| {
                let mut le = doc.get(l).unwrap().clone();
                if let Geo::Line(x) = &mut le.geo {
                    (x.x1, x.x2) = (x.x1 + 50.0, x.x2 + 50.0);
                }
                le.id = None;
                le.extra.remove("id");
                let nl = doc.add(le)?.id.unwrap();
                let mut de = doc.get(d).unwrap().clone();
                set_dim_point(&mut de, "p1", p(50.0, 0.0));
                set_dim_point(&mut de, "p2", p(150.0, 0.0));
                set_dim_point(&mut de, "loc", p(50.0, 20.0));
                de.id = None;
                de.extra.remove("id");
                let nd = doc.add(de)?.id.unwrap();
                Ok((nl, nd))
            })
            .unwrap();
        let nd = doc.get(new_d).unwrap();
        assert_eq!(link_count(nd), 2);
        let copy_token = token_of(doc.get(new_l).unwrap()).unwrap();
        assert_ne!(copy_token, orig_token);
        let keys: Vec<Link> = assoc_links(nd).into_iter().map(|(_, l)| l).collect();
        assert!(keys.iter().all(|l| l.t == copy_token));
        // and the copy follows the copied object, not the original
        doc.change("MOVE", |doc| {
            let mut e = doc.get(new_l).unwrap().clone();
            if let Geo::Line(x) = &mut e.geo {
                (x.x1, x.y1, x.x2, x.y2) = (x.x1 + 7.0, x.y1 + 3.0, x.x2 + 7.0, x.y2 + 3.0);
            }
            doc.update(new_l, e)
        })
        .unwrap();
        assert_eq!(dim_point(doc.get(new_d).unwrap(), "p1"), Some(p(57.0, 3.0)));
        assert_eq!(dim_point(doc.get(d).unwrap(), "p1"), Some(p(0.0, 0.0)));
    }

    #[test]
    fn a_radial_dimension_rides_its_circle() {
        let mut doc = Doc::new();
        let c = circle(&mut doc, 10.0, 10.0, 5.0);
        let d = dim(&mut doc, "radius", p(15.0, 10.0), None, Some(p(10.0, 10.0)), p(20.0, 10.0));
        assert_eq!(reassociate(&mut doc, d, &Picks::Object(c)), Reassoc { ok: true, links: 1 });
        assert_eq!(assoc_links(doc.get(d).unwrap())[0].0, "o");
        doc.change("MOVE", |doc| {
            let mut e = doc.get(c).unwrap().clone();
            if let Geo::Circle(x) = &mut e.geo {
                (x.cx, x.cy) = (20.0, 30.0);
            }
            doc.update(c, e)
        })
        .unwrap();
        let dim = doc.get(d).unwrap();
        assert_eq!(dim_point(dim, "c"), Some(p(20.0, 30.0)));
        assert_eq!(dim_point(dim, "p1"), Some(p(25.0, 30.0)));
        assert_eq!(dim_point(dim, "loc"), Some(p(30.0, 30.0)));
    }

    #[test]
    fn a_hostile_link_record_is_cut_to_what_the_reference_reads() {
        // read straight from the file's shape: the record never goes through a change (which would sync it)
        let e = Entity::from_value(&json!({
            "type": "dim", "kind": "linear", "p1": {"x": 0, "y": 0}, "loc": {"x": 0, "y": 20},
            "assoc": {
                "p1": { "t": "ok-token_1", "g": "p1" },
                "p2": { "t": "x".repeat(TOKEN_MAX + 1), "g": "p2" },
                "c": { "t": "ok", "g": "not a feature!" },
                "o": { "t": "ok" },
                "evil": { "t": "ok" }
            }
        }));
        assert_eq!(link_count(&e), 2);
        let keys: Vec<String> = assoc_links(&e).into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["p1", "o"]);
        assert_eq!(link_at(&assoc_links(&e), "p1").map(|l| l.g), Some(Some("p1".to_string())));
        // a token a file wrote is read back only in the reference's shape
        assert_eq!(clean_token(&"x".repeat(TOKEN_MAX + 1)), None);
        assert_eq!(clean_token("ok-token_1"), Some("ok-token_1".into()));
        assert_eq!(clean_token("bad token"), None);
    }

    #[test]
    fn a_dimension_without_a_kind_is_not_reassociated() {
        let (mut doc, l, _d) = setup();
        let e = Entity::from_value(&json!({
            "type": "dim", "layer": "0", "kind": "", "p1": {"x": 0, "y": 0}, "loc": {"x": 0, "y": 20}
        }));
        let d = doc.change("t", |doc| doc.add(e)).unwrap().id.unwrap();
        let r = reassociate(&mut doc, d, &Picks::Points(vec![PointPick { key: "p1".into(), id: l, g: "p1".into() }]));
        assert_eq!(r, Reassoc { ok: false, links: 0 });
        assert_eq!(link_count(doc.get(d).unwrap()), 0);
    }

    #[test]
    fn a_generated_token_does_not_collide_with_one_a_file_brought() {
        let (mut doc, l, _d) = setup();
        // a file's object already carries "d1"
        let mut e = doc.get(l).unwrap().clone();
        e = with_token(&e, "d1");
        doc.change("t", |doc| doc.update(l, e)).unwrap();
        let tok = new_token(&doc);
        assert_ne!(tok, "d1");
        assert_eq!(clean_token(&tok), Some(tok));
    }
}
