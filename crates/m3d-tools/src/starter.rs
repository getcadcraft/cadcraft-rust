//! The starter component library (starter.js, one for one): about thirty everyday things built from simple solids by
//! the kernel when picked — each part a group of its own inside the component, in metres, standing on z = 0 (or
//! lying on it for wall things, front toward blue). `build_starter(model, id, name)` makes the component definition
//! (call inside `Model::change`). The entourage (`ent-<slug>`: trees, shrubs, people, cars from lib/entourage, the
//! [`crate::entourage`] port) are one group per part in its colour, softened.

#[allow(unused_imports)]
use cc_m3d::mesh::mesh_def;
use cc_m3d::model::{Model, place};
use cc_m3d::ops::{add_polygon, ngon_pts, push_pull, rect_pts};
use cc_m3d::paint::paint_faces;
use cc_m3d::vec::{IDENT, M4, P3};
use cc_m3d::{Error, Res};
use serde_json::{Value, json};

use crate::i18n::t0;

const WOOD: &str = "#b98552";
const WHITE: &str = "#f4f4f1";
const LIGHT: &str = "#c9c9c5";
const GRAY: &str = "#8a8a86";
const DARK: &str = "#3b3b3b";
const GLASS: &str = "#7fb8e6";
const FABRIC: &str = "#2b5fbd";
const GREEN: &str = "#2e9d57";
const BROWN: &str = "#7a5236";
const SAND: &str = "#d8c8a2";
const RED: &str = "#c0392b";
const LEAF: &str = "#17703a";

/// The starter things: (id, category, wall thing).
pub const STARTER: [(&str, &str, bool); 34] = [
    ("door", "openings", true),
    ("door2", "openings", true),
    ("window", "openings", true),
    ("window_wide", "openings", true),
    ("garage", "openings", true),
    ("table", "furniture", false),
    ("round_table", "furniture", false),
    ("chair", "furniture", false),
    ("stool", "furniture", false),
    ("sofa", "furniture", false),
    ("armchair", "furniture", false),
    ("bed_double", "furniture", false),
    ("bed_single", "furniture", false),
    ("desk", "furniture", false),
    ("bookshelf", "furniture", false),
    ("wardrobe", "furniture", false),
    ("base_cabinet", "kitchen", false),
    ("wall_cabinet", "kitchen", false),
    ("counter", "kitchen", false),
    ("fridge", "kitchen", false),
    ("stove", "kitchen", false),
    ("sink", "kitchen", false),
    ("toilet", "kitchen", false),
    ("bathtub", "kitchen", false),
    ("shower", "kitchen", false),
    ("washbasin", "kitchen", false),
    ("stair", "building", false),
    ("column_round", "building", false),
    ("column_square", "building", false),
    ("beam", "building", false),
    ("tree", "site", false),
    ("shrub", "site", false),
    ("person", "site", false),
    ("car", "site", false),
];

/// Every starter thing (STARTER): the 34 above, then the entourage as `ent-<slug>` in the "entourage" category.
pub fn starter_list() -> Vec<(String, &'static str, bool)> {
    let mut out: Vec<(String, &'static str, bool)> = STARTER.iter().map(|(id, c, w)| ((*id).to_string(), *c, *w)).collect();
    out.extend(crate::entourage::SLUGS.iter().map(|s| (format!("ent-{s}"), "entourage", false)));
    out
}

/// starter.js MAKE['ent-' + slug]: each part a group of its triangles (metres) in its colour (see-through parts the
/// library's tinted glass), its edges softened at 75° (vehicles 25°), placed in the component.
fn make_entourage(m: &mut Model, c: &str, it: &crate::entourage::Item) -> Res<()> {
    use cc_m3d::file::jn;
    for p in &it.parts {
        let color = if p.alpha < 1.0 { "mat:glass-tinted" } else { p.color };
        let at = |k: usize| -> Value {
            let base = k.saturating_mul(3);
            let g = |o: usize| p.p.get(base.saturating_add(o)).copied().unwrap_or(f64::NAN) / 1000.0;
            json!([jn(g(0)), jn(g(1)), jn(g(2))])
        };
        let polys: Vec<Value> =
            p.i.as_chunks::<3>().0.iter().map(|[a, b, c]| json!({"loops": [[at(*a), at(*b), at(*c)]], "color": color})).collect();
        let d = mesh_def(m, &polys, Some(&part(p.name)), "group", &[]);
        if let Some(def) = m.def_mut(&d) {
            let all = def.edges.key_vec();
            cc_m3d::edges::soften_edges(def, &all, if it.cat == "site/vehicles" { 25.0 } else { 75.0 });
        }
        let comp = m.def_mut(c).ok_or(Error::Type)?;
        place(comp, &d, &IDENT);
    }
    Ok(())
}

/// A part's name in the page's language.
fn part(n: &str) -> String {
    t0(&format!("app.starter.part.{}", n.to_lowercase()))
}

struct Mk<'a> {
    m: &'a mut Model,
    c: String,
}

impl Mk<'_> {
    /// A prism from a polygon at its base, pushed up by h, in a part of its own.
    fn prism(&mut self, name: &str, pts: &[P3], h: f64, color: Option<&str>) -> Res<String> {
        let d = self.m.new_def("group", Some(&part(name)));
        let def = self.m.def_mut(&d).ok_or(Error::Type)?;
        add_polygon(def, pts, None)?;
        let f0 = def.faces.first_key().ok_or(Error::Type)?;
        push_pull(def, f0, h);
        if let Some(c) = color {
            let all = def.faces.key_vec();
            paint_faces(def, &all, Some(c))?;
        }
        let comp = self.m.def_mut(&self.c).ok_or(Error::Type)?;
        place(comp, &d, &IDENT);
        Ok(d)
    }
    fn bx(&mut self, name: &str, o: P3, s: P3, color: &str) -> Res<()> {
        self.prism(name, &rect_pts(o, [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], s[0], s[1]), s[2], Some(color)).map(|_| ())
    }
    fn cyl(&mut self, name: &str, o: P3, r: f64, h: f64, color: &str, sides: f64) -> Res<()> {
        self.prism(name, &ngon_pts(o, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], r, sides), h, Some(color)).map(|_| ())
    }
    /// A cone (or pyramid) from a base circle at z to an apex at z + h.
    fn cone(&mut self, name: &str, o: P3, r: f64, h: f64, color: &str, sides: usize) -> Res<()> {
        let base = ngon_pts(o, [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], r, sides as f64);
        let apex = [o[0], o[1], o[2] + h];
        let pj = |p: &P3| json!([cc_m3d::file::jn(p[0]), cc_m3d::file::jn(p[1]), cc_m3d::file::jn(p[2])]);
        let mut rev = base.clone();
        rev.reverse();
        let mut polys: Vec<Value> = vec![json!({"loops": [rev.iter().map(pj).collect::<Vec<_>>()], "color": color})];
        for i in 0..sides {
            let (a, b) = (base.get(i).copied().unwrap_or(apex), base.get((i + 1) % sides).copied().unwrap_or(apex));
            polys.push(json!({"loops": [[pj(&a), pj(&b), pj(&apex)]], "color": color}));
        }
        let d = mesh_def(self.m, &polys, Some(&part(name)), "group", &[]);
        let comp = self.m.def_mut(&self.c).ok_or(Error::Type)?;
        place(comp, &d, &IDENT);
        Ok(())
    }
    /// How the parts named `name` follow when the component is stretched.
    fn rule_for(&mut self, name: &str, rule: cc_m3d::def::Rule) {
        let pn = part(name);
        let iids: Vec<f64> = match self.m.def(&self.c) {
            Some(c) => c.insts.iter().filter(|(_, i)| self.m.def(&i.def).is_some_and(|d| d.name == pn)).map(|(id, _)| id).collect(),
            None => return,
        };
        if let Some(c) = self.m.def_mut(&self.c) {
            for id in iids {
                if let Some(i) = c.insts.get_mut(id) {
                    i.rule = Some(rule.clone());
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn legs(&mut self, x0: f64, y0: f64, w: f64, dd: f64, h: f64, s: f64, color: &str) -> Res<()> {
        for (x, y) in [(x0, y0), (x0 + w - s, y0), (x0, y0 + dd - s), (x0 + w - s, y0 + dd - s)] {
            self.bx("Leg", [x, y, 0.0], [s, s, h], color)?;
        }
        Ok(())
    }
}

fn rule(x: Option<&str>, y: Option<&str>, z: Option<&str>) -> cc_m3d::def::Rule {
    cc_m3d::def::Rule { x: x.map(String::from), y: y.map(String::from), z: z.map(String::from), sx: None, sy: None, sz: None, order: None }
}

#[allow(clippy::too_many_lines)]
fn make(k: &mut Mk<'_>, id: &str) -> Res<bool> {
    match id {
        "door" => {
            k.bx("Frame", [0.0, 0.0, 0.0], [0.06, 2.1, 0.12], WHITE)?;
            k.bx("Frame", [0.84, 0.0, 0.0], [0.06, 2.1, 0.12], WHITE)?;
            k.bx("Frame", [0.06, 2.04, 0.0], [0.78, 0.06, 0.12], WHITE)?;
            k.bx("Leaf", [0.06, 0.0, 0.04], [0.78, 2.04, 0.04], WOOD)?;
            k.bx("Handle", [0.72, 1.0, 0.08], [0.08, 0.02, 0.05], DARK)?;
        }
        "door2" => {
            k.bx("Frame", [0.0, 0.0, 0.0], [0.06, 2.1, 0.12], WHITE)?;
            k.bx("Frame", [1.54, 0.0, 0.0], [0.06, 2.1, 0.12], WHITE)?;
            k.bx("Frame", [0.06, 2.04, 0.0], [1.48, 0.06, 0.12], WHITE)?;
            k.bx("Leaf", [0.06, 0.0, 0.04], [0.735, 2.04, 0.04], WOOD)?;
            k.bx("Leaf", [0.805, 0.0, 0.04], [0.735, 2.04, 0.04], WOOD)?;
        }
        "window" => {
            k.bx("Frame", [0.0, 0.0, 0.0], [1.2, 0.06, 0.1], WHITE)?;
            k.bx("Frame", [0.0, 1.14, 0.0], [1.2, 0.06, 0.1], WHITE)?;
            k.bx("Frame", [0.0, 0.06, 0.0], [0.06, 1.08, 0.1], WHITE)?;
            k.bx("Frame", [1.14, 0.06, 0.0], [0.06, 1.08, 0.1], WHITE)?;
            k.bx("Glass", [0.06, 0.06, 0.045], [1.08, 1.08, 0.01], GLASS)?;
        }
        "window_wide" => {
            k.bx("Frame", [0.0, 0.0, 0.0], [2.4, 0.06, 0.1], WHITE)?;
            k.bx("Frame", [0.0, 1.14, 0.0], [2.4, 0.06, 0.1], WHITE)?;
            for x in [0.0, 1.17, 2.34] {
                k.bx("Frame", [x, 0.06, 0.0], [0.06, 1.08, 0.1], WHITE)?;
            }
            k.bx("Glass", [0.06, 0.06, 0.045], [1.11, 1.08, 0.01], GLASS)?;
            k.bx("Glass", [1.23, 0.06, 0.045], [1.11, 1.08, 0.01], GLASS)?;
        }
        "garage" => {
            k.bx("Frame", [0.0, 0.0, 0.0], [0.1, 2.2, 0.15], WHITE)?;
            k.bx("Frame", [2.6, 0.0, 0.0], [0.1, 2.2, 0.15], WHITE)?;
            k.bx("Frame", [0.1, 2.1, 0.0], [2.5, 0.1, 0.15], WHITE)?;
            for i in 0..4 {
                k.bx("Panel", [0.1, f64::from(i) * 0.525, 0.05], [2.5, 0.5, 0.05], LIGHT)?;
            }
        }
        "table" => {
            k.bx("Top", [0.0, 0.0, 0.72], [1.6, 0.9, 0.04], WOOD)?;
            k.legs(0.05, 0.05, 1.5, 0.8, 0.72, 0.06, WOOD)?;
        }
        "round_table" => {
            k.cyl("Top", [0.5, 0.5, 0.72], 0.5, 0.04, WOOD, 24.0)?;
            k.cyl("Stem", [0.5, 0.5, 0.05], 0.05, 0.67, DARK, 16.0)?;
            k.cyl("Foot", [0.5, 0.5, 0.0], 0.3, 0.05, DARK, 20.0)?;
        }
        "chair" => {
            k.bx("Seat", [0.0, 0.0, 0.43], [0.45, 0.45, 0.04], WOOD)?;
            k.legs(0.0, 0.0, 0.45, 0.45, 0.43, 0.04, WOOD)?;
            k.bx("Back", [0.0, 0.41, 0.47], [0.45, 0.04, 0.42], WOOD)?;
        }
        "stool" => {
            k.cyl("Seat", [0.18, 0.18, 0.62], 0.18, 0.04, WOOD, 16.0)?;
            k.legs(0.04, 0.04, 0.28, 0.28, 0.62, 0.03, DARK)?;
        }
        "sofa" => {
            k.bx("Base", [0.0, 0.0, 0.1], [2.0, 0.9, 0.32], FABRIC)?;
            k.bx("Back", [0.0, 0.7, 0.42], [2.0, 0.2, 0.4], FABRIC)?;
            k.bx("Arm", [0.0, 0.0, 0.42], [0.18, 0.7, 0.2], FABRIC)?;
            k.bx("Arm", [1.82, 0.0, 0.42], [0.18, 0.7, 0.2], FABRIC)?;
            k.legs(0.05, 0.05, 1.9, 0.8, 0.1, 0.05, DARK)?;
        }
        "armchair" => {
            k.bx("Base", [0.0, 0.0, 0.1], [0.85, 0.85, 0.32], FABRIC)?;
            k.bx("Back", [0.0, 0.65, 0.42], [0.85, 0.2, 0.4], FABRIC)?;
            k.bx("Arm", [0.0, 0.0, 0.42], [0.16, 0.65, 0.2], FABRIC)?;
            k.bx("Arm", [0.69, 0.0, 0.42], [0.16, 0.65, 0.2], FABRIC)?;
            k.legs(0.05, 0.05, 0.75, 0.75, 0.1, 0.05, DARK)?;
        }
        "bed_double" => {
            k.bx("Frame", [0.0, 0.0, 0.1], [1.6, 2.0, 0.25], WOOD)?;
            k.bx("Mattress", [0.03, 0.03, 0.35], [1.54, 1.94, 0.2], WHITE)?;
            k.bx("Headboard", [0.0, 1.95, 0.35], [1.6, 0.05, 0.6], WOOD)?;
            k.legs(0.0, 0.0, 1.6, 2.0, 0.1, 0.06, DARK)?;
        }
        "bed_single" => {
            k.bx("Frame", [0.0, 0.0, 0.1], [0.9, 2.0, 0.25], WOOD)?;
            k.bx("Mattress", [0.03, 0.03, 0.35], [0.84, 1.94, 0.2], WHITE)?;
            k.bx("Headboard", [0.0, 1.95, 0.35], [0.9, 0.05, 0.6], WOOD)?;
            k.legs(0.0, 0.0, 0.9, 2.0, 0.1, 0.06, DARK)?;
        }
        "desk" => {
            k.bx("Top", [0.0, 0.0, 0.72], [1.4, 0.7, 0.03], WHITE)?;
            k.bx("Drawers", [1.0, 0.0, 0.0], [0.4, 0.7, 0.72], WHITE)?;
            k.bx("Side", [0.0, 0.0, 0.0], [0.03, 0.7, 0.72], WHITE)?;
        }
        "bookshelf" => {
            k.bx("Side", [0.0, 0.0, 0.0], [0.02, 0.3, 2.0], WOOD)?;
            k.bx("Side", [0.78, 0.0, 0.0], [0.02, 0.3, 2.0], WOOD)?;
            for i in 0..6 {
                k.bx("Shelf", [0.02, 0.0, f64::from(i) * 0.39], [0.76, 0.3, 0.02], WOOD)?;
            }
            k.rule_for("Shelf", rule(None, None, Some("move")));
        }
        "wardrobe" => {
            k.bx("Body", [0.0, 0.0, 0.0], [1.2, 0.6, 2.2], WHITE)?;
            k.bx("Handle", [0.56, -0.02, 1.0], [0.02, 0.02, 0.2], DARK)?;
            k.bx("Handle", [0.62, -0.02, 1.0], [0.02, 0.02, 0.2], DARK)?;
        }
        "base_cabinet" => {
            k.bx("Plinth", [0.05, 0.05, 0.0], [0.5, 0.5, 0.1], DARK)?;
            k.bx("Body", [0.0, 0.0, 0.1], [0.6, 0.58, 0.76], WHITE)?;
            k.bx("Worktop", [0.0, 0.0, 0.86], [0.6, 0.6, 0.04], DARK)?;
        }
        "wall_cabinet" => k.bx("Body", [0.0, 0.0, 1.45], [0.6, 0.35, 0.7], WHITE)?,
        "counter" => {
            k.bx("Plinth", [0.05, 0.05, 0.0], [2.3, 0.5, 0.1], DARK)?;
            k.bx("Body", [0.0, 0.0, 0.1], [2.4, 0.58, 0.76], WHITE)?;
            k.bx("Worktop", [0.0, 0.0, 0.86], [2.4, 0.6, 0.04], DARK)?;
        }
        "fridge" => {
            k.bx("Body", [0.0, 0.0, 0.0], [0.6, 0.65, 1.85], WHITE)?;
            k.bx("Handle", [0.52, -0.03, 1.1], [0.03, 0.03, 0.4], GRAY)?;
        }
        "stove" => {
            k.bx("Body", [0.0, 0.0, 0.0], [0.6, 0.6, 0.86], LIGHT)?;
            k.bx("Hob", [0.0, 0.0, 0.86], [0.6, 0.6, 0.04], DARK)?;
            for (x, y) in [(0.15, 0.15), (0.45, 0.15), (0.15, 0.45), (0.45, 0.45)] {
                k.cyl("Burner", [x, y, 0.9], 0.08, 0.01, GRAY, 12.0)?;
            }
        }
        "sink" => {
            k.bx("Body", [0.0, 0.0, 0.0], [0.8, 0.58, 0.86], WHITE)?;
            k.bx("Worktop", [0.0, 0.0, 0.86], [0.8, 0.6, 0.04], DARK)?;
            k.bx("Basin", [0.15, 0.1, 0.9], [0.5, 0.4, 0.01], GRAY)?;
        }
        "toilet" => {
            k.bx("Base", [0.1, 0.0, 0.0], [0.2, 0.45, 0.4], WHITE)?;
            k.cyl("Bowl", [0.2, 0.2, 0.3], 0.2, 0.12, WHITE, 16.0)?;
            k.bx("Cistern", [0.0, 0.45, 0.4], [0.4, 0.18, 0.4], WHITE)?;
        }
        "bathtub" => {
            k.bx("Side", [0.0, 0.0, 0.0], [1.7, 0.06, 0.55], WHITE)?;
            k.bx("Side", [0.0, 0.69, 0.0], [1.7, 0.06, 0.55], WHITE)?;
            k.bx("End", [0.0, 0.06, 0.0], [0.06, 0.63, 0.55], WHITE)?;
            k.bx("End", [1.64, 0.06, 0.0], [0.06, 0.63, 0.55], WHITE)?;
            k.bx("Bottom", [0.06, 0.06, 0.0], [1.58, 0.63, 0.08], WHITE)?;
        }
        "shower" => {
            k.bx("Tray", [0.0, 0.0, 0.0], [0.9, 0.9, 0.05], WHITE)?;
            k.bx("Glass", [0.0, 0.0, 0.05], [0.9, 0.01, 1.95], GLASS)?;
            k.bx("Glass", [0.89, 0.01, 0.05], [0.01, 0.89, 1.95], GLASS)?;
        }
        "washbasin" => {
            k.bx("Basin", [0.0, 0.0, 0.8], [0.6, 0.45, 0.06], WHITE)?;
            k.cyl("Pedestal", [0.3, 0.3, 0.0], 0.08, 0.8, WHITE, 12.0)?;
        }
        "stair" => {
            for i in 0..15 {
                let f = f64::from(i);
                k.bx("Step", [0.0, f * 0.27, 0.0], [1.0, 0.27, 0.18 * (f + 1.0)], LIGHT)?;
            }
            k.rule_for("Step", rule(None, Some("scale"), Some("scale")));
        }
        "column_round" => k.cyl("Column", [0.15, 0.15, 0.0], 0.15, 3.0, LIGHT, 20.0)?,
        "column_square" => k.bx("Column", [0.0, 0.0, 0.0], [0.3, 0.3, 3.0], LIGHT)?,
        "beam" => k.bx("Beam", [0.0, 0.0, 0.0], [4.0, 0.2, 0.4], LIGHT)?,
        "tree" => {
            k.cyl("Trunk", [0.0, 0.0, 0.0], 0.12, 2.0, BROWN, 10.0)?;
            k.cone("Crown", [0.0, 0.0, 1.6], 1.4, 4.0, LEAF, 14)?;
        }
        "shrub" => k.cone("Shrub", [0.0, 0.0, 0.0], 0.6, 1.0, GREEN, 10)?,
        "person" => {
            k.bx("Leg", [0.05, 0.05, 0.0], [0.13, 0.15, 0.85], DARK)?;
            k.bx("Leg", [0.22, 0.05, 0.0], [0.13, 0.15, 0.85], DARK)?;
            k.bx("Body", [0.0, 0.0, 0.85], [0.4, 0.25, 0.65], RED)?;
            k.cyl("Head", [0.2, 0.125, 1.53], 0.1, 0.22, SAND, 12.0)?;
        }
        "car" => {
            k.bx("Body", [0.0, 0.0, 0.3], [4.3, 1.8, 0.6], GRAY)?;
            k.bx("Cabin", [1.1, 0.1, 0.9], [2.2, 1.6, 0.55], GLASS)?;
            for (x, y) in [(0.8, -0.01), (3.5, -0.01), (0.8, 1.61), (3.5, 1.61)] {
                let d = k.m.new_def("group", Some(&part("Wheel")));
                let def = k.m.def_mut(&d).ok_or(Error::Type)?;
                add_polygon(def, &ngon_pts([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.33, 16.0), None)?;
                let f0 = def.faces.first_key().ok_or(Error::Type)?;
                push_pull(def, f0, 0.2);
                let all = def.faces.key_vec();
                paint_faces(def, &all, Some(DARK))?;
                let m: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x, y, 0.33, 1.0];
                let comp = k.m.def_mut(&k.c).ok_or(Error::Type)?;
                place(comp, &d, &m);
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// `buildStarter(model, id, name)` → the new component definition's id (None for an unknown id).
pub fn build_starter(model: &mut Model, id: &str, name: Option<&str>) -> Res<Option<String>> {
    let ent = id.strip_prefix("ent-").and_then(crate::entourage::item);
    if ent.is_none() && !STARTER.iter().any(|s| s.0 == id) {
        return Ok(None);
    }
    let base = name.filter(|n| !n.is_empty()).unwrap_or(id);
    let uname = model.unique_name(base);
    let c = model.new_def("component", Some(&uname));
    if let Some(it) = ent {
        make_entourage(model, &c, &it)?;
        return Ok(Some(c));
    }
    let mut k = Mk { m: model, c: c.clone() };
    make(&mut k, id)?;
    Ok(Some(c))
}
