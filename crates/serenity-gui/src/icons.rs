//! The window's icons (`SER130`), drawn at SerenityOS's own sizes.
//!
//! Measured from the system's own sources rather than invented: `GUI::Toolbar` makes every item **24x24**
//! (`Userland/Libraries/LibGUI/Toolbar.h`, `int m_button_size { 24 }`), the system icons are **16x16** bitmaps
//! (`Base/res/icons/16x16/`), a `GUI::Button` is at least 22 px high and a `TabBar` is 22 px (`TabWidget.h`). So an
//! icon here is a 16x16 drawing centred in a 24x24 button, and the strip is as tall as that button.
//!
//! The icons are **drawn, not shipped**: the repository's rule is that art is generated in code where it can be, and
//! the browser build does the same thing on a 20x20 grid (`crates/ui-egui/src/ribbon.rs`, `paint_icon`). The grid here
//! is 16 because that is the platform's; each drawing is a handful of lines and dots, monochrome, tinted by the
//! caller so it follows the chrome's ink without carrying colours of its own.

use crate::raster::Frame;

/// The icon size the system uses, in pixels.
pub const ICON: i64 = 16;

/// A pen on the 16x16 grid: `(0,0)` is the top left, `(16,16)` the bottom right, so a drawing reads like the sketch it
/// came from and never depends on where the icon lands. Two lifetimes: the borrow of the frame, and the frame's own
/// borrow of the pixels.
pub struct Pen<'f, 'p> {
    frame: &'f mut Frame<'p>,
    x: i64,
    y: i64,
    rgb: u32,
}

impl Pen<'_, '_> {
    /// A point on the grid at the pen's colour.
    pub fn at(&mut self, x: f64, y: f64) {
        let (px, py) = (self.x as f64 + x, self.y as f64 + y);
        self.frame.fill_rect(px.round() as i64, py.round() as i64, 1, 1, self.rgb & 0x00FF_FFFF);
    }

    /// A one-pixel line between two grid points.
    pub fn line(&mut self, a: (f64, f64), b: (f64, f64)) {
        let (x0, y0) = (self.x as f64 + a.0, self.y as f64 + a.1);
        let (x1, y1) = (self.x as f64 + b.0, self.y as f64 + b.1);
        self.frame.line(x0, y0, x1, y1, self.rgb & 0x00FF_FFFF);
    }

    /// A run of lines: a polyline that is not closed.
    pub fn polyline(&mut self, pts: &[(f64, f64)]) {
        for w in pts.windows(2) {
            if let [a, b] = w {
                self.line(*a, *b);
            }
        }
    }

    /// A closed shape's outline.
    pub fn closed(&mut self, pts: &[(f64, f64)]) {
        self.polyline(pts);
        if let (Some(a), Some(b)) = (pts.first(), pts.last()) {
            self.line(*b, *a);
        }
    }

    /// A rectangle's outline, from two corners.
    pub fn rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        self.closed(&[(x0, y0), (x1, y0), (x1, y1), (x0, y1)]);
    }

    /// A filled rectangle, for a solid body behind a line.
    pub fn fill_rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (px, py) = (self.x as f64 + x0.min(x1), self.y as f64 + y0.min(y1));
        let (w, h) = ((x1 - x0).abs() + 1.0, (y1 - y0).abs() + 1.0);
        self.frame.fill_rect(px.round() as i64, py.round() as i64, w.round() as i64, h.round() as i64, self.rgb & 0x00FF_FFFF);
    }

    /// A circle's outline (a midpoint loop at unit radius).
    pub fn circle(&mut self, cx: f64, cy: f64, r: f64) {
        let r = r.max(1.0);
        let mut x = r;
        let mut y = 0.0;
        let mut err = 1.0 - r;
        while x >= y {
            for (sx, sy) in [(x, y), (y, x), (-y, x), (-x, y), (-x, -y), (-y, -x), (y, -x), (x, -y)] {
                self.at(cx + sx, cy + sy);
            }
            y += 1.0;
            if err < 0.0 {
                err += 2.0 * y + 1.0;
            } else {
                x -= 1.0;
                err += 2.0 * (y - x) + 1.0;
            }
        }
    }

    /// A filled dot.
    pub fn dot(&mut self, cx: f64, cy: f64, r: f64) {
        let (px, py) = (self.x as f64 + cx, self.y as f64 + cy);
        self.frame.dot(px, py, r, self.rgb & 0x00FF_FFFF);
    }

    /// An arc of a circle: `from` and `to` in radians, `steps` segments.
    pub fn arc(&mut self, cx: f64, cy: f64, r: f64, from: f64, to: f64) {
        let steps = 12;
        let mut prev: Option<(f64, f64)> = None;
        for i in 0..=steps {
            let t = from + (to - from) * (i as f64 / steps as f64);
            let p = (cx + r * t.cos(), cy + r * t.sin());
            if let Some(q) = prev {
                self.line(q, p);
            }
            prev = Some(p);
        }
    }
}

/// The names this window can draw: the tools of its five ribbon tabs. A name here is what a `ToolButton` carries, and a
/// test holds every wired tool against this list, so an iconless button cannot be added quietly.
pub fn names() -> &'static [&'static str] {
    &[
        "line",
        "pline",
        "circle",
        "arc",
        "rectang",
        "polygon",
        "ellipse",
        "text",
        "hatch",
        "move",
        "copy",
        "rotate",
        "trim",
        "offset",
        "erase",
        "dimlinear",
        "textedit",
        "dimangular",
        "dimradius",
        "revcloud",
        "mleader",
        "block",
        "insert",
        "explode",
        "layout",
        "plot",
    ]
}

/// Draw `name` in the 16x16 box whose top-left is `(x, y)`, in `rgb`. An unknown name draws a small question-mark
/// square instead of nothing: an icon that silently vanishes is how a dead button hides.
pub fn paint(frame: &mut Frame<'_>, x: i64, y: i64, name: &str, rgb: u32) {
    let mut pen = Pen { frame, x, y, rgb };
    match name {
        // draw
        "line" => pen.line((2.0, 13.0), (13.0, 3.0)),
        "pline" => {
            pen.polyline(&[(2.0, 12.0), (6.0, 5.0), (10.0, 11.0), (14.0, 3.0)]);
            pen.at(6.0, 5.0);
            pen.at(10.0, 11.0);
        }
        "circle" => pen.circle(8.0, 8.0, 6.0),
        "arc" => pen.arc(8.0, 11.0, 6.0, core::f64::consts::PI, core::f64::consts::TAU),
        "rectang" => pen.rect(2.5, 4.5, 13.5, 11.5),
        "polygon" => pen.closed(&[(8.0, 2.0), (13.0, 5.0), (13.0, 11.0), (8.0, 14.0), (3.0, 11.0), (3.0, 5.0)]),
        "ellipse" => {
            for i in 0..=20 {
                let t = i as f64 / 20.0 * core::f64::consts::TAU;
                pen.at(8.0 + 6.0 * t.cos(), 8.0 + 3.5 * t.sin());
            }
        }
        "text" => {
            pen.line((3.0, 3.0), (13.0, 3.0));
            pen.line((8.0, 3.0), (8.0, 13.0));
            pen.line((5.0, 13.0), (11.0, 13.0));
        }
        "hatch" => {
            pen.rect(2.5, 2.5, 13.5, 13.5);
            for k in 0..4 {
                let o = 3.0 + k as f64 * 3.0;
                pen.line((2.0, o), (o, 2.0));
            }
        }
        // modify
        "move" => {
            pen.line((8.0, 2.0), (8.0, 14.0));
            pen.line((2.0, 8.0), (14.0, 8.0));
            pen.line((8.0, 2.0), (6.0, 4.0));
            pen.line((8.0, 2.0), (10.0, 4.0));
            pen.line((14.0, 8.0), (12.0, 6.0));
            pen.line((14.0, 8.0), (12.0, 10.0));
        }
        "copy" => {
            pen.rect(2.5, 2.5, 9.5, 9.5);
            pen.rect(6.5, 6.5, 13.5, 13.5);
        }
        "rotate" => {
            pen.arc(8.0, 8.0, 5.5, 0.0, core::f64::consts::PI * 1.5);
            pen.line((13.0, 3.0), (13.0, 7.0));
            pen.line((13.0, 3.0), (9.0, 3.0));
        }
        "trim" => {
            pen.line((3.0, 13.0), (13.0, 3.0));
            pen.line((3.0, 3.0), (7.0, 7.0));
            pen.line((9.0, 9.0), (13.0, 13.0));
        }
        "offset" => {
            pen.polyline(&[(3.0, 4.0), (13.0, 4.0)]);
            pen.polyline(&[(3.0, 11.0), (13.0, 11.0)]);
            pen.line((8.0, 6.0), (8.0, 9.0));
        }
        "erase" => {
            pen.rect(2.5, 6.5, 9.5, 13.5);
            pen.line((3.0, 6.0), (13.0, 2.0));
        }
        // annotate
        "dimlinear" => {
            pen.line((2.0, 4.0), (2.0, 12.0));
            pen.line((14.0, 4.0), (14.0, 12.0));
            pen.line((2.0, 8.0), (14.0, 8.0));
            pen.line((2.0, 8.0), (4.0, 6.0));
            pen.line((14.0, 8.0), (12.0, 10.0));
        }
        "dimangular" => {
            // an angle: two lines from a vertex and an arc between them
            pen.line((2.0, 13.0), (13.0, 13.0));
            pen.line((2.0, 13.0), (12.0, 3.0));
            pen.arc(2.0, 13.0, 6.0, -0.6, 0.0);
        }
        "dimradius" => {
            // a circle with a leader to its centre
            pen.circle(8.0, 8.0, 5.5);
            pen.line((8.0, 8.0), (13.0, 3.5));
            pen.dot(8.0, 8.0, 1.2);
        }
        "textedit" => {
            // a text line with a pencil over it
            pen.line((2.0, 4.0), (10.0, 4.0));
            pen.line((2.0, 7.0), (8.0, 7.0));
            pen.line((2.0, 10.0), (6.0, 10.0));
            pen.line((9.0, 12.0), (13.0, 8.0));
            pen.line((9.0, 12.0), (9.0, 13.5));
        }
        "revcloud" => {
            // the cloud: overlapping arcs round the edge, one gap left for the note
            pen.arc(5.0, 4.5, 3.0, 3.4, 5.9);
            pen.arc(10.5, 4.5, 3.0, 3.6, 6.0);
            pen.arc(12.0, 9.0, 3.0, 1.6, 4.2);
            pen.arc(8.0, 12.0, 3.0, 0.2, 2.8);
            pen.arc(3.5, 10.0, 3.0, 0.2, 2.4);
        }
        "mleader" => {
            pen.line((2.0, 13.0), (8.0, 7.0));
            pen.line((8.0, 7.0), (14.0, 7.0));
            pen.dot(8.0, 7.0, 1.5);
        }
        // blocks
        "block" => {
            pen.rect(2.5, 2.5, 13.5, 13.5);
            pen.line((2.0, 8.0), (14.0, 8.0));
            pen.line((8.0, 2.0), (8.0, 14.0));
        }
        "insert" => {
            pen.rect(2.5, 5.5, 10.5, 13.5);
            pen.line((10.0, 3.0), (14.0, 7.0));
            pen.line((14.0, 7.0), (10.0, 7.0));
            pen.line((14.0, 7.0), (14.0, 3.0));
        }
        "explode" => {
            pen.dot(8.0, 8.0, 1.5);
            for (dx, dy) in [(0.0, -6.0), (6.0, 0.0), (0.0, 6.0), (-6.0, 0.0)] {
                pen.line((8.0, 8.0), (8.0 + dx, 8.0 + dy));
            }
        }
        // sheets
        "layout" => {
            pen.rect(1.5, 3.5, 14.5, 12.5);
            pen.line((1.0, 6.0), (15.0, 6.0));
            pen.fill_rect(8.0, 9.0, 13.0, 11.0);
        }
        "plot" => {
            pen.rect(2.5, 6.5, 13.5, 13.5);
            pen.line((3.0, 6.0), (3.0, 3.0));
            pen.line((12.0, 6.0), (12.0, 3.0));
            pen.line((3.0, 3.0), (12.0, 3.0));
        }
        other => {
            // a visible mark for a name this build cannot draw
            let _ = other;
            pen.rect(3.5, 3.5, 12.5, 12.5);
            pen.dot(8.0, 12.0, 1.4);
        }
    }
}

/// The 24x24 toolbar button SerenityOS uses, centred on `(cx, cy)`.
pub fn button_rect(cx: i64, cy: i64) -> crate::chrome::Rect {
    let s = TOOLBAR_BUTTON;
    crate::chrome::Rect { x: cx - s / 2, y: cy - s / 2, w: s, h: s }
}

/// The size of one toolbar button, from `GUI::Toolbar`'s own default.
pub const TOOLBAR_BUTTON: i64 = 24;

/// Draw an icon centred in a `rect` (which is a toolbar button): the 16x16 grid in the middle of the 24x24 button.
pub fn paint_centred(frame: &mut Frame<'_>, rect: crate::chrome::Rect, name: &str, rgb: u32) {
    let x = rect.x + (rect.w - ICON) / 2;
    let y = rect.y + (rect.h - ICON) / 2;
    paint(frame, x, y, name, rgb);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(name: &str) -> (Vec<u32>, usize, usize) {
        let (w, h) = (24usize, 24usize);
        let mut pixels = vec![0u32; w * h];
        let mut frame = Frame::new(&mut pixels, w, h);
        frame.clear(0);
        // the button, as the strip draws it: the icon centred in a 24x24 box
        paint_centred(&mut frame, crate::chrome::Rect { x: 0, y: 0, w: 24, h: 24 }, name, 0xFFFFFFFF);
        (pixels, w, h)
    }

    /// Every icon draws something inside the 16x16 box, and nothing outside it: an icon that spills over its button is
    /// a chrome bug of the same kind the line rasteriser had.
    #[test]
    fn every_icon_draws_inside_its_sixteen_pixel_box() {
        for name in names() {
            let (pixels, w, h) = draw(name);
            let mut painted = 0;
            for y in 0..h {
                for x in 0..w {
                    if pixels[y * w + x] == 0 {
                        continue;
                    }
                    painted += 1;
                    assert!(
                        (4..20).contains(&x) && (4..20).contains(&y),
                        "{name}: pixel ({x}, {y}) is outside the 16x16 grid centred in a 24x24 button"
                    );
                }
            }
            assert!(painted >= 8, "{name} painted only {painted} pixels: it is invisible");
        }
    }

    /// An unknown name still draws a mark: a button whose icon silently vanishes is a dead button.
    #[test]
    fn an_unknown_icon_name_still_draws_something() {
        let (pixels, w, h) = draw("no-such-icon");
        let painted = pixels.iter().filter(|p| **p != 0).count();
        assert!(painted > 8, "the fallback mark is invisible: {painted}");
        let _ = (w, h);
    }

    /// The platform's numbers, so a future change to them is a deliberate one.
    #[test]
    fn the_sizes_are_serenitys_own() {
        assert_eq!(ICON, 16, "Base/res/icons/16x16");
        assert_eq!(TOOLBAR_BUTTON, 24, "GUI::Toolbar's m_button_size");
        let r = button_rect(100, 100);
        assert_eq!((r.w, r.h), (24, 24));
        assert_eq!(r.x, 88);
    }
}
