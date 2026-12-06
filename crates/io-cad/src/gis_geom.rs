//! `gis-geom.js` — GIS feature geometry as the readers make it: a point, a line's parts, or polygons with their holes,
//! and the ring rules shapefiles use (clockwise outer, counter-clockwise holes).

use serde_json::{Map, Value};

/// One position: `[x, y]` or `[x, y, z]`, as the file gave it.
pub type Pos = Vec<f64>;

/// A feature's geometry, in the reference's shape.
#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    Pt(Pos),
    Ln(Vec<Vec<Pos>>),
    Pg(Vec<Vec<Vec<Pos>>>),
}

impl Geom {
    /// The single-letter kind the reference uses: `pt`, `ln`, `pg`.
    pub fn kind(&self) -> &'static str {
        match self {
            Geom::Pt(_) => "pt",
            Geom::Ln(_) => "ln",
            Geom::Pg(_) => "pg",
        }
    }
    pub fn has_z(&self) -> bool {
        match self {
            Geom::Pt(p) => p.len() > 2,
            Geom::Ln(parts) => parts.iter().any(|p| p.iter().any(|q| q.len() > 2)),
            Geom::Pg(polys) => polys.iter().any(|poly| poly.iter().any(|r| r.iter().any(|q| q.len() > 2))),
        }
    }
}

/// A feature: its geometry (None = no location) and its attributes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feature {
    pub g: Option<Geom>,
    pub p: Map<String, Value>,
}

/// An attribute field and the type its values have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub ty: String,
}

/// One layer of a source (one geometry kind of a GeoJSON file, or one shapefile).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    pub name: String,
    pub geom: String,
    pub has_z: bool,
    pub fields: Vec<Field>,
    pub features: Vec<Feature>,
    pub notes: Vec<String>,
    /// the .prj text, when a shapefile set had one
    pub prj: Option<String>,
}

/// `ringArea(r)`: counter-clockwise positive.
pub fn ring_area(r: &[Pos]) -> f64 {
    let mut a = 0.0;
    let n = r.len();
    for i in 0..n {
        let Some(p) = r.get(i) else { break };
        let Some(q) = r.get(i.wrapping_add(1).checked_rem(n).unwrap_or(0)) else { break };
        a += p.first().copied().unwrap_or(0.0) * q.get(1).copied().unwrap_or(0.0)
            - q.first().copied().unwrap_or(0.0) * p.get(1).copied().unwrap_or(0.0);
    }
    a / 2.0
}

/// `pointInRing(x, y, r)`.
pub fn point_in_ring(x: f64, y: f64, r: &[Pos]) -> bool {
    let mut inside = false;
    let n = r.len();
    if n == 0 {
        return false;
    }
    let mut j = n.saturating_sub(1);
    for i in 0..n {
        let (Some(a), Some(b)) = (r.get(i), r.get(j)) else { break };
        let (ax, ay) = (a.first().copied().unwrap_or(0.0), a.get(1).copied().unwrap_or(0.0));
        let (bx, by) = (b.first().copied().unwrap_or(0.0), b.get(1).copied().unwrap_or(0.0));
        if (ay > y) != (by > y) && x < ((bx - ax) * (y - ay)) / (by - ay) + ax {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// `closeRing(r)`: the first point repeated when the last is elsewhere.
pub fn close_ring(mut r: Vec<Pos>) -> Vec<Pos> {
    let same = match (r.first(), r.last()) {
        (Some(f), Some(l)) => f.first() == l.first() && f.get(1) == l.get(1),
        _ => true,
    };
    if !same && let Some(f) = r.first().cloned() {
        r.push(f);
    }
    r
}

/// `polygonsFromRings(rings)`: the shapefile rule (clockwise = outer, counter-clockwise = hole).
pub fn polygons_from_rings(rings: Vec<Vec<Pos>>) -> Vec<Vec<Vec<Pos>>> {
    let mut outers: Vec<Vec<Pos>> = Vec::new();
    let mut holes: Vec<Vec<Pos>> = Vec::new();
    for r in rings {
        if r.len() < 4 {
            continue;
        }
        if ring_area(&r) < 0.0 {
            outers.push(r);
        } else {
            holes.push(r);
        }
    }
    if outers.is_empty() {
        return holes
            .into_iter()
            .map(|mut h| {
                h.reverse();
                vec![h]
            })
            .collect();
    }
    struct P {
        o: Vec<Pos>,
        a: f64,
        holes: Vec<Vec<Pos>>,
    }
    let mut polys: Vec<P> = outers.into_iter().map(|o| P { a: ring_area(&o).abs(), o, holes: Vec::new() }).collect();
    for h in holes {
        let ha = ring_area(&h).abs();
        let mut best: Option<usize> = None;
        let h0 = h.first().cloned().unwrap_or_default();
        for (k, p) in polys.iter().enumerate() {
            if p.a >= ha
                && point_in_ring(h0.first().copied().unwrap_or(0.0), h0.get(1).copied().unwrap_or(0.0), &p.o)
                && best.is_none_or(|b| polys.get(b).is_some_and(|bp| p.a < bp.a))
            {
                best = Some(k);
            }
        }
        match best.and_then(|b| polys.get_mut(b)) {
            Some(p) => p.holes.push(h),
            None => {
                let mut o = h;
                o.reverse();
                polys.push(P { a: ha, o, holes: Vec::new() });
            }
        }
    }
    polys.into_iter().map(|p| std::iter::once(p.o).chain(p.holes).collect()).collect()
}
