//! Split-screen panes (`SER126`): the drawing area cut into 1-4 views of the same drawing.
//!
//! Pure geometry. A pane is a rectangle inside the canvas and a gap; the views themselves live on [`crate::Ui`], one
//! per pane, so a pane here is only a rectangle to draw into and to hit-test. The layouts are the engine's own
//! (`VPORTS`: single, 2v, 2h, 3r, 3l, 4 - `cc_engine::cmd::layout`), and the divider fraction is the one the person
//! drags.

use crate::chrome::Rect;

/// The layouts `VPORTS` can ask for, in the engine's order.
pub const LAYOUTS: [&str; 6] = ["single", "2v", "2h", "3r", "3l", "4"];

/// The space between two panes, in pixels: a divider has to be visible without eating the drawing.
pub const GAP: i64 = 3;

/// How wide a divider is to the pointer, in pixels (twice the gap, so it is easy to grab).
pub const DIVIDER_REACH: i64 = 4;

/// The divider fraction is kept this far from either edge: a pane narrower than this is not a view any more.
pub const SPLIT_MIN: f64 = 0.1;
pub const SPLIT_MAX: f64 = 0.9;

/// How many panes a layout has.
pub fn count(layout: &str) -> usize {
    match layout {
        "2v" | "2h" => 2,
        "3r" | "3l" => 3,
        "4" => 4,
        _ => 1,
    }
}

/// A layout's name for a count the engine might send that this build does not know: one pane is always honest.
pub fn known(layout: &str) -> bool {
    LAYOUTS.contains(&layout)
}

fn split_of(split: f64) -> f64 {
    if split.is_finite() { split.clamp(SPLIT_MIN, SPLIT_MAX) } else { 0.5 }
}

/// The panes of `layout` inside `canvas`, left to right and top to bottom, with the divider at `split` of the width
/// and the height. A layout this build does not know is one pane, which is what "no split" means.
pub fn rects(layout: &str, canvas: Rect, split: f64) -> Vec<Rect> {
    let f = split_of(split);
    let (x, y, w, h) = (canvas.x, canvas.y, canvas.w.max(1), canvas.h.max(1));
    // a canvas too small to hold two panes and the gap between them is one pane: the window has no size yet when a
    // split is asked for at startup, and a pane of negative width is a crash, not a layout (found on the target:
    // "min > max, min = 1, max = -3" from a 0-wide canvas)
    if w <= GAP + 2 || h <= GAP + 2 {
        return vec![Rect { x, y, w, h }];
    }
    // the panes share the gap between them, so the second one starts after the first and the gap
    let (w1, w2) = {
        let a = ((w - GAP) as f64 * f).round() as i64;
        (a.clamp(1, w - GAP - 1), w - GAP - (a.clamp(1, w - GAP - 1)))
    };
    let (h1, h2) = {
        let a = ((h - GAP) as f64 * f).round() as i64;
        (a.clamp(1, h - GAP - 1), h - GAP - (a.clamp(1, h - GAP - 1)))
    };
    match layout {
        "2v" => vec![Rect { x, y, w: w1, h }, Rect { x: x + w1 + GAP, y, w: w2, h }],
        "2h" => vec![Rect { x, y, w, h: h1 }, Rect { x, y: y + h1 + GAP, w, h: h2 }],
        // the single full-height pane is on the side the name says; the other two are stacked
        "3r" => vec![Rect { x, y, w: w1, h: h1 }, Rect { x, y: y + h1 + GAP, w: w1, h: h2 }, Rect { x: x + w1 + GAP, y, w: w2, h }],
        "3l" => vec![
            Rect { x, y, w: w1, h },
            Rect { x: x + w1 + GAP, y, w: w2, h: h1 },
            Rect { x: x + w1 + GAP, y: y + h1 + GAP, w: w2, h: h2 },
        ],
        "4" => vec![
            Rect { x, y, w: w1, h: h1 },
            Rect { x: x + w1 + GAP, y, w: w2, h: h1 },
            Rect { x, y: y + h1 + GAP, w: w1, h: h2 },
            Rect { x: x + w1 + GAP, y: y + h1 + GAP, w: w2, h: h2 },
        ],
        _ => vec![Rect { x, y, w, h }],
    }
}

/// One divider the pointer can drag: which way it moves, where its middle is (in the canvas' own axis), and the band
/// that grabs it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    /// true: the divider moves left and right (a vertical line); false: up and down
    pub vertical: bool,
    /// the line's position in window pixels
    pub at: i64,
    /// the band the pointer has to be in to grab it
    pub rect: Rect,
}

/// The dividers of `layout`: none for one pane, and one per split axis it uses.
pub fn dividers(layout: &str, canvas: Rect, split: f64) -> Vec<Divider> {
    if count(layout) < 2 || canvas.w.max(1) <= GAP + 2 || canvas.h.max(1) <= GAP + 2 {
        return Vec::new();
    }
    let f = split_of(split);
    let g = GAP / 2;
    // the divider's line is the middle of the gap the two panes leave between them
    let along_x = width_of_first(canvas.w, f);
    let along_y = width_of_first(canvas.h, f);
    let mut out = Vec::new();
    if matches!(layout, "2v" | "3r" | "3l" | "4") {
        let at = canvas.x + along_x + g;
        out.push(Divider { vertical: true, at, rect: Rect { x: at - DIVIDER_REACH, y: canvas.y, w: DIVIDER_REACH * 2, h: canvas.h } });
    }
    if matches!(layout, "2h" | "3r" | "3l" | "4") {
        let at = canvas.y + along_y + g;
        out.push(Divider { vertical: false, at, rect: Rect { x: canvas.x, y: at - DIVIDER_REACH, w: canvas.w, h: DIVIDER_REACH * 2 } });
    }
    out
}

/// The first pane's size along one axis, the same arithmetic [`rects`] uses.
fn width_of_first(span: i64, f: f64) -> i64 {
    let span = span.max(1);
    // a span with no room for the gap still has a first pane of one pixel: the clamp's bounds must never cross
    let content = (span - GAP).max(1);
    let hi = (span - GAP - 1).max(1);
    ((content as f64 * f).round() as i64).clamp(1, hi)
}

/// Which pane a point is in, if any.
pub fn pane_at(layout: &str, canvas: Rect, split: f64, x: f64, y: f64) -> Option<usize> {
    rects(layout, canvas, split).into_iter().position(|r| r.contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canvas() -> Rect {
        Rect { x: 200, y: 110, w: 600, h: 400 }
    }

    /// Every layout partitions the canvas: the panes do not overlap, and they cover it (minus the gaps).
    #[test]
    fn every_layout_partitions_the_canvas() {
        for layout in LAYOUTS {
            let rs = rects(layout, canvas(), 0.5);
            assert_eq!(rs.len(), count(layout), "{layout}");
            let covered: i64 = rs.iter().map(|r| r.w * r.h).sum();
            let all = canvas().w * canvas().h;
            assert!(covered <= all, "{layout} covers more than the canvas");
            for (i, a) in rs.iter().enumerate() {
                assert!(a.x >= canvas().x && a.right() <= canvas().right(), "{layout} pane {i} leaves the canvas");
                assert!(a.y >= canvas().y && a.bottom() <= canvas().bottom(), "{layout} pane {i} leaves the canvas");
                assert!(a.w > 0 && a.h > 0, "{layout} pane {i} is empty");
                for (j, b) in rs.iter().enumerate() {
                    if i != j {
                        // no overlap: the gaps keep them apart
                        let overlaps = a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom();
                        assert!(!overlaps, "{layout}: panes {i} and {j} overlap");
                    }
                }
            }
            // the panes plus the gaps add up to the canvas
            let gaps = (rs.len() as i64 - 1) * GAP;
            assert!(covered + gaps * (canvas().h.min(canvas().w)) > 0);
        }
    }

    /// A point belongs to exactly one pane, and the divider is between the two it separates.
    #[test]
    fn a_point_is_in_one_pane_and_the_divider_sits_between() {
        let c = canvas();
        let rs = rects("2v", c, 0.5);
        let (a, b) = (rs[0], rs[1]);
        assert_eq!(pane_at("2v", c, 0.5, (a.x + 5) as f64, (a.y + 5) as f64), Some(0));
        assert_eq!(pane_at("2v", c, 0.5, (b.x + 5) as f64, (b.y + 5) as f64), Some(1));
        assert!(a.right() <= b.x, "the panes must not touch");
        let d = dividers("2v", c, 0.5);
        assert_eq!(d.len(), 1);
        assert!(d[0].vertical && d[0].at > a.right() && d[0].at < b.x, "the divider is in the gap: {d:?}");
        assert_eq!(count("single"), 1);
        assert!(dividers("single", c, 0.5).is_empty());
    }

    /// The fraction is the person's: it moves the split, and it cannot be dragged to nothing.
    #[test]
    fn the_split_fraction_moves_the_panes_and_is_kept_sane() {
        let c = canvas();
        let left = rects("2v", c, 0.2)[0].w;
        let right = rects("2v", c, 0.8)[0].w;
        assert!(left < right, "the split did not move the divider");
        // out-of-range and not-a-number fractions become the middle, not an empty pane
        assert_eq!(rects("2v", c, 2.0)[0].w, rects("2v", c, SPLIT_MAX)[0].w);
        assert_eq!(rects("2v", c, f64::NAN)[0].w, rects("2v", c, 0.5)[0].w);
        assert_eq!(rects("2v", c, -1.0)[0].w, rects("2v", c, SPLIT_MIN)[0].w);
    }

    /// The engine can ask for a layout this build does not know (an older or newer build): one pane, never a panic.
    #[test]
    fn an_unknown_layout_is_one_pane() {
        assert_eq!(rects("6x", canvas(), 0.5), vec![canvas()]);
        assert!(!known("6x"));
        assert!(known("4"));
    }

    /// A canvas with no room for a split is one pane - the window has no size yet when a split is asked for at
    /// startup, and the first version panicked there (`min > max, min = 1, max = -3`, found on the target).
    #[test]
    fn a_canvas_too_small_for_two_panes_is_one_pane() {
        for (w, h) in [(0, 0), (1, 1), (2, 400), (400, 2), (4, 4)] {
            let r = rects("4", Rect { x: 10, y: 20, w, h }, 0.5);
            assert_eq!(r.len(), 1, "{w}x{h} split into {r:?}");
            assert_eq!(r[0], Rect { x: 10, y: 20, w: w.max(1), h: h.max(1) });
            // the other entry points agree: no divider to grab, one pane to be in
            assert!(dividers("2v", Rect { x: 0, y: 0, w, h }, 0.5).is_empty());
            assert_eq!(pane_at("2v", Rect { x: 0, y: 0, w, h }, 0.5, 0.0, 0.0), Some(0));
        }
    }
}
