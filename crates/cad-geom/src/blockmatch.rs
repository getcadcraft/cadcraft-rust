//! `blockmatch.js`'s matching rule (1.0 ORS.24, "smart blocks"): find geometry that repeats.
//!
//! A match is a set of objects that IS the pattern moved, turned by any angle and, when asked, mirrored and / or scaled
//! by one factor. Every pattern object must have its counterpart (the same type, the same geometry within the
//! tolerance, and — unless `props` is off — the same layer, colour, linetype and lineweight); no object is in two
//! matches. The search picks the rarest sized pattern object as its anchor, takes the pattern point farthest from the
//! anchor's first point, and for each candidate anchor of the same kind fixes one similarity transform from where those
//! two points can land. Nothing is guessed: a candidate is kept only when every pattern object, transformed, is found in
//! the drawing by [`find_repeats`]'s own object-by-object check.
//!
//! Only the rule is here (the search and its equality); `planConvert`, `suggestPlacements` and `shapeSignature`
//! (`BCONVERT`, `INSERT`'s suggested places and `BSEARCH`) are the commands' geometry and are not part of S7's matching.

#[allow(unused_imports)]
use crate::geom::{Blocks, M, m_apply, norm_angle};
use crate::pick::{empty_bounds, entity_bounds, valid_bounds};
use crate::tx::tx_entity;
use cc_cad::entity::Vertex;
use cc_cad::js;
use cc_cad::{Entity, Geo};
use cc_geom::P2;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const REL: f64 = 1e-6;
const TAU: f64 = core::f64::consts::TAU;

fn skip_key(k: &str) -> bool {
    matches!(k, "id" | "key" | "handle" | "ccref")
}
fn prop_key(k: &str) -> bool {
    matches!(k, "layer" | "color" | "linetype" | "lineweight" | "ltscale")
}
fn angle_key(k: &str) -> bool {
    matches!(k, "rot" | "a0" | "a1" | "trot" | "obl")
}
fn coord_key(k: &str) -> bool {
    matches!(
        k,
        "x" | "y"
            | "x1"
            | "y1"
            | "x2"
            | "y2"
            | "cx"
            | "cy"
            | "r"
            | "h"
            | "w"
            | "mx"
            | "my"
            | "loops"
            | "pts"
            | "p1"
            | "p2"
            | "p3"
            | "loc"
            | "dx"
            | "dy"
    )
}

fn ang_near(a: f64, b: f64) -> bool {
    let d = (norm_angle(a) - norm_angle(b)).abs();
    d < 1e-6 || TAU - d < 1e-6
}

/// Deep equality with tolerances: lengths within `tol_l`, angles modulo a turn, other numbers within `REL`.
fn near_deep(a: &Value, b: &Value, tol_l: f64, key: &str, coord: bool) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (Some(x), Some(y)) = (x.as_f64(), y.as_f64()) else { return false };
            if angle_key(key) {
                return ang_near(x, y);
            }
            (x - y).abs() <= if coord { tol_l } else { REL * js::max(js::max(1.0, x.abs()), y.abs()) }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                return false;
            }
            x.iter().zip(y).all(|(a, b)| near_deep(a, b, tol_l, key, coord))
        }
        (Value::Object(x), Value::Object(y)) => {
            let keys: Vec<&String> = x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))).collect();
            keys.into_iter()
                .filter(|k| !skip_key(k))
                .all(|k| near_deep(x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), tol_l, k, coord || coord_key(k)))
        }
        (Value::Null, Value::Null) => true,
        _ => false,
    }
}

fn rest_equal(a: &cc_cad::Obj, b: &cc_cad::Obj, tol_l: f64, skip: &[&str], props: bool) -> bool {
    let keys: Vec<&String> = a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))).collect();
    keys.into_iter().all(|k| {
        if skip_key(k) || skip.contains(&k.as_str()) || (!props && prop_key(k)) {
            return true;
        }
        near_deep(a.get(k).unwrap_or(&Value::Null), b.get(k).unwrap_or(&Value::Null), tol_l, k, coord_key(k))
    })
}

fn pt_near(ax: f64, ay: f64, bx: f64, by: f64, tol: f64) -> bool {
    (ax - bx).abs() <= tol && (ay - by).abs() <= tol
}

fn poly_same(a: &cc_cad::entity::Poly, b: &cc_cad::entity::Poly, tol_l: f64) -> bool {
    let n = a.pts.len();
    if n != b.pts.len() || a.is_closed() != b.is_closed() {
        return false;
    }
    let closed = a.is_closed();
    let bulge = |p: &Vertex| p.bulge();
    let segs = if closed { n } else { n.saturating_sub(1) };
    let seq_same = |q: &dyn Fn(usize) -> Option<(f64, f64, f64)>| {
        for i in 0..n {
            let Some((x, y, bl)) = q(i) else { return false };
            let Some(p) = a.pts.get(i) else { return false };
            if !pt_near(p.x, p.y, x, y, tol_l) {
                return false;
            }
            if i < segs && (bulge(p) - bl).abs() > REL * js::max(1.0, bulge(p).abs()) {
                return false;
            }
        }
        true
    };
    let bpts = &b.pts;
    let fwd = |shift: usize| move |i: usize| bpts.get((i + shift) % n).map(|p| (p.x, p.y, bulge(p)));
    // the same path walked the other way: vertex i is b[start - i]; the segment leaving it is b's segment before it
    let rev = |start: usize| {
        move |i: usize| {
            let j = ((start + n).saturating_sub(i % n)) % n;
            let k = ((j + n).saturating_sub(1)) % n;
            let p = bpts.get(j)?;
            let prev = bpts.get(k)?;
            Some((p.x, p.y, -bulge(prev)))
        }
    };
    if !closed {
        return seq_same(&fwd(0)) || seq_same(&rev(n.saturating_sub(1)));
    }
    for s in 0..n {
        if seq_same(&fwd(s)) || seq_same(&rev(s)) {
            return true;
        }
    }
    false
}

/// Are two objects the same geometry (and, unless `props` is off, the same layer, colour, linetype and lineweight)?
pub fn same_entity(a: &Entity, b: &Entity, tol_l: f64, props: bool) -> bool {
    if a.typ() != b.typ() {
        return false;
    }
    if let (Geo::Line(x), Geo::Line(y)) = (&a.geo, &b.geo) {
        let same = (pt_near(x.x1, x.y1, y.x1, y.y1, tol_l) && pt_near(x.x2, x.y2, y.x2, y.y2, tol_l))
            || (pt_near(x.x1, x.y1, y.x2, y.y2, tol_l) && pt_near(x.x2, x.y2, y.x1, y.y1, tol_l));
        if !same {
            return false;
        }
        let (Some(ao), Some(bo)) = (a.to_value().as_object().cloned(), b.to_value().as_object().cloned()) else { return false };
        return rest_equal(&ao, &bo, tol_l, &["x1", "y1", "x2", "y2"], props);
    }
    if let (Geo::Poly(x), Geo::Poly(y)) = (&a.geo, &b.geo) {
        if !poly_same(x, y, tol_l) {
            return false;
        }
        let (Some(ao), Some(bo)) = (a.to_value().as_object().cloned(), b.to_value().as_object().cloned()) else { return false };
        return rest_equal(&ao, &bo, tol_l, &["pts"], props);
    }
    let (Some(ao), Some(bo)) = (a.to_value().as_object().cloned(), b.to_value().as_object().cloned()) else { return false };
    rest_equal(&ao, &bo, tol_l, &[], props)
}

/// The points an object is found by: the first is its primary point.
pub fn key_points(e: &Entity) -> Vec<P2> {
    match &e.geo {
        Geo::Line(l) => vec![P2::new(l.x1, l.y1), P2::new(l.x2, l.y2)],
        Geo::Circle(c) => vec![P2::new(c.cx, c.cy)],
        Geo::Ellipse(el) => vec![P2::new(el.cx, el.cy)],
        Geo::Arc(a) => vec![
            P2::new(a.cx, a.cy),
            P2::new(a.cx + a.r * a.a0.jcos(), a.cy + a.r * a.a0.jsin()),
            P2::new(a.cx + a.r * a.a1.jcos(), a.cy + a.r * a.a1.jsin()),
        ],
        Geo::Poly(pl) => pl.pts.iter().map(|p| P2::new(p.x, p.y)).collect(),
        Geo::Hatch(h) => match h.loops.first().and_then(|l| Some((l.first()?, l.get(1)?))) {
            Some((x, y)) => vec![P2::new(*x, *y)],
            None => Vec::new(),
        },
        _ => match &e.geo {
            Geo::Text(t) => vec![P2::new(t.x, t.y)],
            Geo::Point(p) => vec![P2::new(p.x, p.y)],
            Geo::Insert(i) => vec![P2::new(i.x, i.y)],
            _ => Vec::new(),
        },
    }
}

use crate::jsmath::JsMath;

/// A length that scales with the object (None: none).
pub fn size_of(e: &Entity) -> Option<f64> {
    Some(match &e.geo {
        Geo::Line(l) => js::hypot(l.x2 - l.x1, l.y2 - l.y1),
        Geo::Circle(c) => c.r,
        Geo::Arc(a) => a.r,
        Geo::Ellipse(el) => js::hypot(el.mx, el.my),
        Geo::Poly(pl) => {
            let n = pl.pts.len();
            let segs = if pl.is_closed() { n } else { n.saturating_sub(1) };
            let mut len = 0.0;
            for i in 0..segs {
                if let (Some(p), Some(q)) = (pl.pts.get(i), pl.pts.get((i + 1) % n)) {
                    len += js::hypot(q.x - p.x, q.y - p.y);
                }
            }
            len
        }
        Geo::Text(t) => t.h,
        Geo::Insert(i) => i.sx.unwrap_or(1.0).abs(),
        _ => return None,
    })
}

/// Where the anchor's first point may land on a candidate of the same type.
fn anchor_targets(e: &Entity) -> Vec<P2> {
    let k = key_points(e);
    if matches!(e.geo, Geo::Line(_) | Geo::Poly(_)) { k } else { k.into_iter().take(1).collect() }
}

/// `rot`, `scale` and `mirrored` of a similarity transform, as a block reference holds them.
pub fn decompose(m: &M) -> (f64, f64, bool) {
    let s = js::hypot(m[0], m[1]);
    let rot = norm_angle(m[1].jatan2(m[0]));
    let sy = -m[2] * rot.jsin() + m[3] * rot.jcos();
    (rot, s, sy < 0.0)
}

/// The similarity that takes P1 → Q1 and P2 → Q2 (mirrored or not).
fn similarity(p1: P2, p2: P2, q1: P2, q2: P2, mirror: bool) -> M {
    let px = p2.x - p1.x;
    let py = (if mirror { -1.0 } else { 1.0 }) * (p2.y - p1.y);
    let qx = q2.x - q1.x;
    let qy = q2.y - q1.y;
    let den = px * px + py * py;
    let (ar, ai) = if den == 0.0 { (1.0, 0.0) } else { ((qx * px + qy * py) / den, (qy * px - qx * py) / den) };
    let mut m: M = if mirror { [ar, ai, ai, -ar, 0.0, 0.0] } else { [ar, ai, -ai, ar, 0.0, 0.0] };
    let o = m_apply(&m, p1);
    m[4] = q1.x - o.x;
    m[5] = q1.y - o.y;
    m
}

type Cell = (f64, f64, usize);
struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<Cell>>,
}
#[allow(clippy::cast_possible_truncation)]
fn cell_of(v: f64) -> i64 {
    if !v.is_finite() {
        return 0;
    }
    v.clamp(-1e15, 1e15).floor() as i64
}
impl Grid {
    fn new(cell: f64) -> Self {
        Grid { cell: if cell > 0.0 && cell.is_finite() { cell } else { 1.0 }, cells: HashMap::new() }
    }
    fn add(&mut self, x: f64, y: f64, i: usize) {
        if !x.is_finite() || !y.is_finite() {
            return;
        }
        let k = (cell_of(x / self.cell), cell_of(y / self.cell));
        self.cells.entry(k).or_default().push((x, y, i));
    }
    /// Points within `r` of (x, y) by box; fn(point, index). → cells visited (capped, so a hostile coordinate cannot
    /// make this loop forever).
    fn query(&self, x: f64, y: f64, r: f64, mut f: impl FnMut(f64, f64, usize)) -> usize {
        let c = self.cell;
        let x0 = cell_of((x - r) / c);
        let x1 = cell_of((x + r) / c);
        let y0 = cell_of((y - r) / c);
        let y1 = cell_of((y + r) / c);
        let cells = (i128::from(x1) - i128::from(x0) + 1).saturating_mul(i128::from(y1) - i128::from(y0) + 1);
        if cells > 1_000_000 {
            return 1_000_000;
        }
        let mut n = 0usize;
        for i in x0..=x1 {
            for j in y0..=y1 {
                n = n.saturating_add(1);
                if let Some(a) = self.cells.get(&(i, j)) {
                    for (px, py, ix) in a {
                        f(*px, *py, *ix);
                    }
                }
            }
        }
        n
    }
}

/// One place the pattern repeats.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub ids: Vec<u64>,
    pub m: M,
    pub rot: f64,
    pub s: f64,
    pub mirrored: bool,
}
/// `findRepeats` → the matches, the work done, and whether the work cap stopped it early.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Repeats {
    pub matches: Vec<Found>,
    pub work: usize,
    pub partial: bool,
}
/// `findRepeats(entities, pattern, opts)`.
#[derive(Clone, Debug)]
pub struct FindOpts<'a> {
    pub mirror: bool,
    pub scale: bool,
    pub props: bool,
    pub tol: f64,
    pub exclude: Option<&'a HashSet<u64>>,
    pub max_work: usize,
    pub blocks: Option<&'a Blocks>,
}
impl Default for FindOpts<'_> {
    fn default() -> Self {
        FindOpts { mirror: false, scale: false, props: true, tol: 1e-6, exclude: None, max_work: 4_000_000, blocks: None }
    }
}

fn sig(e: &Entity, props: bool) -> String {
    let mut s = e.typ().to_string();
    if props {
        s.push('\u{0}');
        s.push_str(e.layer.as_deref().unwrap_or(""));
        s.push('\u{0}');
        let c = cc_cad::js::to_js_string(&e.color.clone().map_or(Value::Null, |c| c.to_value()));
        s.push_str(&c);
    }
    s
}

/// Find every copy of `pattern` in `entities` (moved, turned, and when asked mirrored / scaled).
pub fn find_repeats(entities: &[Entity], pattern: &[Entity], opts: &FindOpts<'_>) -> Repeats {
    let mut out = Repeats::default();
    let pat: Vec<&Entity> = pattern.iter().filter(|e| e.typ() != "viewport").collect();
    if pat.is_empty() {
        return out;
    }
    let pool: Vec<&Entity> = entities
        .iter()
        .filter(|e| e.typ() != "viewport" && !(opts.exclude.is_some_and(|x| e.id.is_some_and(|id| x.contains(&id)))))
        .collect();
    if pool.is_empty() {
        return out;
    }
    let mut buckets: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in pool.iter().enumerate() {
        buckets.entry(sig(e, opts.props)).or_default().push(i);
    }
    for e in &pat {
        if !buckets.contains_key(&sig(e, opts.props)) {
            return out;
        }
    }
    // the anchor: a sized object with a point, of the rarest kind
    let mut anchor: Option<&Entity> = None;
    let mut a_size = 0.0;
    let mut a_count = usize::MAX;
    for e in &pat {
        let Some(sz) = size_of(e).filter(|s| *s > 0.0) else { continue };
        if key_points(e).is_empty() {
            continue;
        }
        let n = buckets.get(&sig(e, opts.props)).map_or(0, Vec::len);
        if n < a_count {
            anchor = Some(e);
            a_size = sz;
            a_count = n;
        }
    }
    let mut scale = opts.scale;
    let anchor = match anchor {
        Some(a) => a,
        None => {
            // a pattern with no sized object (points only) cannot give a scale: match at 1 from any object with a point
            let Some(a) = pat.iter().find(|e| !key_points(e).is_empty()) else { return out };
            a_size = 0.0;
            scale = false;
            a
        }
    };
    let p1 = key_points(anchor).first().copied().unwrap_or(P2::new(0.0, 0.0));
    let mut p2: Option<P2> = None;
    let mut d_max = 0.0;
    for e in &pat {
        for p in key_points(e) {
            let d = js::hypot(p.x - p1.x, p.y - p1.y);
            if d > d_max {
                d_max = d;
                p2 = Some(p);
            }
        }
    }
    let mut bounds = empty_bounds();
    for e in &pat {
        let b = entity_bounds(e, opts.blocks);
        if valid_bounds(&b) {
            bounds.min_x = js::min(bounds.min_x, b.min_x);
            bounds.min_y = js::min(bounds.min_y, b.min_y);
            bounds.max_x = js::max(bounds.max_x, b.max_x);
            bounds.max_y = js::max(bounds.max_y, b.max_y);
        }
    }
    let diag = if valid_bounds(&bounds) { js::hypot(bounds.max_x - bounds.min_x, bounds.max_y - bounds.min_y) } else { 0.0 };
    let span = js::max(js::max(d_max, diag), js::max(a_size, 1e-9));
    let p2 = if d_max > span * 1e-9 { p2 } else { None };
    if p2.is_none() {
        d_max = 0.0;
    }
    let cell = if d_max > 0.0 { d_max } else { span };
    let mut grid = Grid::new(cell);
    let mut pointless: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in pool.iter().enumerate() {
        let kp = key_points(e);
        if kp.is_empty() {
            pointless.entry(e.typ().to_string()).or_default().push(i);
            continue;
        }
        for p in kp {
            grid.add(p.x, p.y, i);
        }
    }
    let mut claimed: HashSet<u64> = HashSet::new();
    let mut matches: Vec<Found> = Vec::new();
    let mut work = 0usize;
    let mut partial = false;
    let flips: [bool; 2] = [false, true];
    let flips: &[bool] = if opts.mirror { &flips } else { &flips[..1] };

    for bi in buckets.get(&sig(anchor, opts.props)).cloned().unwrap_or_default() {
        let Some(b) = pool.get(bi) else { continue };
        if b.id.is_some_and(|id| claimed.contains(&id)) {
            continue;
        }
        if work > opts.max_work {
            partial = true;
            break;
        }
        let mut s = 1.0;
        if a_size > 0.0 {
            let Some(bs) = size_of(b) else { continue };
            let r = bs / a_size;
            if !(r > 0.0) || !r.is_finite() {
                continue;
            }
            if !scale && (r - 1.0).abs() > 1e-6 {
                continue;
            }
            s = if scale { r } else { 1.0 };
        }
        let targets = anchor_targets(b);
        if p2.is_none() {
            for q1 in &targets {
                let rot = match (&anchor.geo, &b.geo) {
                    (Geo::Text(a), Geo::Text(bb)) => bb.rot.unwrap_or(0.0) - a.rot.unwrap_or(0.0),
                    _ => 0.0,
                };
                let c = rot.jcos() * s;
                let sn = rot.jsin() * s;
                let mut m: M = [c, sn, -sn, c, 0.0, 0.0];
                let o = m_apply(&m, p1);
                m[4] = q1.x - o.x;
                m[5] = q1.y - o.y;
                if let Some(ids) = verify(&m, s, &pat, &pool, &grid, &pointless, &claimed, opts, span, &mut work) {
                    accept(&m, &ids, &mut claimed, &mut matches);
                    break;
                }
            }
            continue;
        }
        let p2v = match p2 {
            Some(p) => p,
            None => continue,
        };
        let d = d_max * s;
        let ring_tol = js::max(1e-12, opts.tol * span * s) * 2.0;
        let rings: Vec<Vec<(f64, f64)>> = targets
            .iter()
            .map(|q1| {
                let mut cands: Vec<(f64, f64)> = Vec::new();
                work = work.saturating_add(grid.query(q1.x, q1.y, d + ring_tol, |x, y, i| {
                    let Some(e) = pool.get(i) else { return };
                    if e.typ() != b.typ() || e.id.is_some_and(|id| claimed.contains(&id)) {
                        return;
                    }
                    let dist = js::hypot(x - q1.x, y - q1.y);
                    if (dist - d).abs() <= ring_tol {
                        cands.push((x, y));
                    }
                }));
                cands
            })
            .collect();
        'search: for &flip in flips {
            for (ti, q1) in targets.iter().enumerate() {
                let Some(ring) = rings.get(ti) else { continue };
                for (qx, qy) in ring {
                    let q2 = P2::new(*qx, *qy);
                    let m = similarity(p1, p2v, *q1, q2, flip);
                    if let Some(ids) = verify(&m, s, &pat, &pool, &grid, &pointless, &claimed, opts, span, &mut work) {
                        accept(&m, &ids, &mut claimed, &mut matches);
                        break 'search;
                    }
                    if work > opts.max_work {
                        partial = true;
                        break 'search;
                    }
                }
            }
        }
        if partial {
            break;
        }
    }
    out.matches = matches;
    out.work = work;
    out.partial = partial;
    out
}

#[allow(clippy::too_many_arguments)]
fn verify(
    m: &M,
    s: f64,
    pat: &[&Entity],
    pool: &[&Entity],
    grid: &Grid,
    pointless: &HashMap<String, Vec<usize>>,
    claimed: &HashSet<u64>,
    opts: &FindOpts<'_>,
    span: f64,
    work: &mut usize,
) -> Option<Vec<u64>> {
    let tol_l = js::max(1e-12, opts.tol * span * s);
    let mut used: HashSet<u64> = HashSet::new();
    let mut ids: Vec<u64> = Vec::new();
    for e in pat {
        let tx = tx_entity(e, m);
        let kp = key_points(&tx);
        let mut hit: Option<u64> = None;
        let mut cands: Vec<usize> = Vec::new();
        if let Some(q) = kp.first() {
            *work = work.saturating_add(grid.query(q.x, q.y, tol_l, |_, _, i| cands.push(i)));
        } else {
            cands.extend(pointless.get(tx.typ()).into_iter().flatten().copied());
        }
        for i in cands {
            *work = work.saturating_add(1);
            let Some(c) = pool.get(i) else { continue };
            if hit.is_some() || c.typ() != tx.typ() {
                continue;
            }
            if let Some(id) = c.id.filter(|id| !claimed.contains(id) && !used.contains(id))
                && same_entity(&tx, c, tol_l, opts.props)
            {
                hit = Some(id);
            }
        }
        let id = hit?;
        used.insert(id);
        ids.push(id);
    }
    Some(ids)
}

fn accept(m: &M, ids: &[u64], claimed: &mut HashSet<u64>, matches: &mut Vec<Found>) {
    for id in ids {
        claimed.insert(*id);
    }
    let (rot, s, mirrored) = decompose(m);
    matches.push(Found { ids: ids.to_vec(), m: *m, rot, s, mirrored });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn e(v: serde_json::Value) -> Entity {
        Entity::from_value(&v)
    }
    fn line(id: u64, x1: f64, y1: f64, x2: f64, y2: f64) -> Entity {
        e(json!({ "type": "line", "id": id, "x1": x1, "y1": y1, "x2": x2, "y2": y2 }))
    }

    #[test]
    fn a_moved_copy_is_found_and_nothing_is_guessed() {
        // pinned by running blockmatch.js under node: the pattern itself and the translated copy
        let pat = vec![line(1, 0.0, 0.0, 10.0, 0.0), line(2, 10.0, 0.0, 10.0, 5.0)];
        let ents = vec![
            line(1, 0.0, 0.0, 10.0, 0.0),
            line(2, 10.0, 0.0, 10.0, 5.0),
            line(3, 20.0, 20.0, 30.0, 20.0),
            line(4, 30.0, 20.0, 30.0, 25.0),
            line(5, 0.0, 0.0, 0.0, 10.0),
            line(6, 0.0, 10.0, 5.0, 10.0),
        ];
        let r = find_repeats(&ents, &pat, &FindOpts::default());
        assert_eq!(r.matches.len(), 2, "the pattern and the moved copy");
        assert_eq!(r.matches[0].ids, vec![1, 2]);
        assert_eq!(r.matches[0].m, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(r.matches[1].ids, vec![3, 4]);
        assert_eq!(r.matches[1].m, [1.0, 0.0, 0.0, 1.0, 20.0, 20.0]);
        assert!(!r.partial);
        // mirrored copies are found only when asked; a plain fit is tried first
        let r = find_repeats(&ents, &pat, &FindOpts { mirror: true, ..FindOpts::default() });
        assert_eq!(r.matches.len(), 3);
        assert_eq!(r.matches[2].ids, vec![5, 6]);
        assert!(r.matches[2].mirrored);
    }

    #[test]
    fn scale_and_properties_are_asked_for() {
        let pat = vec![
            e(json!({ "type": "line", "id": 30, "x1": 0, "y1": 0, "x2": 10, "y2": 0 })),
            e(json!({ "type": "circle", "id": 31, "cx": 5, "cy": 5, "r": 5 })),
        ];
        let ents = vec![
            e(json!({ "type": "line", "id": 7, "x1": 0, "y1": 0, "x2": 10, "y2": 0 })),
            e(json!({ "type": "circle", "id": 8, "cx": 5, "cy": 5, "r": 5 })),
            e(json!({ "type": "line", "id": 20, "x1": 0, "y1": 0, "x2": 20, "y2": 0 })),
            e(json!({ "type": "circle", "id": 21, "cx": 10, "cy": 10, "r": 10 })),
        ];
        let r = find_repeats(&ents, &pat, &FindOpts::default());
        assert_eq!(r.matches.len(), 1, "a copy at another size is not a match unless scaling is asked");
        let r = find_repeats(&ents, &pat, &FindOpts { scale: true, ..FindOpts::default() });
        assert_eq!(r.matches.len(), 2);
        assert_eq!(r.matches[1].ids, vec![20, 21]);
        assert_eq!(r.matches[1].s, 2.0);
        // properties: a copy on another layer is not the same geometry unless the properties are ignored
        let pat = vec![line(40, 0.0, 0.0, 10.0, 0.0)];
        let mut b = line(41, 20.0, 0.0, 30.0, 0.0);
        b.layer = Some("B".into());
        let ents = vec![line(40, 0.0, 0.0, 10.0, 0.0), b];
        assert_eq!(find_repeats(&ents, &pat, &FindOpts::default()).matches.len(), 1);
        assert_eq!(find_repeats(&ents, &pat, &FindOpts { props: false, ..FindOpts::default() }).matches.len(), 2);
    }

    #[test]
    fn the_equality_is_the_reference_equality() {
        let a = line(1, 0.0, 0.0, 10.0, 0.0);
        let b = line(2, 10.0, 0.0, 0.0, 0.0);
        assert!(same_entity(&a, &b, 1e-9, true), "a line either way round is the same geometry");
        assert!(!same_entity(&a, &line(3, 0.0, 0.0, 10.0, 1e-4), 1e-9, true), "within the tolerance only");
        assert!(same_entity(&a, &line(3, 0.0, 0.0, 10.0, 1e-9), 1e-9, true));
        let t1 = e(json!({ "type": "text", "id": 1, "x": 0, "y": 0, "h": 1, "s": "a", "rot": 0 }));
        let t2 = e(json!({ "type": "text", "id": 2, "x": 0, "y": 0, "h": 1, "s": "a", "rot": std::f64::consts::TAU }));
        assert!(same_entity(&t1, &t2, 1e-9, true), "an angle is compared modulo a turn");
        // a polyline walked the other way, its bulge negated on the vertex that leaves the segment
        let p1 = e(
            json!({ "type": "poly", "id": 1, "pts": [{ "x": 0, "y": 0, "b": 0.5 }, { "x": 5, "y": 0, "b": 0 }, { "x": 10, "y": 0, "b": 0 }] }),
        );
        let p2 = e(
            json!({ "type": "poly", "id": 2, "pts": [{ "x": 10, "y": 0, "b": 0 }, { "x": 5, "y": 0, "b": -0.5 }, { "x": 0, "y": 0, "b": 0 }] }),
        );
        assert!(same_entity(&p1, &p2, 1e-9, true), "the same polyline walked backwards");
    }

    #[test]
    fn sizes_and_transforms() {
        assert_eq!(size_of(&line(1, 0.0, 0.0, 3.0, 4.0)), Some(5.0));
        assert_eq!(size_of(&e(json!({ "type": "circle", "cx": 0, "cy": 0, "r": 2 }))), Some(2.0));
        assert_eq!(size_of(&e(json!({ "type": "text", "x": 0, "y": 0, "h": 2.5, "s": "a" }))), Some(2.5));
        let p = e(json!({ "type": "poly", "pts": [{ "x": 0, "y": 0 }, { "x": 3, "y": 0 }, { "x": 3, "y": 4 }] }));
        assert_eq!(size_of(&p), Some(7.0));
        let (rot, s, mirrored) = decompose(&[2.0, 0.0, 0.0, 2.0, 5.0, 5.0]);
        assert_eq!((rot, s, mirrored), (0.0, 2.0, false));
        let (rot, s, mirrored) = decompose(&[2.0, 0.0, 0.0, -2.0, 0.0, 0.0]);
        assert!(rot == 0.0 && s == 2.0 && mirrored);
    }

    #[test]
    fn the_work_cap_stops_the_search_and_says_so() {
        let pat = vec![line(1, 0.0, 0.0, 10.0, 0.0)];
        let ents: Vec<Entity> = (0..50).map(|i| line(100 + i, (i as f64) * 20.0, 0.0, (i as f64) * 20.0 + 10.0, 0.0)).collect();
        let r = find_repeats(&ents, &pat, &FindOpts { max_work: 1, ..FindOpts::default() });
        assert!(r.partial, "a search stopped at its work limit says so");
        assert!(r.work >= 1);
    }
}
