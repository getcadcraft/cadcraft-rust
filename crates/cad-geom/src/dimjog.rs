//! dims-ors.js `curveUnder` / `joggedDimOf` (CadCraft 0.12.1, 1.0 ORS.6): DIMJOGGED's radius with a jog.
//!
//! A jogged radius is a radius drawn from a point on the curve when the true centre is off the sheet: its fields are
//! `{ kind: 'jogged', c, p1, p2, loc }` with `c` the **true** centre, `p1` the point on the curve the arrow points at,
//! `p2` the centre location shown instead ("centre location override") and `loc` where the jog sits. It measures the
//! true radius, `dist(c, p1)`, and is written like a radius (`R` before the value).
//!
//! The curve under a pick is the object itself (an arc, or a whole circle) or the arc segment of a polyline nearest the
//! pick. The drawing of the kind (arrow, the two runs and the jog, the text at the end of the first run) is in
//! [`crate::dims::dim_geometry`], from dimkinds.js `buildMore`.

#[allow(unused_imports)]
use crate::geom::{Blocks, TAU, angle_of, dist, norm_angle, polar, prims};
use cc_cad::entity::{Dim, Entity, Geo};
use cc_cad::js;
use cc_geom::P2;

/// The arc or circle under a pick: the object itself, or the arc segment of a polyline nearest the pick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub c: P2,
    pub r: f64,
    pub a0: f64,
    pub sweep: f64,
    /// a whole circle (`curveUnder`'s `full`): a jogged radius takes one, an arc length dimension does not
    pub full: bool,
}

/// `curveUnder(e, pick, blocks)`.
pub fn curve_under(e: &Entity, at: P2, blocks: Option<&Blocks>) -> Option<Curve> {
    match &e.geo {
        Geo::Arc(a) => Some(Curve {
            c: P2::new(a.cx, a.cy),
            r: a.r,
            a0: norm_angle(a.a0),
            sweep: js::or(Some(norm_angle(a.a1 - a.a0)), TAU),
            full: false,
        }),
        Geo::Circle(c) => Some(Curve { c: P2::new(c.cx, c.cy), r: c.r, a0: 0.0, sweep: TAU, full: true }),
        Geo::Poly(_) => {
            let mut best: Option<Curve> = None;
            let mut bd = f64::INFINITY;
            for q in prims(e, blocks) {
                if !matches!(q.k, crate::geom::K::A) || q.full {
                    continue;
                }
                let d = (dist(P2::new(q.cx, q.cy), at) - q.r).abs();
                if d < bd {
                    bd = d;
                    best = Some(Curve { c: P2::new(q.cx, q.cy), r: q.r, a0: norm_angle(q.a0), sweep: q.a1 - q.a0, full: false });
                }
            }
            best
        }
        _ => None,
    }
}

/// `joggedDimOf(e, pick, override, jog, blocks)`: a jogged radius of the curve under the pick, or None when there is
/// no curve (or its radius is nothing).
pub fn jogged_dim_of(e: &Entity, at: P2, over: P2, jog: P2, blocks: Option<&Blocks>) -> Option<Dim> {
    let k = curve_under(e, at, blocks)?;
    if !(k.r > 1e-12) {
        return None;
    }
    let a = if dist(k.c, at) > 1e-12 { angle_of(k.c, at) } else { k.a0 };
    Some(Dim { kind: Some("jogged".into()), c: Some(k.c), p1: Some(polar(k.c, a, k.r)), p2: Some(over), loc: Some(jog), ..Dim::default() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn circle() -> Entity {
        Entity::from_value(&json!({ "id": 1, "type": "circle", "layer": "0", "cx": 10, "cy": 20, "r": 5 }))
    }
    fn arc() -> Entity {
        Entity::from_value(
            &json!({ "id": 1, "type": "arc", "layer": "0", "cx": 0, "cy": 0, "r": 10, "a0": 0, "a1": std::f64::consts::FRAC_PI_2 }),
        )
    }
    fn poly() -> Entity {
        // the first segment bulges (b is the arc's bulge): one arc segment
        Entity::from_value(&json!({
            "id": 1, "type": "poly", "layer": "0",
            "pts": [{ "x": 0, "y": 0, "b": 0.5 }, { "x": 10, "y": 0 }, { "x": 20, "y": 0 }]
        }))
    }

    #[test]
    fn the_curve_under_a_pick_is_the_object_or_its_nearest_polyline_arc() {
        let c = curve_under(&circle(), P2::new(15.0, 20.0), None).expect("a circle");
        assert!(c.full && (c.r - 5.0).abs() < 1e-12 && (c.sweep - TAU).abs() < 1e-12);
        let a = curve_under(&arc(), P2::new(10.0, 0.0), None).expect("an arc");
        assert!(!a.full && (a.sweep - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        let p = curve_under(&poly(), P2::new(5.0, 3.0), None).expect("the bulge arc");
        assert!(!p.full && p.r > 0.0);
        // a line is not a curve
        let l = Entity::from_value(&json!({ "id": 2, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 10, "y2": 0 }));
        assert_eq!(curve_under(&l, P2::new(5.0, 0.0), None), None);
    }

    #[test]
    fn a_jogged_radius_keeps_the_true_centre_and_the_shown_one() {
        let d = jogged_dim_of(&circle(), P2::new(15.0, 20.0), P2::new(100.0, 100.0), P2::new(60.0, 60.0), None).expect("a jogged radius");
        assert_eq!(d.kind(), "jogged");
        assert_eq!(d.c, Some(P2::new(10.0, 20.0)));
        assert_eq!(d.p1, Some(P2::new(15.0, 20.0)));
        assert_eq!(d.p2, Some(P2::new(100.0, 100.0)));
        assert_eq!(d.loc, Some(P2::new(60.0, 60.0)));
        // a pick at the centre keeps the curve's start angle
        let e = arc();
        let d = jogged_dim_of(&e, P2::new(0.0, 0.0), P2::new(1.0, 1.0), P2::new(2.0, 2.0), None).expect("a jogged radius");
        assert_eq!(d.p1, Some(P2::new(10.0, 0.0)));
        // no curve under the pick, or a radius of nothing
        let l = Entity::from_value(&json!({ "id": 2, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 10, "y2": 0 }));
        assert_eq!(jogged_dim_of(&l, P2::new(5.0, 0.0), P2::new(0.0, 0.0), P2::new(0.0, 0.0), None), None);
        let blocks = Blocks::default();
        assert_eq!(
            jogged_dim_of(&circle(), P2::new(15.0, 20.0), P2::new(0.0, 0.0), P2::new(0.0, 0.0), Some(&blocks)),
            Some(Dim {
                kind: Some("jogged".into()),
                c: Some(P2::new(10.0, 20.0)),
                p1: Some(P2::new(15.0, 20.0)),
                p2: Some(P2::new(0.0, 0.0)),
                loc: Some(P2::new(0.0, 0.0)),
                ..Dim::default()
            })
        );
    }

    #[test]
    fn a_jogged_dimension_is_measured_and_written_like_a_radius() {
        let e = Entity::from_value(&json!({
            "type": "dim", "layer": "0", "kind": "jogged", "c": {"x": 0, "y": 0}, "p1": {"x": 10, "y": 0},
            "p2": {"x": 100, "y": 100}, "loc": {"x": 5, "y": 5}, "text": ""
        }));
        assert!((crate::dims::dim_measure(&e) - 10.0).abs() < 1e-12);
        assert_eq!(crate::dims::format_measure(&e, None), "R10");
        assert_eq!(crate::dims::dim_text(&e), "R10");
    }
}
