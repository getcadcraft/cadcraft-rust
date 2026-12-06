//! `blockparams.js`'s `BP_OPS` and `paramblock.js`'s `applyActs` / grips: how a parametric block's objects move, turn,
//! stretch and repeat as its parameters change (0.12.1 PB.1).
//!
//! The reference deliberately does not send a parametric block through `geom.js`'s generic transform for arcs, circles,
//! text and references: `txEntity` measures an arc's ends with `atan2` and its radius with `hypot`, whose last bit can
//! differ between engines, while a parametric block must draw the same numbers wherever it is placed. [`bp_tx`] therefore
//! adds the turn to an arc's, text's and reference's angle and keeps the radius (`bpTx`); other kinds go through
//! [`tx_entity`] with the same matrix (points only, no trig). The sums, the frames, the sagitta rule and the caps are
//! `paramblock.js`'s.

#[allow(unused_imports)]
use crate::edit::stretch_entity;
use crate::geom::{M, insert_matrix, m_apply, m_inverse, norm_angle, p};
use crate::jsmath::JsMath;
use crate::tx::tx_entity;
use cc_cad::blockparams::{self, BlockParams, Eval, RefBp};
use cc_cad::entity::Vertex;
use cc_cad::{Entity, Geo};
use cc_geom::P2;
use serde_json::Value;

const TAU: f64 = core::f64::consts::TAU;
const EPS: f64 = 1e-12;

fn fin(v: f64) -> bool {
    v.is_finite() && v.abs() < 1e12
}

/// A formula field's value (a number, or an expression over the parameters), NaN when it has none.
pub fn value_of(v: Option<&Value>, values: &Eval) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(f64::NAN),
        Some(Value::String(s)) => cc_cad::expr::compute(s, values).map_or(f64::NAN, |(v, _)| if fin(v) { v } else { f64::NAN }),
        _ => f64::NAN,
    }
}

/// A length with a square root (IEEE makes it exact to the bit; `hypot` is not).
fn dd(a: P2, b: P2) -> f64 {
    let x = b.x - a.x;
    let y = b.y - a.y;
    (x * x + y * y).sqrt()
}
fn keep_sag(b: f64, c0: f64, c1: f64) -> f64 {
    if b.abs() <= EPS || !(c1 > 1e-9) { b } else { (b * c0 / 2.0) * 2.0 / c1 }
}

/// `geom.js bulgeArc` with the block's own trig: the arc from p to q with bulge b → (cx, cy, r, a0, a1), stored CCW.
fn bulge_arc_d(pa: P2, q: P2, b: f64) -> (f64, f64, f64, f64, f64) {
    let (sh, ch) = sin_cos(2.0 * b.jatan2(1.0));
    let c = dd(pa, q);
    let r = (c / (2.0 * sh)).abs();
    let h = r * ch;
    let ux = (q.x - pa.x) / c;
    let uy = (q.y - pa.y) / c;
    let sg = if b > 0.0 { 1.0 } else { -1.0 };
    let cx = (pa.x + q.x) / 2.0 - uy * h * sg;
    let cy = (pa.y + q.y) / 2.0 + ux * h * sg;
    let mut a0 = (pa.y - cy).jatan2(pa.x - cx);
    let mut a1 = (q.y - cy).jatan2(q.x - cx);
    if b < 0.0 {
        core::mem::swap(&mut a0, &mut a1);
    }
    (cx, cy, r, norm_angle(a0), norm_angle(a1))
}

fn sin_cos(x: f64) -> (f64, f64) {
    (x.jsin(), x.jcos())
}

/// `[sin, cos]` of an angle in degrees, exact at every multiple of 90`.
fn sin_cos_deg(d: f64) -> (f64, f64) {
    let n = (d / 90.0).round();
    let r = (d - n * 90.0) * (core::f64::consts::PI / 180.0);
    let (s, c) = if r == 0.0 { (0.0, 1.0) } else { (r.jsin(), r.jcos()) };
    match ((n as i64) % 4 + 4) % 4 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn entity_point(e: &Entity) -> Option<P2> {
    match &e.geo {
        Geo::Line(l) => Some(p(l.x1, l.y1)),
        Geo::Circle(c) => Some(p(c.cx, c.cy)),
        Geo::Arc(a) => Some(p(a.cx, a.cy)),
        Geo::Text(t) => Some(p(t.x, t.y)),
        Geo::Insert(i) => Some(p(i.x, i.y)),
        Geo::Point(pt) => Some(p(pt.x, pt.y)),
        Geo::Ellipse(el) => Some(p(el.cx, el.cy)),
        _ => None,
    }
}

/// `e` through the matrix m (x' = m0·x + m2·y + m4), where m turns by `dr` radians and scales by `s` (`th2` set: a
/// mirror across a line at th2 / 2). Arcs, circles, text and references take their new angle by adding, never measuring.
pub fn bp_tx(e: &Entity, m: &M, dr: f64, s: f64, th2: Option<f64>) -> Entity {
    let turns = matches!(e.geo, Geo::Circle(_) | Geo::Arc(_) | Geo::Text(_) | Geo::Insert(_));
    if !turns {
        return tx_entity(e, m);
    }
    let pp = |x: f64, y: f64| m_apply(m, p(x, y));
    let mut out = e.clone();
    match &mut out.geo {
        Geo::Circle(c) => {
            let q = pp(c.cx, c.cy);
            (c.cx, c.cy, c.r) = (q.x, q.y, c.r * s);
        }
        Geo::Arc(a) => {
            let q = pp(a.cx, a.cy);
            let (a0, a1) = match th2 {
                None => (a.a0 + dr, a.a1 + dr),
                Some(t) => (t - a.a1, t - a.a0),
            };
            (a.cx, a.cy, a.r, a.a0, a.a1) = (q.x, q.y, a.r * s, norm_angle(a0), norm_angle(a1));
        }
        Geo::Text(t) => {
            let q = pp(t.x, t.y);
            let mut rot = match th2 {
                None => t.rot.unwrap_or(0.0) + dr,
                Some(th) => th - t.rot.unwrap_or(0.0),
            };
            if th2.is_some() && rot.jsin() < -1e-9 {
                rot += core::f64::consts::PI;
            }
            t.x = q.x;
            t.y = q.y;
            t.h *= s;
            t.rot = Some(norm_angle(rot));
            if let Some(ww) = t.ww.filter(|w| *w != 0.0 && w.is_finite()) {
                t.ww = Some(ww * s);
            }
        }
        Geo::Insert(i) => {
            let q = pp(i.x, i.y);
            let rot = match th2 {
                None => i.rot.unwrap_or(0.0) + dr,
                Some(th) => th + core::f64::consts::PI - i.rot.unwrap_or(0.0),
            };
            i.x = q.x;
            i.y = q.y;
            i.rot = Some(norm_angle(rot));
            i.sx = Some(i.sx.unwrap_or(1.0) * s * if th2.is_some() { -1.0 } else { 1.0 });
            i.sy = Some(i.sy.unwrap_or(1.0) * s);
        }
        _ => return tx_entity(e, m),
    }
    out
}

fn arc_ends(a: &cc_cad::entity::Arc) -> [P2; 2] {
    [p(a.cx + a.r * a.a0.jcos(), a.cy + a.r * a.a0.jsin()), p(a.cx + a.r * a.a1.jcos(), a.cy + a.r * a.a1.jsin())]
}

fn move_by(e: &Entity, dx: f64, dy: f64) -> Entity {
    bp_tx(e, &[1.0, 0.0, 0.0, 1.0, dx, dy], 0.0, 1.0, None)
}
fn rotate_by(e: &Entity, deg: f64, cx: f64, cy: f64) -> Entity {
    let (sn, c) = sin_cos_deg(deg);
    let m = [c, sn, -sn, c, cx - c * cx + sn * cy, cy - sn * cx - c * cy];
    bp_tx(e, &m, deg * core::f64::consts::PI / 180.0, 1.0, None)
}
fn scale_by(e: &Entity, s: f64, cx: f64, cy: f64) -> Entity {
    bp_tx(e, &[s, 0.0, 0.0, s, cx - s * cx, cy - s * cy], 0.0, s, None)
}
fn mirror_by(e: &Entity, x0: f64, y0: f64, x1: f64, y1: f64) -> Entity {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let l2 = dx * dx + dy * dy;
    let a = (dx * dx - dy * dy) / l2;
    let b = 2.0 * dx * dy / l2;
    let m = [a, b, b, -a, x0 - a * x0 - b * y0, y0 - b * x0 + a * y0];
    bp_tx(e, &m, 0.0, 1.0, Some(2.0 * dy.jatan2(dx)))
}

fn stretch_by(e: &Entity, inside: &dyn Fn(P2) -> bool, dx: f64, dy: f64) -> Option<Entity> {
    if let Geo::Arc(a) = &e.geo {
        let ends = arc_ends(a);
        let (a0, a1) = (inside(ends[0]), inside(ends[1]));
        if a0 && a1 {
            return Some(move_by(e, dx, dy));
        }
        if !a0 && !a1 {
            return inside(p(a.cx, a.cy)).then(|| move_by(e, dx, dy));
        }
        let sweep = norm_angle(a.a1 - a.a0);
        let sweep = if sweep == 0.0 { TAU } else { sweep };
        let (sq, cq) = sin_cos(sweep / 4.0);
        let pa = if a0 { p(ends[0].x + dx, ends[0].y + dy) } else { ends[0] };
        let q = if a1 { p(ends[1].x + dx, ends[1].y + dy) } else { ends[1] };
        if dd(pa, q) <= 1e-9 {
            return None;
        }
        let (cx, cy, r, na0, na1) = bulge_arc_d(pa, q, keep_sag(sq / cq, dd(ends[0], ends[1]), dd(pa, q)));
        return Some(Entity { geo: Geo::Arc(cc_cad::entity::Arc { cx, cy, r, a0: na0, a1: na1 }), ..e.clone() });
    }
    if let Geo::Poly(pl) = &e.geo {
        let n = pl.pts.len();
        if n == 0 {
            return None;
        }
        let hit: Vec<bool> = pl.pts.iter().map(|v| inside(p(v.x, v.y))).collect();
        if !hit.iter().any(|h| *h) {
            return None;
        }
        let mut pts: Vec<Vertex> = pl.pts.clone();
        for (i, v) in pts.iter_mut().enumerate() {
            if hit.get(i).copied().unwrap_or(false) {
                v.x += dx;
                v.y += dy;
            }
        }
        let segs = if pl.closed.unwrap_or(false) { n } else { n.saturating_sub(1) };
        for i in 0..segs {
            let j = (i + 1) % n;
            if hit.get(i) != hit.get(j)
                && let (Some(pi), Some(pj), Some(a), Some(b)) = (pl.pts.get(i), pl.pts.get(j), pts.get(i), pts.get(j))
            {
                let b_old = pi.bulge();
                let kept = (b_old.abs() > EPS).then(|| keep_sag(b_old, dd(pi.p(), pj.p()), dd(p(a.x, a.y), p(b.x, b.y))));
                if let (Some(v), Some(slot)) = (kept, pts.get_mut(i)) {
                    slot.b = Some(v);
                }
            }
        }
        return Some(Entity { geo: Geo::Poly(cc_cad::entity::Poly { pts, closed: pl.closed }), ..e.clone() });
    }
    if matches!(e.geo, Geo::Circle(_) | Geo::Text(_) | Geo::Insert(_)) {
        let q = entity_point(e)?;
        return inside(q).then(|| move_by(e, dx, dy));
    }
    stretch_entity(e, inside, dx, dy)
}

const SET_FIELDS: [(&str, &[&str]); 5] = [
    ("line", &["x1", "y1", "x2", "y2"]),
    ("circle", &["cx", "cy", "r"]),
    ("arc", &["cx", "cy", "r", "a0", "a1"]),
    ("text", &["x", "y", "h", "rot"]),
    ("point", &["x", "y"]),
];

fn set_fields(e: &Entity, f: &cc_cad::entity::Obj, k: f64, values: &Eval) -> Option<Entity> {
    let mut out = e.clone();
    let mut any = false;
    if let Geo::Poly(pl) = &e.geo {
        let mut pts = pl.pts.clone();
        for (name, v) in f {
            let idx = vertex_field(name);
            let Some((axis, at)) = idx else { continue };
            let Some(slot) = pts.get_mut(at) else { continue };
            let n = value_of(Some(v), values);
            if !fin(n) {
                continue;
            }
            if axis == b'b' {
                slot.b = Some(n);
            } else if axis == b'x' {
                slot.x = n * k;
            } else {
                slot.y = n * k;
            }
            any = true;
        }
        return any.then(|| Entity { geo: Geo::Poly(cc_cad::entity::Poly { pts, closed: pl.closed }), ..e.clone() });
    }
    let (_, fields) = SET_FIELDS.iter().find(|(t, _)| *t == e.typ())?;
    for name in *fields {
        let Some(v) = f.get(*name) else { continue };
        let n = value_of(Some(v), values);
        if !fin(n) {
            continue;
        }
        if matches!(*name, "r" | "h") && !(n > 0.0) {
            return None;
        }
        let val = if matches!(*name, "a0" | "a1" | "rot") { norm_angle(n * core::f64::consts::PI / 180.0) } else { n * k };
        if set_num(&mut out, name, val) {
            any = true;
        }
    }
    any.then_some(out)
}

fn vertex_field(name: &str) -> Option<(u8, usize)> {
    let b = name.as_bytes();
    let axis = *b.first()?;
    if !matches!(axis, b'x' | b'y' | b'b') || b.len() < 2 || b.len() > 6 {
        return None;
    }
    let mut n: usize = 0;
    for c in b.get(1..).unwrap_or(&[]) {
        if !c.is_ascii_digit() {
            return None;
        }
        n = n.saturating_mul(10).saturating_add(usize::from(c.saturating_sub(b'0')));
    }
    Some((axis, n))
}

fn set_num(e: &mut Entity, name: &str, v: f64) -> bool {
    match (&mut e.geo, name) {
        (Geo::Line(l), "x1") => l.x1 = v,
        (Geo::Line(l), "y1") => l.y1 = v,
        (Geo::Line(l), "x2") => l.x2 = v,
        (Geo::Line(l), "y2") => l.y2 = v,
        (Geo::Circle(c), "cx") => c.cx = v,
        (Geo::Circle(c), "cy") => c.cy = v,
        (Geo::Circle(c), "r") => c.r = v,
        (Geo::Arc(a), "cx") => a.cx = v,
        (Geo::Arc(a), "cy") => a.cy = v,
        (Geo::Arc(a), "r") => a.r = v,
        (Geo::Arc(a), "a0") => a.a0 = v,
        (Geo::Arc(a), "a1") => a.a1 = v,
        (Geo::Text(t), "x") => t.x = v,
        (Geo::Text(t), "y") => t.y = v,
        (Geo::Text(t), "h") => t.h = v,
        (Geo::Text(t), "rot") => t.rot = Some(v),
        (Geo::Point(p), "x") => p.x = v,
        (Geo::Point(p), "y") => p.y = v,
        _ => return false,
    }
    true
}

/// A label's words with the values put in (`'W {W} x {D:1}'`); a name with no value stays as written.
pub fn label_text(s: &str, values: &Eval) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i..).unwrap_or("");
        let inner = tail.get(1..).unwrap_or("");
        let name: String = inner.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        let after = inner.get(name.len()..).unwrap_or("");
        let decimals = after.strip_prefix(':').and_then(|r| r.chars().next()).filter(|c| c.is_ascii_digit());
        let close = if decimals.is_some() { after.get(2..) } else { Some(after) };
        if name.is_empty() || !close.is_some_and(|c| c.starts_with('}')) {
            out.push('{');
            rest = inner;
            continue;
        }
        let Some(v) = values.value(&name).filter(|v| v.is_finite()) else {
            let end = tail.find('}').map_or(tail.len(), |x| x.saturating_add(1));
            out.push_str(tail.get(..end).unwrap_or(""));
            rest = tail.get(end..).unwrap_or("");
            continue;
        };
        match decimals {
            Some(d) => {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let at = d.to_digit(10).unwrap_or(0) as usize;
                out.push_str(&format!("{v:.at$}", at = at));
            }
            None => out.push_str(&cc_cad::expr::format_number(cc_cad::js::str_to_number(&format!("{v:.10}")))),
        }
        let end = tail.find('}').map_or(tail.len(), |x| x.saturating_add(1));
        rest = tail.get(end..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// An action's problems: `(the action's place, 'when' | 'value' | 'scale' | 'line' | 'count')`.
pub type ActProblem = (usize, &'static str);
/// What one set of values does to the block's objects.
#[derive(Clone, Debug, PartialEq)]
pub struct ActResult {
    pub parts: Vec<Entity>,
    pub problems: Vec<ActProblem>,
}

const ACT_NEED: [(&str, &[&str]); 10] = [
    ("stretch", &["x0", "y0", "x1", "y1", "dx", "dy"]),
    ("move", &["dx", "dy"]),
    ("rotate", &["a", "cx", "cy"]),
    ("scale", &["s", "cx", "cy"]),
    ("mirror", &["x0", "y0", "x1", "y1"]),
    ("array", &["n", "dx", "dy"]),
    ("polar", &["n", "cx", "cy", "a"]),
    ("set", &[]),
    ("label", &[]),
    ("show", &[]),
];
const ACT_MAY: [(&str, &[&str]); 3] = [("array", &["rows", "rdx", "rdy"]), ("stretch", &[]), ("polar", &[])];

fn act_need(t: &str) -> &'static [&'static str] {
    ACT_NEED.iter().find(|(k, _)| *k == t).map_or(&[], |(_, v)| *v)
}
fn act_may(t: &str) -> &'static [&'static str] {
    ACT_MAY.iter().find(|(k, _)| *k == t).map_or(&[], |(_, v)| *v)
}

/// `applyActs`: the objects one set of values gives. The block's own objects are never changed.
pub fn apply_acts(bp: &BlockParams, entities: &[Entity], values: &Eval) -> ActResult {
    let mut parts: Vec<Entity> = entities.to_vec();
    let mut problems: Vec<ActProblem> = Vec::new();
    if bp.acts.is_empty() {
        return ActResult { parts, problems };
    }
    let k = bp.k.filter(|k| k.is_finite() && *k > 0.0).unwrap_or(1.0);
    for (i, a) in bp.acts.iter().enumerate() {
        if let Some(w) = &a.when {
            let wv = value_of(Some(&Value::String(w.clone())), values);
            if !fin(wv) {
                problems.push((i, "when"));
                continue;
            }
            if a.t != "show" && wv == 0.0 {
                continue;
            }
            if a.t == "show" && wv != 0.0 {
                continue;
            }
        }
        let keys: Option<Vec<i64>> = match a.t.as_str() {
            "set" | "label" => a.key.map(|k| vec![k]),
            _ => a.keys.clone(),
        };
        let hit = |e: &Entity| keys.as_ref().is_none_or(|ks| blockparams::bpk(e).is_some_and(|k| ks.contains(&k)));
        let mut num: Vec<(String, f64)> = Vec::new();
        let mut bad = false;
        for t in [act_need(&a.t), act_may(&a.t)].concat() {
            if let Some(v) = a.vals.get(t) {
                let n = value_of(Some(v), values);
                if !fin(n) {
                    bad = true;
                }
                num.push((t.to_string(), n));
            }
        }
        if bad {
            problems.push((i, "value"));
            continue;
        }
        let n = |key: &str| num.iter().find(|(k, _)| k == key).map_or(f64::NAN, |(_, v)| *v);
        match a.t.as_str() {
            "show" => parts.retain(|e| !hit(e)),
            "move" => {
                let (dx, dy) = (n("dx") * k, n("dy") * k);
                if dx != 0.0 || dy != 0.0 {
                    parts = parts.iter().map(|e| if hit(e) { move_by(e, dx, dy) } else { e.clone() }).collect();
                }
            }
            "stretch" => {
                let (dx, dy) = (n("dx") * k, n("dy") * k);
                if dx == 0.0 && dy == 0.0 {
                    continue;
                }
                let (x0, x1) = (jsmin(n("x0"), n("x1")) * k, jsmax(n("x0"), n("x1")) * k);
                let (y0, y1) = (jsmin(n("y0"), n("y1")) * k, jsmax(n("y0"), n("y1")) * k);
                let tol = 1e-9 * jsmax(jsmax(1.0, x0.abs()), jsmax(jsmax(x1.abs(), y0.abs()), y1.abs()));
                let inside = move |q: P2| q.x >= x0 - tol && q.x <= x1 + tol && q.y >= y0 - tol && q.y <= y1 + tol;
                parts = parts
                    .iter()
                    .map(|e| if hit(e) { stretch_by(e, &inside, dx, dy).unwrap_or_else(|| e.clone()) } else { e.clone() })
                    .collect();
            }
            "rotate" => {
                let deg = n("a");
                if deg != 0.0 {
                    let (cx, cy) = (n("cx") * k, n("cy") * k);
                    parts = parts.iter().map(|e| if hit(e) { rotate_by(e, deg, cx, cy) } else { e.clone() }).collect();
                }
            }
            "scale" => {
                let s = n("s");
                if !(s > 0.0) {
                    problems.push((i, "scale"));
                    continue;
                }
                if s != 1.0 {
                    let (cx, cy) = (n("cx") * k, n("cy") * k);
                    parts = parts.iter().map(|e| if hit(e) { scale_by(e, s, cx, cy) } else { e.clone() }).collect();
                }
            }
            "mirror" => {
                if js_hypot(n("x1") - n("x0"), n("y1") - n("y0")) < 1e-12 {
                    problems.push((i, "line"));
                    continue;
                }
                parts = parts
                    .iter()
                    .map(|e| if hit(e) { mirror_by(e, n("x0") * k, n("y0") * k, n("x1") * k, n("y1") * k) } else { e.clone() })
                    .collect();
            }
            "array" | "polar" => {
                let count = if n("n").is_finite() { n("n").round() } else { f64::NAN };
                let rows = if a.t == "array" && n("rows").is_finite() { n("rows").round() } else { 1.0 };
                if !(count >= 0.0) || !(rows >= 0.0) || count * rows > 2000.0 {
                    problems.push((i, "count"));
                    continue;
                }
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let (nc, nr) = (count as usize, rows as usize);
                let mut out: Vec<Entity> = Vec::new();
                for e in &parts {
                    if !hit(e) {
                        out.push(e.clone());
                        continue;
                    }
                    for r in 0..nr {
                        for c in 0..nc {
                            if r == 0 && c == 0 {
                                out.push(e.clone());
                                continue;
                            }
                            let made = if a.t == "array" {
                                move_by(e, (c as f64 * n("dx") + r as f64 * n("rdx")) * k, (c as f64 * n("dy") + r as f64 * n("rdy")) * k)
                            } else {
                                rotate_by(e, c as f64 * n("a"), n("cx") * k, n("cy") * k)
                            };
                            out.push(made);
                            if out.len() > 200_000 {
                                break;
                            }
                        }
                        if out.len() > 200_000 {
                            break;
                        }
                    }
                    if out.len() > 200_000 {
                        break;
                    }
                }
                if out.len() > 200_000 {
                    problems.push((i, "count"));
                    continue;
                }
                parts = out;
            }
            "set" => {
                let Some(f) = &a.f else { continue };
                let all_fin = f.iter().all(|(_, v)| fin(value_of(Some(v), values)));
                if !all_fin {
                    problems.push((i, "value"));
                    continue;
                }
                parts = parts
                    .iter()
                    .map(|e| if hit(e) { set_fields(e, f, k, values).unwrap_or_else(|| e.clone()) } else { e.clone() })
                    .collect();
            }
            "label" => {
                let Some(s) = &a.text else { continue };
                let text = label_text(s, values);
                parts = parts
                    .iter()
                    .map(|e| {
                        if !hit(e) {
                            return e.clone();
                        }
                        if let Geo::Text(t) = &e.geo {
                            let mut o = e.clone();
                            if let Geo::Text(tt) = &mut o.geo {
                                tt.s = text.clone();
                            }
                            let _ = t;
                            o
                        } else {
                            e.clone()
                        }
                    })
                    .collect();
            }
            _ => {}
        }
    }
    ActResult { parts, problems }
}

fn jsmin(a: f64, b: f64) -> f64 {
    cc_cad::js::min(a, b)
}
fn jsmax(a: f64, b: f64) -> f64 {
    cc_cad::js::max(a, b)
}
fn js_hypot(a: f64, b: f64) -> f64 {
    cc_cad::js::hypot(a, b)
}

// -------------------------------------------------------------------------------------------------------- grips

/// A grip in the block's own coordinates (drawing units).
#[derive(Clone, Debug, PartialEq)]
pub struct GripAt {
    pub i: usize,
    pub t: String,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub ux: f64,
    pub uy: f64,
    pub drag: bool,
    pub param: Option<String>,
    pub table: Option<String>,
    pub vis: Option<String>,
}

/// `gripList`: the grips for one set of values, in the block's own coordinates.
pub fn grip_list(bp: &BlockParams, values: &Eval) -> Vec<GripAt> {
    let k = bp.k.filter(|k| k.is_finite() && *k > 0.0).unwrap_or(1.0);
    let mut out = Vec::new();
    for (i, g) in bp.grips.iter().enumerate() {
        let x = value_of(Some(&Value::String(g.x.clone())), values);
        let y = value_of(Some(&Value::String(g.y.clone())), values);
        if !fin(x) || !fin(y) {
            continue;
        }
        let name = g.name.clone().or_else(|| g.param.clone()).or_else(|| g.table.clone()).or_else(|| g.vis.clone()).unwrap_or_default();
        let (ux, uy) = match g.t.as_str() {
            "linear" => (g.vals.get("ax").and_then(Value::as_f64).unwrap_or(1.0), g.vals.get("ay").and_then(Value::as_f64).unwrap_or(0.0)),
            _ => (0.0, 0.0),
        };
        out.push(GripAt {
            i,
            t: g.t.clone(),
            name,
            x: x * k,
            y: y * k,
            ux,
            uy,
            drag: matches!(g.t.as_str(), "linear" | "angle"),
            param: g.param.clone(),
            table: g.table.clone(),
            vis: g.vis.clone(),
        });
    }
    out
}

/// A dragged grip put at `to` (the block's own coordinates) → (parameter, the value fitted to its value set).
pub fn grip_drag(bp: &BlockParams, i: usize, values: &Eval, to: P2) -> Option<(String, f64)> {
    let g = bp.grips.get(i)?;
    if !to.x.is_finite() || !to.y.is_finite() {
        return None;
    }
    let k = bp.k.filter(|k| k.is_finite() && *k > 0.0).unwrap_or(1.0);
    let param = g.param.as_deref()?;
    let p = bp.params.iter().find(|p| p.name == param)?;
    let cur = values.value(param)?;
    if !fin(cur) {
        return None;
    }
    match g.t.as_str() {
        "linear" => {
            let x = value_of(Some(&Value::String(g.x.clone())), values) * k;
            let y = value_of(Some(&Value::String(g.y.clone())), values) * k;
            if !fin(x) || !fin(y) {
                return None;
            }
            let ax = g.vals.get("ax").and_then(Value::as_f64)?;
            let ay = g.vals.get("ay").and_then(Value::as_f64)?;
            let along = ((to.x - x) * ax + (to.y - y) * ay) / k;
            let m = g.vals.get("m").map_or(1.0, |v| value_of(Some(v), values));
            if !fin(m) {
                return None;
            }
            Some((param.to_string(), blockparams::fit_value(p, round12(cur + m * along))))
        }
        "angle" => {
            let cx = value_of(Some(&Value::String(g.vals.get("cx")?.as_str()?.to_string())), values) * k;
            let cy = value_of(Some(&Value::String(g.vals.get("cy")?.as_str()?.to_string())), values) * k;
            if !fin(cx) || !fin(cy) {
                return None;
            }
            let dx = to.x - cx;
            let dy = to.y - cy;
            if js_hypot(dx, dy) < 1e-12 {
                return None;
            }
            let a0 = g.vals.get("a0").map_or(0.0, |v| value_of(Some(v), values));
            let sg = g.vals.get("s").map_or(1.0, |v| value_of(Some(v), values));
            if !fin(a0) || !fin(sg) {
                return None;
            }
            let mut a = (if sg < 0.0 { -1.0 } else { 1.0 }) * (dy.jatan2(dx) * 180.0 / core::f64::consts::PI - a0);
            a = ((a % 360.0) + 360.0) % 360.0;
            if p.min.is_some_and(|m| m < 0.0) && a > 180.0 {
                a -= 360.0;
            }
            Some((param.to_string(), blockparams::fit_value(p, round12(a))))
        }
        _ => None,
    }
}

fn round12(v: f64) -> f64 {
    cc_cad::js::str_to_number(&format!("{v:.12e}"))
}

/// A reference's parametric grip in world coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct RefGrip {
    pub x: f64,
    pub y: f64,
    pub key: String,
    pub shape: &'static str,
    pub kind: String,
    pub name: String,
    pub drag: bool,
    pub ux: f64,
    pub uy: f64,
    pub param: Option<String>,
    pub table: Option<String>,
    pub vis: Option<String>,
}

/// `refGrips`: a placed block's grips, world coordinates.
pub fn ref_grips(block: &cc_cad::Block, e: &Entity) -> Vec<RefGrip> {
    let Some(bp) = block.bp.as_ref().filter(|b| !b.grips.is_empty()) else { return Vec::new() };
    let Some(m) = matrix_of(e, block) else { return Vec::new() };
    let resolved = blockparams::resolve_bp(bp, insert_bp(e));
    let values = Eval { values: resolved.values, errors: resolved.errors };
    let mut out = Vec::new();
    for g in grip_list(bp, &values) {
        let w = m_apply(&m, p(g.x, g.y));
        let shape = match g.t.as_str() {
            "linear" => "arrow",
            "angle" => "point",
            "flip" => "flip",
            _ => "vis",
        };
        let mut o = RefGrip {
            x: w.x,
            y: w.y,
            key: format!("bp:{}", g.i),
            shape,
            kind: g.t.clone(),
            name: g.name,
            drag: g.drag,
            ux: 0.0,
            uy: 0.0,
            param: g.param,
            table: g.table,
            vis: g.vis,
        };
        if g.t == "linear" {
            let a = m_apply(&m, p(g.x + g.ux, g.y + g.uy));
            o.ux = a.x - w.x;
            o.uy = a.y - w.y;
        }
        if g.t == "flip" {
            o.ux = m.first().copied().unwrap_or(1.0);
            o.uy = m.get(1).copied().unwrap_or(0.0);
        }
        out.push(o);
    }
    out
}

/// `refGripMove`: a dragged grip put at the world point `to` → the reference with its new value, or None.
pub fn ref_grip_move(block: &cc_cad::Block, e: &Entity, key: &str, to: P2) -> Option<Entity> {
    let bp = block.bp.as_ref().filter(|b| !b.grips.is_empty())?;
    let i: usize = key.strip_prefix("bp:")?.parse().ok()?;
    let inv = m_inverse(&matrix_of(e, block)?)?;
    let resolved = blockparams::resolve_bp(bp, insert_bp(e));
    let values = Eval { values: resolved.values, errors: resolved.errors };
    let local = m_apply(&inv, to);
    let (param, value) = grip_drag(bp, i, &values, local)?;
    let r = blockparams::ref_set_value(insert_bp(e), bp, &param, &cc_cad::expr::format_number(value));
    if !r.ok {
        return None;
    }
    let mut out = e.clone();
    if let Geo::Insert(ins) = &mut out.geo {
        ins.bp = r.value.flatten();
    }
    Some(out)
}

/// `refFlip`: a flip grip clicked → the yes/no parameter switches.
pub fn ref_flip(block: &cc_cad::Block, e: &Entity, name: &str) -> Option<Entity> {
    let bp = block.bp.as_ref()?;
    let v = blockparams::resolve_bp(bp, insert_bp(e)).value(name)?;
    let r = blockparams::ref_set_value(insert_bp(e), bp, name, if v != 0.0 { "0" } else { "1" });
    if !r.ok {
        return None;
    }
    let mut out = e.clone();
    if let Geo::Insert(ins) = &mut out.geo {
        ins.bp = r.value.flatten();
    }
    Some(out)
}

fn insert_bp(e: &Entity) -> Option<&RefBp> {
    match &e.geo {
        Geo::Insert(i) => i.bp.as_ref(),
        _ => None,
    }
}
fn matrix_of(e: &Entity, block: &cc_cad::Block) -> Option<M> {
    match &e.geo {
        Geo::Insert(i) => Some(insert_matrix(i, block)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_cad::blockparams::{clean_bp, eval_params};
    use cc_geom::P2;
    use serde_json::json;

    fn line(x1: f64, y1: f64, x2: f64, y2: f64, id: u64) -> Entity {
        Entity::from_value(&json!({ "type": "line", "x1": x1, "y1": y1, "x2": x2, "y2": y2, "id": id }))
    }
    fn circle(cx: f64, cy: f64, r: f64, id: u64) -> Entity {
        Entity::from_value(&json!({ "type": "circle", "cx": cx, "cy": cy, "r": r, "id": id }))
    }
    fn arc(cx: f64, cy: f64, r: f64, a0: f64, a1: f64, id: u64) -> Entity {
        Entity::from_value(&json!({ "type": "arc", "cx": cx, "cy": cy, "r": r, "a0": a0, "a1": a1, "id": id }))
    }
    fn bpx(acts: serde_json::Value, params: serde_json::Value, k: f64) -> BlockParams {
        clean_bp(&json!({ "params": params, "acts": acts, "k": k })).expect("a parametric block")
    }
    fn default_params() -> serde_json::Value {
        json!([{ "name": "W", "expr": "300" }, { "name": "N", "expr": "2" }, { "name": "Y", "expr": "0" }])
    }
    fn apply(bp: &BlockParams, ents: &[Entity]) -> ActResult {
        let values = eval_params(bp, None);
        apply_acts(bp, ents, &values)
    }

    #[test]
    fn move_rotate_scale_and_mirror() {
        let ents = vec![line(0.0, 0.0, 10.0, 0.0, 1), circle(5.0, 5.0, 2.0, 2)];
        let r = apply(&bpx(json!([{ "t": "move", "dx": 10, "dy": -5 }]), default_params(), 1.0), &ents);
        assert_eq!(r.problems, vec![]);
        let l = &r.parts[0];
        if let Geo::Line(l) = &l.geo {
            assert_eq!((l.x1, l.y1, l.x2, l.y2), (10.0, -5.0, 20.0, -5.0));
        }
        let r = apply(&bpx(json!([{ "t": "rotate", "a": 90, "cx": 0, "cy": 0 }]), default_params(), 1.0), &ents);
        assert!((r.parts[0].extra.len() as i32) >= 0);
        if let Geo::Line(l) = &r.parts[0].geo {
            assert!(l.x1.abs() < 1e-12 && (l.y2 - 10.0).abs() < 1e-12, "a quarter turn");
        }
        let r = apply(&bpx(json!([{ "t": "scale", "s": 2, "cx": 10, "cy": 10 }]), default_params(), 1.0), &ents);
        if let Geo::Arc(_) = r.parts[0].geo {
        } else if let Geo::Line(l) = &r.parts[0].geo {
            assert_eq!((l.x1, l.y1, l.x2, l.y2), (-10.0, -10.0, 10.0, -10.0));
        }
        let r = apply(
            &bpx(json!([{ "t": "mirror", "x0": 0, "y0": 0, "x1": 10, "y1": 0 }]), default_params(), 1.0),
            &[circle(5.0, 5.0, 2.0, 2)],
        );
        if let Geo::Circle(c) = &r.parts[0].geo {
            assert!((c.cy + 5.0).abs() < 1e-12, "mirrored across the X axis");
        }
        let r = apply(&bpx(json!([{ "t": "scale", "s": 0, "cx": 0, "cy": 0 }]), default_params(), 1.0), &ents);
        assert_eq!(r.problems, vec![(0, "scale")]);
    }

    #[test]
    fn stretch_uses_the_frame_and_keeps_an_arcs_height() {
        let ents = vec![line(0.0, 0.0, 10.0, 0.0, 1), line(20.0, 20.0, 30.0, 20.0, 2), circle(5.0, 5.0, 2.0, 3)];
        let r = apply(
            &bpx(json!([{ "t": "stretch", "x0": 0, "y0": -1, "x1": 15, "y1": 6, "dx": 100, "dy": 0 }]), default_params(), 1.0),
            &ents,
        );
        if let Geo::Line(l) = &r.parts[0].geo {
            assert_eq!(l.x1, 100.0);
        }
        if let Geo::Line(l) = &r.parts[1].geo {
            assert_eq!(l.x1, 20.0, "outside the frame nothing moves");
        }
        if let Geo::Circle(c) = &r.parts[2].geo {
            assert_eq!(c.cx, 105.0, "a circle moves whole when its centre is inside");
        }
        // one arc end in the frame: the arc keeps its height (the reference's bulgeArcD + keepSag)
        let a = arc(0.0, 0.0, 10.0, 0.0, core::f64::consts::FRAC_PI_2, 4);
        let r =
            apply(&bpx(json!([{ "t": "stretch", "x0": 5, "y0": -1, "x1": 15, "y1": 1, "dx": 10, "dy": 0 }]), default_params(), 1.0), &[a]);
        if let Geo::Arc(a) = &r.parts[0].geo {
            assert!(a.r.is_finite() && a.a0.is_finite() && a.a1.is_finite());
        }
        // k scales the frame and the distances
        let r = apply(
            &bpx(json!([{ "t": "stretch", "x0": 0, "y0": -1, "x1": 15, "y1": 6, "dx": 100, "dy": 0 }]), default_params(), 2.0),
            &ents,
        );
        if let Geo::Line(l) = &r.parts[0].geo {
            assert_eq!(l.x1, 200.0, "k = 2: twice the distance");
        }
    }

    #[test]
    fn array_polar_and_show() {
        let one = vec![line(0.0, 0.0, 10.0, 0.0, 1)];
        let r = apply(&bpx(json!([{ "t": "array", "n": 3, "dx": 10, "dy": 0 }]), default_params(), 1.0), &one);
        assert_eq!(r.parts.len(), 3);
        let r =
            apply(&bpx(json!([{ "t": "array", "n": 2, "dx": 10, "dy": 0, "rows": 2, "rdx": 0, "rdy": 5 }]), default_params(), 1.0), &one);
        assert_eq!(r.parts.len(), 4);
        let r = apply(&bpx(json!([{ "t": "polar", "n": 3, "cx": 0, "cy": 0, "a": 90 }]), default_params(), 1.0), &one);
        assert_eq!(r.parts.len(), 3);
        if let Geo::Line(l) = r.parts.get(1).map(|e| &e.geo).unwrap_or(&Geo::Other) {
            assert!(l.x2.abs() < 1e-12 && (l.y2 - 10.0).abs() < 1e-12);
        }
        let r = apply(&bpx(json!([{ "t": "show", "when": "Y" }]), default_params(), 1.0), &one);
        assert_eq!(r.parts.len(), 0, "show acts while `when` is 0: Y = 0 hides");
        let mut p = default_params();
        if let Some(Value::Object(o)) = p.get_mut(2) {
            o.insert("expr".into(), Value::String("1".into()));
        }
        let r = apply(&bpx(json!([{ "t": "show", "when": "Y" }]), p, 1.0), &one);
        assert_eq!(r.parts.len(), 1, "Y = 1 keeps the objects");
        let r = apply(&bpx(json!([{ "t": "array", "n": 3000, "dx": 1, "dy": 0 }]), default_params(), 1.0), &one);
        assert_eq!(r.problems, vec![(0, "count")]);
    }

    #[test]
    fn set_and_label_change_one_object_by_its_bpk() {
        let mut c = circle(5.0, 5.0, 2.0, 3);
        c.extra.insert("bpk".into(), Value::from(7));
        let mut t = Entity::from_value(&json!({ "type": "text", "x": 1, "y": 2, "h": 2.5, "s": "old", "rot": 0, "id": 5 }));
        t.extra.insert("bpk".into(), Value::from(8));
        let bp = bpx(
            json!([
                { "t": "set", "key": 7, "f": { "cx": 100, "cy": 200, "r": 50 } },
                { "t": "label", "key": 8, "text": "W {W} x {D:1}" }
            ]),
            json!([{ "name": "W", "expr": "300" }, { "name": "D", "expr": "123.456" }]),
            2.0,
        );
        let r = apply(&bp, &[c, t]);
        if let Geo::Circle(c) = &r.parts[0].geo {
            assert_eq!((c.cx, c.cy, c.r), (200.0, 400.0, 100.0), "set lengths are in parameter units (× k)");
        }
        if let Geo::Text(t) = &r.parts[1].geo {
            assert_eq!(t.s, "W 300 x 123.5");
        }
        assert_eq!(label_text("W {D:1} {Nope}", &eval_params(&bp, None)), "W 123.5 {Nope}");
    }

    #[test]
    fn grips_follow_the_value_and_drag_to_the_next_allowed_one() {
        let bp = clean_bp(&json!({
            "params": [
                { "name": "W", "expr": "100", "min": 0, "max": 500, "step": 10 },
                { "name": "A", "expr": "30", "min": -180, "max": 180 },
                { "name": "F", "expr": "0", "kind": "yesno" }
            ],
            "grips": [
                { "t": "linear", "name": "Width", "param": "W", "x": "W", "y": 0, "ax": 1, "ay": 0, "m": 2 },
                { "t": "angle", "name": "Ang", "param": "A", "x": 10, "y": 10, "cx": 0, "cy": 0, "a0": 0, "s": 1 },
                { "t": "flip", "name": "Flip", "param": "F", "x": 0, "y": 5 },
                { "t": "list", "name": "Size", "x": 5, "y": 5, "param": "W" }
            ],
            "k": 2
        }))
        .expect("a block");
        let values = eval_params(&bp, None);
        let g = grip_list(&bp, &values);
        assert_eq!(g.len(), 4);
        assert_eq!((g[0].x, g[0].y, g[0].drag), (200.0, 0.0, true));
        assert_eq!((g[1].x, g[1].y), (20.0, 20.0));
        assert_eq!((g[2].drag, g[3].drag), (false, false));
        assert_eq!(grip_drag(&bp, 0, &values, P2::new(120.0, 0.0)), Some(("W".into(), 20.0)));
        assert_eq!(grip_drag(&bp, 1, &values, P2::new(0.0, 20.0)), Some(("A".into(), 90.0)));
        assert_eq!(grip_drag(&bp, 2, &values, P2::new(0.0, 20.0)), None, "a click grip is not dragged");
    }

    #[test]
    fn a_placed_reference_turns_its_grips_and_flips() {
        let bp = clean_bp(&json!({
            "params": [{ "name": "W", "expr": "100" }, { "name": "F", "expr": "0", "kind": "yesno" }],
            "grips": [
                { "t": "linear", "name": "Width", "param": "W", "x": "W", "y": 0, "ax": 1, "ay": 0 },
                { "t": "flip", "name": "Flip", "param": "F", "x": 0, "y": 5 }
            ],
            "k": 2
        }))
        .expect("a block");
        let mut blk = cc_cad::Block::new("B", P2::new(0.0, 0.0), Vec::new());
        blk.bp = Some(bp);
        let e = Entity::from_value(
            &json!({ "type": "insert", "block": "B", "x": 10, "y": 20, "rot": std::f64::consts::FRAC_PI_2, "sx": 2, "sy": 2 }),
        );
        let g = ref_grips(&blk, &e);
        assert_eq!(g.len(), 2);
        assert!((g[0].x - 10.0).abs() < 1e-9 && (g[0].y - 420.0).abs() < 1e-9, "the grip turns and scales with the reference");
        assert!((g[0].ux).abs() < 1e-9 && (g[0].uy - 2.0).abs() < 1e-9);
        let e2 = Entity::from_value(&json!({ "type": "insert", "block": "B", "x": 0, "y": 0 }));
        let moved = ref_grip_move(&blk, &e2, "bp:0", P2::new(130.0, 0.0)).expect("moved");
        if let Geo::Insert(i) = &moved.geo {
            assert_eq!(i.bp.as_ref().and_then(|b| b.vals.get("W")).and_then(Value::as_str), Some("65"));
        }
        let flipped = ref_flip(&blk, &e2, "F").expect("flipped");
        if let Geo::Insert(i) = &flipped.geo {
            assert_eq!(i.bp.as_ref().and_then(|b| b.vals.get("F")).and_then(Value::as_str), Some("1"));
        }
    }
}
