//! selectpoly.js (CadCraft 0.12.1, ORS3.5): the polygon selections typed at a "Select objects" prompt (`WP` window
//! polygon, `CP` crossing polygon), what selection cycling shows when a click lands where several objects overlap, and
//! the step through that list. The polygon tests themselves are the lasso's ([`crate::lasso::lasso_hits`]) — 0.12.1
//! asks its own `lassoHits` the same way.
//!
//! ```text
//! polyKind(key)      WP → window, CP → crossing, anything else → none
//! polyHits(…, key)   a closed polygon of 3+ points, tested as the lasso tests it
//! cycleItems(doc, ids)   [{ id, type, layer, label }] in the order the picker gave them
//! cycleStep(i, n, back)  the next index, wrapping
//! ```

use cc_cad::Doc;
use cc_cad::entity::Entity;
use cc_cad_geom::geom::Blocks;
use cc_geom::P2;

/// `polyKind(key)`.
pub fn poly_kind(key: &str) -> Option<&'static str> {
    match key.to_uppercase().as_str() {
        "WP" => Some("window"),
        "CP" => Some("crossing"),
        _ => None,
    }
}

/// `polyHits(entities, pts, key, blocks)`: the ids a typed polygon selects; empty for anything but WP/CP or fewer than
/// three points (the reference's own guard).
pub fn poly_hits(entities: &[Entity], pts: &[P2], key: &str, blocks: Option<&Blocks>) -> Vec<u64> {
    let Some(mode) = poly_kind(key) else { return Vec::new() };
    if pts.len() < 3 {
        return Vec::new();
    }
    crate::lasso::lasso_hits(entities, pts, mode, blocks)
}

/// One row of the cycling list.
#[derive(Clone, Debug, PartialEq)]
pub struct CycleItem {
    pub id: u64,
    /// the entity's type ('line', 'circle', …)
    pub typ: String,
    pub layer: String,
    /// what the row says: the type, or whatever `name_of` makes of it
    pub label: String,
}

/// `cycleItems(doc, ids, nameOf)`: a row per id the drawing still has, in the order given.
pub fn cycle_items(doc: &Doc, ids: &[u64], name_of: &dyn Fn(&Entity) -> String) -> Vec<CycleItem> {
    let mut out: Vec<CycleItem> = Vec::new();
    for id in ids {
        let Some(e) = doc.get(*id) else { continue };
        out.push(CycleItem { id: *id, typ: e.typ().to_string(), layer: e.layer.clone().unwrap_or_default(), label: name_of(e) });
    }
    out
}

/// `cycleStep(i, n, back)`: the next index, wrapping; 0 for an empty list.
pub fn cycle_step(i: usize, n: usize, back: bool) -> usize {
    if n == 0 {
        return 0;
    }
    i.saturating_add(if back { n.saturating_sub(1) } else { 1 }).checked_rem(n).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_cad::Doc;
    use serde_json::json;

    fn doc() -> Doc {
        let mut d = Doc::default();
        d.load(&json!({
            "layers": [{"name": "0"}, {"name": "WALLS"}],
            "entities": [
                {"id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 10, "y2": 0},
                {"id": 2, "type": "line", "layer": "WALLS", "x1": 100, "y1": 100, "x2": 110, "y2": 100},
                {"id": 3, "type": "circle", "layer": "0", "center": {"x": 50, "y": 50}, "r": 5}
            ]
        }));
        d
    }

    #[test]
    fn only_wp_and_cp_are_polygons() {
        assert_eq!(poly_kind("wp"), Some("window"));
        assert_eq!(poly_kind("CP"), Some("crossing"));
        assert_eq!(poly_kind("W"), None);
        assert_eq!(poly_kind(""), None);
    }

    #[test]
    fn a_window_polygon_takes_what_it_holds_and_a_crossing_one_what_it_touches() {
        let d = doc();
        let ents: Vec<Entity> = d.entities().cloned().collect();
        // a triangle around the first line's middle, and one that only cuts the second line
        let inside = [P2::new(-1.0, -1.0), P2::new(11.0, -1.0), P2::new(11.0, 1.0), P2::new(-1.0, 1.0)];
        // a window polygon must hold the object wholly: a polygon whose edge runs through the line's start excludes it
        let touching = [P2::new(0.0, -10.0), P2::new(20.0, -10.0), P2::new(20.0, 10.0), P2::new(0.0, 10.0)];
        assert_eq!(poly_hits(&ents, &touching, "WP", None).len(), 0, "an edge through the line's start is not inside");
        let clear = [P2::new(-1.0, -10.0), P2::new(21.0, -10.0), P2::new(21.0, 10.0), P2::new(-1.0, 10.0)];
        assert_eq!(poly_hits(&ents, &clear, "WP", None).len(), 1, "clear of the line, it is inside");
        let ids = poly_hits(&ents, &inside, "WP", None);
        assert_eq!(ids.len(), 1, "one line lies wholly inside: {ids:?}");
        assert_eq!(ids[0], ents[0].id.unwrap_or(0));
        assert!(!poly_hits(&ents, &inside, "CP", None).is_empty(), "crossing takes it too");
        // two points are not a polygon
        assert!(poly_hits(&ents, &inside[..2], "WP", None).is_empty());
        // and a key that is not WP/CP selects nothing
        assert!(poly_hits(&ents, &inside, "W", None).is_empty());
    }

    #[test]
    fn the_cycle_list_skips_ids_the_drawing_lost() {
        let d = doc();
        let ids: Vec<u64> = d.entities().filter_map(|e| e.id).chain([999_999]).collect();
        let items = cycle_items(&d, &ids, &|e| e.typ().to_string());
        assert_eq!(items.len(), 3, "the id that is not in the drawing is dropped");
        assert_eq!(items[0].typ, "line");
        assert_eq!(items[1].layer, "WALLS");
        assert_eq!(items[2].typ, "circle");
    }

    #[test]
    fn the_cycle_step_wraps_in_both_directions() {
        assert_eq!(cycle_step(0, 3, false), 1);
        assert_eq!(cycle_step(2, 3, false), 0, "forward past the end");
        assert_eq!(cycle_step(0, 3, true), 2, "back from the start");
        assert_eq!(cycle_step(2, 3, true), 1);
        assert_eq!(cycle_step(0, 0, false), 0, "an empty list stays at 0");
        assert_eq!(cycle_step(1, 1, false), 0, "one item steps to itself");
    }
}
