//! dims-ors.js `planDimSpace` (CadCraft 0.12.1, 1.0 ORS.6): even spacing between parallel linear / aligned
//! dimensions, or angular / arc length dimensions about one vertex.
//!
//! The base dimension stays where it is; the others line up at 1, 2, 3 … × spacing from it, in the order they are in
//! now, on the side each is on. `0` puts them in line with the base; `Auto` is twice the base's text height
//! (`2 * txt * scale`). The per-side order is by distance from the base, which is the order the reference keeps.

#[allow(unused_imports)]
use core::cmp::Ordering;

use crate::dimstyle::full;
use crate::geom::{angle_of, dist, f, polar};
use crate::jsmath::JsMath;
use cc_cad::entity::{Dim, Entity, Geo};
use cc_cad::js;
use cc_geom::P2;

/// What the DIMSPACE prompt answered: a distance, or the default twice the text height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spacing {
    Auto,
    Value(f64),
}

/// One dimension the plan moves, and where its `loc` goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spaced {
    pub id: u64,
    pub loc: P2,
}

fn dim_of(e: &Entity) -> Option<&Dim> {
    if let Geo::Dim(d) = &e.geo { Some(d) } else { None }
}

/// `lineAngle(d)`: the angle of an aligned dimension's points, else its `rot` (`d.rot || 0`).
fn line_angle(d: &Dim) -> f64 {
    if d.kind() == "aligned" {
        match (d.p1, d.p2) {
            (Some(a), Some(b)) => angle_of(a, b),
            _ => f64::NAN,
        }
    } else {
        js::or(d.rot, 0.0)
    }
}

/// `parallel(a, b)`: `Math.abs(Math.sin(a - b)) < 1e-6`.
fn parallel(a: f64, b: f64) -> bool {
    (a - b).jsin().abs() < 1e-6
}

/// `planDimSpace(base, dims, spacing)` → where each other dimension's `loc` goes, in the order the reference moves
/// them, or None when the base kind or the spacing is not one the command takes.
///
/// A row whose `loc` (or, for an angular base, `c`) a hostile file left out is skipped rather than trusted, where the
/// reference would throw; the dimensions a command passes in always have them.
pub fn plan_dim_space(base: &Entity, dims: &[Entity], spacing: Spacing) -> Option<Vec<Spaced>> {
    let b = dim_of(base)?;
    let st = full(b.st.as_ref());
    let d = match spacing {
        Spacing::Auto => 2.0 * st.n("txt") * st.or("scale", 1.0),
        Spacing::Value(v) => v,
    };
    if !(d.is_finite() && d >= 0.0) {
        return None;
    }
    match b.kind() {
        "linear" | "aligned" => {
            let bl = b.loc?;
            let r = line_angle(b);
            let n = P2::new(-r.jsin(), r.jcos());
            let mut rows: Vec<(u64, P2, f64)> = Vec::new();
            for e in dims {
                if e.id == base.id {
                    continue;
                }
                let Some(ed) = dim_of(e) else { continue };
                if !matches!(ed.kind(), "linear" | "aligned") || !parallel(line_angle(ed), r) {
                    continue;
                }
                let (Some(el), Some(id)) = (ed.loc, e.id) else { continue };
                let o = (el.x - bl.x) * n.x + (el.y - bl.y) * n.y;
                rows.push((id, el, o));
            }
            let mut out: Vec<Spaced> = Vec::new();
            for sg in [1.0, -1.0] {
                let mut side: Vec<&(u64, P2, f64)> = rows.iter().filter(|(_, _, o)| if sg > 0.0 { *o >= 0.0 } else { *o < 0.0 }).collect();
                side.sort_by(|a, b| a.2.abs().partial_cmp(&b.2.abs()).unwrap_or(Ordering::Equal));
                for (i, (id, el, o)) in side.into_iter().enumerate() {
                    let want = sg * d * f(i.saturating_add(1));
                    let mv = (if d == 0.0 { 0.0 } else { want }) - o;
                    out.push(Spaced { id: *id, loc: P2::new(el.x + n.x * mv, el.y + n.y * mv) });
                }
            }
            Some(out)
        }
        "angular" | "arc" => {
            let bc = b.c?;
            let bl = b.loc?;
            let r0 = dist(bc, bl);
            let mut rows: Vec<(u64, P2, P2, f64)> = Vec::new();
            for e in dims {
                if e.id == base.id {
                    continue;
                }
                let Some(ed) = dim_of(e) else { continue };
                if ed.kind() != b.kind() {
                    continue;
                }
                let (Some(ec), Some(el), Some(id)) = (ed.c, ed.loc, e.id) else { continue };
                if dist(ec, bc) <= 1e-6 * js::max(1.0, r0) {
                    rows.push((id, ec, el, dist(ec, el) - r0));
                }
            }
            let mut out: Vec<Spaced> = Vec::new();
            for sg in [1.0, -1.0] {
                let mut side: Vec<&(u64, P2, P2, f64)> =
                    rows.iter().filter(|(_, _, _, o)| if sg > 0.0 { *o >= 0.0 } else { *o < 0.0 }).collect();
                side.sort_by(|a, b| a.3.abs().partial_cmp(&b.3.abs()).unwrap_or(Ordering::Equal));
                for (i, (id, ec, el, _)) in side.into_iter().enumerate() {
                    let rr = js::max(r0 + (if d == 0.0 { 0.0 } else { sg * d * f(i.saturating_add(1)) }), 1e-9);
                    out.push(Spaced { id: *id, loc: polar(*ec, angle_of(*ec, *el), rr) });
                }
            }
            Some(out)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_cad::pt;
    use serde_json::{Map, Value, json};

    fn dim(id: u64, kind: &str, p1: P2, p2: Option<P2>, c: Option<P2>, loc: P2, rot: Option<f64>) -> Entity {
        let mut m = Map::new();
        m.insert("type".into(), json!("dim"));
        m.insert("layer".into(), json!("0"));
        m.insert("kind".into(), json!(kind));
        m.insert("id".into(), json!(id));
        m.insert("p1".into(), pt(p1));
        m.insert("loc".into(), pt(loc));
        m.insert("text".into(), json!(""));
        if let Some(p2) = p2 {
            m.insert("p2".into(), pt(p2));
        }
        if let Some(c) = c {
            m.insert("c".into(), pt(c));
        }
        if let Some(r) = rot {
            m.insert("rot".into(), json!(r));
        }
        Entity::from_value(&Value::Object(m))
    }
    fn linear(id: u64, y: f64) -> Entity {
        dim(id, "linear", P2::new(0.0, 0.0), Some(P2::new(100.0, 0.0)), None, P2::new(0.0, y), Some(0.0))
    }
    fn with_st(mut e: Entity, st: Value) -> Entity {
        if let Geo::Dim(d) = &mut e.geo {
            d.st = st.as_object().cloned();
        }
        e
    }
    fn angular(id: u64, r: f64) -> Entity {
        let a = std::f64::consts::FRAC_PI_4;
        dim(id, "angular", P2::new(10.0, 0.0), Some(P2::new(0.0, 10.0)), Some(P2::new(0.0, 0.0)), P2::new(r * a.cos(), r * a.sin()), None)
    }

    #[test]
    fn parallel_linear_dimensions_step_away_from_the_base_by_the_spacing() {
        let base = linear(1, 20.0);
        let rows = [linear(2, 40.0), linear(3, 10.0), linear(4, -10.0), linear(5, 60.0)];
        let plan = plan_dim_space(&base, &rows, Spacing::Value(5.0)).expect("a plan");
        // the + side first (nearest first), then the - side
        assert_eq!(
            plan.iter().map(|m| (m.id, m.loc)).collect::<Vec<_>>(),
            [(2, P2::new(0.0, 25.0)), (5, P2::new(0.0, 30.0)), (3, P2::new(0.0, 15.0)), (4, P2::new(0.0, 10.0)),]
        );
    }

    #[test]
    fn auto_is_twice_the_text_height_and_zero_lines_them_up() {
        let base = linear(1, 20.0);
        let rows = [linear(2, 40.0)];
        // 2.5 default → 5
        let plan = plan_dim_space(&base, &rows, Spacing::Auto).expect("a plan");
        assert_eq!(plan, vec![Spaced { id: 2, loc: P2::new(0.0, 25.0) }]);
        // a style's own text height and scale: 2 × 4 × 2 = 16, so the row 20 above the base lands 16 above it
        let scaled = with_st(linear(1, 20.0), json!({ "txt": 4.0, "scale": 2.0 }));
        let plan = plan_dim_space(&scaled, &rows, Spacing::Auto).expect("a plan");
        assert_eq!(plan, vec![Spaced { id: 2, loc: P2::new(0.0, 36.0) }]);
        // 0 puts every row in line with the base
        let plan = plan_dim_space(&base, &rows, Spacing::Value(0.0)).expect("a plan");
        assert_eq!(plan, vec![Spaced { id: 2, loc: P2::new(0.0, 20.0) }]);
    }

    #[test]
    fn only_parallel_linear_aligned_rows_of_the_kind_are_spaced() {
        let base = linear(1, 20.0);
        let rotated = dim(9, "linear", P2::new(0.0, 0.0), Some(P2::new(100.0, 0.0)), None, P2::new(0.0, 40.0), Some(1.0));
        let radius = dim(8, "radius", P2::new(10.0, 0.0), None, Some(P2::new(0.0, 0.0)), P2::new(20.0, 0.0), None);
        let rows = [linear(2, 40.0), rotated, radius.clone()];
        let plan = plan_dim_space(&base, &rows, Spacing::Value(5.0)).expect("a plan");
        assert_eq!(plan, vec![Spaced { id: 2, loc: P2::new(0.0, 25.0) }]);
        // a base kind DIMSPACE does not take, and a spacing that is not a distance
        assert_eq!(plan_dim_space(&radius, &rows, Spacing::Value(5.0)), None);
        assert_eq!(plan_dim_space(&base, &rows, Spacing::Value(-1.0)), None);
        assert_eq!(plan_dim_space(&base, &rows, Spacing::Value(f64::NAN)), None);
    }

    #[test]
    fn angular_dimensions_space_by_radius_about_the_shared_vertex() {
        let base = angular(1, 10.0);
        let rows = [angular(2, 20.0), angular(3, 5.0), angular(4, 5.0)];
        let plan = plan_dim_space(&base, &rows, Spacing::Value(4.0)).expect("a plan");
        let want = [(2, 14.0f64), (3, 6.0), (4, 2.0)];
        assert_eq!(plan.len(), 3);
        for (m, (id, r)) in plan.iter().zip(want) {
            assert_eq!(m.id, id);
            assert!((dist(P2::new(0.0, 0.0), m.loc) - r).abs() < 1e-9, "{} at radius {}", m.id, dist(P2::new(0.0, 0.0), m.loc));
        }
        // auto: 2 × 2.5 × 1 = 5, so the far row lands at 15
        let plan = plan_dim_space(&base, &[angular(2, 20.0)], Spacing::Auto).expect("a plan");
        assert!((dist(P2::new(0.0, 0.0), plan[0].loc) - 15.0).abs() < 1e-9);
        // a different kind is not moved by an angular base
        assert_eq!(plan_dim_space(&base, &[linear(2, 40.0)], Spacing::Value(4.0)), Some(Vec::new()));
    }
}
