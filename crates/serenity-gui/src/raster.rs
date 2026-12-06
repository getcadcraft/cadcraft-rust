//! The CPU raster: one space's geometry → `0xAARRGGBB` pixels.
//!
//! This is what a SerenityOS window shows. It is deliberately the *same input* the GPU path takes
//! ([`cc_render::build_geometry`]): segments as `f32` pairs plus a packed colour byte, fills as triangles.
//! So the drawing decisions live in one place for both frontends and this file only knows pixels.
//!
//! Colour packing, from `cc_render`: the fourth byte is the line weight in 0.05 mm steps (0..=127), and a
//! true colour adds 128. Below 128 the entity is "ink" — black on paper, a light grey on the dark canvas here.
//!
//! Not drawn yet (rung 3 work, recorded in ports/serenity/README.md): texts (they are in `Space::batches`,
//! not in the geometry), images, and linetype patterns beyond what the display layer already flattened.

use cc_drawing::{Color, Space};
use cc_render::{BatchRange, SpaceGeometry};

/// The window's colours. One struct so a theme change is one place, as the engine's tokens are for the GPU path.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// the drawing background
    pub canvas: u32,
    /// "ink" entities (ACI 7): light on a dark canvas
    pub ink: u32,
    /// the crosshair/selection colour
    pub accent: u32,
    /// the status strip's fill
    pub ruler: u32,
    /// the line above the status strip
    pub divider: u32,
    /// the sheet of a paper space
    pub paper: u32,
    /// the canvas grid: one step off the canvas, so the grid reads without competing with the drawing
    pub grid: u32,
}

impl Default for Theme {
    fn default() -> Self {
        // a sheet is light and its ink dark, the way a printed drawing looks; model space keeps light-on-dark
        Theme {
            canvas: 0xFF1E1E1E,
            ink: 0xFFE6E6E6,
            accent: 0xFF4EA1FF,
            ruler: 0xFF262626,
            divider: 0xFF3C3C3C,
            paper: 0xFFF2F0EA,
            grid: 0xFF2A2A2A,
        }
    }
}

/// A pixel buffer the window hands over, one `0xAARRGGBB` per entry, row-major.
pub struct Frame<'a> {
    pub pixels: &'a mut [u32],
    pub width: usize,
    pub height: usize,
    /// the drawing area inside the window's chrome: the view maps into this rectangle, not into the whole frame.
    /// Defaults to the whole frame, so a frame without chrome behaves exactly as before.
    canvas: (f64, f64, f64, f64),
    /// when set, pixels outside this rectangle are dropped: the chrome is drawn first, the drawing cannot paint over it
    clip: Option<(i64, i64, i64, i64)>,
    /// draw text with a synthetic bold while this is set
    bold: bool,
    /// draw the drawing's lineweights (the status row's LWT) rather than a hairline
    lwt: bool,
}

impl<'a> Frame<'a> {
    pub fn new(pixels: &'a mut [u32], width: usize, height: usize) -> Frame<'a> {
        Frame { pixels, width, height, canvas: (0.0, 0.0, width as f64, height as f64), clip: None, bold: false, lwt: false }
    }

    /// Drop every pixel outside `(x, y, w, h)` until [`Frame::clear_clip`]. Used so the drawing cannot paint over
    /// the chrome's bands: the chrome is drawn first in the same frame, and a zoomed-in plan would otherwise cover the
    /// docks.
    pub fn set_clip(&mut self, x: i64, y: i64, w: i64, h: i64) {
        self.clip = Some((x, y, w, h));
    }

    pub fn clear_clip(&mut self) {
        self.clip = None;
    }

    /// Tell the frame where the drawing goes (the chrome owns the rest).
    /// Draw the drawing's own lineweights (the status row's LWT), or a hairline when off.
    pub fn set_lwt(&mut self, on: bool) {
        self.lwt = on;
    }

    pub fn set_canvas(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.canvas = (x, y, w.max(1.0), h.max(1.0));
    }

    pub fn canvas(&self) -> (f64, f64, f64, f64) {
        self.canvas
    }

    /// World -> pixels, through the view, inside the canvas rectangle.
    pub fn to_screen(&self, view: &crate::view::View, x: f64, y: f64) -> (f64, f64) {
        let (cx, cy, cw, ch) = self.canvas;
        let (sx, sy) = view.to_screen(x, y, cw, ch);
        (sx + cx, sy + cy)
    }

    /// Pixels -> world, through the view, inside the canvas rectangle.
    pub fn to_world(&self, view: &crate::view::View, px: f64, py: f64) -> (f64, f64) {
        let (cx, cy, cw, ch) = self.canvas;
        view.to_world(px - cx, py - cy, cw, ch)
    }

    /// The number of pixels the buffer actually covers: a caller that passes a short buffer draws less
    /// instead of panicking (the buffer comes from the C++ shim over FFI, so it is treated as untrusted).
    fn usable(&self) -> usize {
        self.pixels.len().min(self.width.saturating_mul(self.height))
    }

    /// Fill a rectangle, for the canvas band before the chrome goes over it.
    pub fn clear_rect(&mut self, x: i64, y: i64, w: i64, h: i64, rgb: u32) {
        self.fill_rect(x, y, w, h, rgb);
    }

    /// Make a rectangle fully transparent: the alpha-0 pixels an icon's cut corners need. `fill_rect` cannot do it - it
    /// forces alpha to 255, so filling with 0 paints black.
    pub fn cut_rect(&mut self, x: i64, y: i64, w: i64, h: i64) {
        for yy in y..y + h {
            for xx in x..x + w {
                let (cx, cy, cw, ch) = match self.clip {
                    Some(c) => c,
                    None => (0, 0, self.width as i64, self.height as i64),
                };
                if xx < cx || yy < cy || xx >= cx + cw || yy >= cy + ch {
                    continue;
                }
                if (0..self.width as i64).contains(&xx) && (0..self.height as i64).contains(&yy) {
                    let idx = yy as usize * self.width + xx as usize;
                    if let Some(p) = self.pixels.get_mut(idx) {
                        *p = 0;
                    }
                }
            }
        }
    }

    /// Mark a rectangle filled and stroked for the window's chrome: the chrome module draws bands and docks with
    /// these three, so it never needs `put` (which stays private, so nothing outside can draw a stray pixel).
    pub fn fill_rect(&mut self, x: i64, y: i64, w: i64, h: i64, rgb: u32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, rgb & 0x00FF_FFFF, 255);
            }
        }
    }

    /// A one-pixel rectangle outline.
    pub fn stroke_rect(&mut self, x: i64, y: i64, w: i64, h: i64, rgb: u32) {
        for xx in x..x + w {
            self.put(xx, y, rgb, 255);
            self.put(xx, y + h - 1, rgb, 255);
        }
        for yy in y..y + h {
            self.put(x, yy, rgb, 255);
            self.put(x + w - 1, yy, rgb, 255);
        }
    }

    /// One horizontal run of a label's colour, for a caret or a rule.
    pub fn put_run(&mut self, x: i64, y: i64, w: i64, rgb: u32) {
        for xx in x..x + w {
            self.put(xx, y, rgb, 255);
        }
    }

    /// A thin line between two points, clipped like everything else: the icons and the chrome need lines, and the
    /// anti-aliased path was private to the drawing.
    pub fn line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, rgb: u32) {
        self.wu_line(x0, y0, x1, y1, rgb);
    }

    /// A filled circle of `r` pixels (a dot): the smallest thing a 16x16 icon is built from.
    pub fn dot(&mut self, cx: f64, cy: f64, r: f64, rgb: u32) {
        if !(cx.is_finite() && cy.is_finite() && r.is_finite()) || r < 0.5 {
            return;
        }
        let r = r.min(32.0);
        let (cx, cy) = (cx.round() as i64, cy.round() as i64);
        let r = r.round() as i64;
        for dy in -r..=r {
            let dy2 = dy * dy;
            let half = ((r * r - dy2) as f64).sqrt().round() as i64;
            self.put_run(cx - half, cy + dy, half * 2 + 1, rgb & 0x00FF_FFFF);
        }
    }

    /// Text with no rotation and no alpha: what the chrome draws. On the target the run is *recorded* and the window's
    /// own painter draws it with a real font; on the host the raster blits the bitmap face, so `--shot` and the tests
    /// still render the whole window without an OS.
    pub fn text_at(&mut self, x: f64, y: f64, s: &str, rgb: u32, size: f64, bold: bool) {
        if crate::text::records_runs() {
            crate::text::push(crate::text::TextRun {
                x,
                y,
                size,
                rot: 0.0,
                mirror: false,
                align: (0, 3),
                text: s.to_string(),
                rgb: rgb & 0x00FF_FFFF,
                bold,
                clip: None,
            });
            return;
        }
        self.bold = bold;
        self.text(x, y, size, 0.0, false, s, rgb & 0x00FF_FFFF, (0, 3));
        self.bold = false;
    }

    pub fn clear(&mut self, colour: u32) {
        let n = self.usable();
        self.pixels[..n].fill(colour);
    }

    /// Overwrite one pixel with a known-in-range coordinate: no blending, no divisions.
    #[inline]
    fn put_opaque_idx(&mut self, idx: usize, rgb: u32) {
        if let Some(p) = self.pixels.get_mut(idx) {
            *p = 0xFF00_0000 | (rgb & 0x00FF_FFFF);
        }
    }

    /// `(s * a + d * (255 - a)) / 255` without a division: the usual `(x + 1 + (x >> 8)) >> 8` approximation,
    /// exact for the 0..=65025 range that two bytes produce.
    #[inline]
    fn div255(x: u32) -> u32 {
        (x + 1 + (x >> 8)) >> 8
    }

    fn put(&mut self, x: i64, y: i64, rgb: u32, alpha: u8) {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return;
        }
        if let Some((cx, cy, cw, ch)) = self.clip
            && (x < cx || y < cy || x >= cx + cw || y >= cy + ch)
        {
            return;
        }
        let idx = (y as usize) * self.width + (x as usize);
        if idx >= self.usable() {
            return;
        }
        if alpha == 255 {
            // the common case (axis-aligned runs, thick pens, glyphs): no blend, no divisions
            self.pixels[idx] = 0xFF00_0000 | (rgb & 0x00FF_FFFF);
            return;
        }
        let a = u32::from(alpha);
        let inv = 255 - a;
        let dst = self.pixels[idx];
        let mix = |s: u32, d: u32| (((s * a) + (d * inv)) / 255) & 0xFF;
        let (sr, sg, sb) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
        let (dr, dg, db) = ((dst >> 16) & 0xFF, (dst >> 8) & 0xFF, dst & 0xFF);
        self.pixels[idx] = 0xFF00_0000 | (mix(sr, dr) << 16) | (mix(sg, dg) << 8) | mix(sb, db);
    }

    /// One anti-aliased line of unit width (Wu's method), used for thin pens.
    ///
    /// The loop is written out rather than calling `put` twice per column: this is the hot path of every drawing
    /// (a dense plan is ~10^5 segments), and the per-pixel work here is what frame time is made of. Bounds are
    /// checked once per column instead of twice per pixel, and the blend uses `div255` instead of three divisions.
    fn wu_line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, rgb: u32) {
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return;
        }
        // Clip to the window first (Liang-Barsky), so a segment that is mostly off-screen - or a near-vertical
        // one whose far end is metres away at this zoom - costs only the pixels it actually covers.
        let (mut ax, mut ay, mut bx, mut by) = (x0, y0, x1, y1);
        let (w, h) = (self.width as f64, self.height as f64);
        let mut t0 = 0.0_f64;
        let mut t1 = 1.0_f64;
        let (dx, dy) = (bx - ax, by - ay);
        for (p, q) in [(-dx, ax), (dx, w - ax), (-dy, ay), (dy, h - ay)] {
            if p == 0.0 {
                if q < 0.0 {
                    return;
                }
                continue;
            }
            let r = q / p;
            if p < 0.0 {
                if r > t1 {
                    return;
                }
                t0 = t0.max(r);
            } else {
                if r < t0 {
                    return;
                }
                t1 = t1.min(r);
            }
        }
        if t0 > t1 {
            return;
        }
        if t0 > 0.0 {
            ax += dx * t0;
            ay += dy * t0;
        }
        if t1 < 1.0 {
            bx += dx * t1;
            by += dy * t1;
        }
        let steep = (by - ay).abs() > (bx - ax).abs();
        let (mut x0, mut y0, mut x1, mut y1) = (ax, ay, bx, by);
        if steep {
            core::mem::swap(&mut x0, &mut y0);
            core::mem::swap(&mut x1, &mut y1);
        }
        if x0 > x1 {
            core::mem::swap(&mut x0, &mut x1);
            core::mem::swap(&mut y0, &mut y1);
        }
        let dx = x1 - x0;
        if dx.abs() < f64::EPSILON {
            self.put(x0.round() as i64, y0.round() as i64, rgb, 255);
            return;
        }
        let gradient = (y1 - y0) / dx;
        let (sr, sg, sb) = ((rgb >> 16) & 0xFF, (rgb >> 8) & 0xFF, rgb & 0xFF);
        let (stride, height, width) = (self.width, self.height as i64, self.width as i64);
        // the clip is part of the frame's contract (`set_clip`): a line that leaves the canvas must not paint over
        // the chrome, and this path writes pixels itself rather than through `put` - which is how a line's ink used to
        // land on the menu bar (found on the target: an INSERT preview outside the canvas drew over the ribbon)
        let (cx0, cy0, cx1, cy1) = match self.clip {
            Some((cx, cy, cw, ch)) => (cx, cy, cx + cw - 1, cy + ch - 1),
            None => (0, 0, width - 1, height - 1),
        };
        let first = x0.ceil().max(cx0 as f64);
        let last = x1.floor().min(cx1 as f64).min(width as f64 - 1.0);
        if first > last {
            return;
        }
        let mut y = y0 + (first - x0) * gradient;
        let mut x = first as i64;
        let x_end = last as i64;
        while x <= x_end {
            let inter = y.fract().abs();
            let slow = y.floor() as i64;
            let a = (((1.0 - inter) * 255.0) as u32).min(255);
            let b = ((inter * 255.0) as u32).min(255);
            for (slow_px, alpha) in [(slow, a), (slow + 1, b)] {
                // after the swap, x runs along the screen *row* when the line is steep
                let (col, row) = if steep { (slow_px, x) } else { (x, slow_px) };
                if alpha == 0 || col < cx0 || col > cx1 || row < cy0 || row > cy1 || col >= width || row >= height {
                    continue;
                }
                let idx = (row as usize) * stride + (col as usize);
                if alpha == 255 {
                    self.put_opaque_idx(idx, rgb);
                } else if let Some(&dst) = self.pixels.get(idx) {
                    let inv = 255 - alpha;
                    let mix = |s: u32, d: u32| Frame::div255(s.saturating_mul(alpha) + d.saturating_mul(inv)) & 0xFF;
                    let packed =
                        0xFF00_0000 | (mix(sr, (dst >> 16) & 0xFF) << 16) | (mix(sg, (dst >> 8) & 0xFF) << 8) | mix(sb, dst & 0xFF);
                    if let Some(p) = self.pixels.get_mut(idx) {
                        *p = packed;
                    }
                }
            }
            y += gradient;
            x += 1;
        }
    }

    /// A line `width_px` thick: a square brush stamped along the segment, which is what a plotter pen of that
    /// weight looks like at this size. Thin pens fall through to the anti-aliased single-pixel line.
    fn thick_line(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, rgb: u32, width_px: f64) {
        if width_px <= 1.25 {
            self.wu_line(x0, y0, x1, y1, rgb);
            return;
        }
        let half = ((width_px / 2.0).round() as i64).clamp(0, 16);
        let steps = ((x1 - x0).abs().max((y1 - y0).abs())).ceil();
        if !steps.is_finite() || steps <= 0.0 {
            return;
        }
        // at most one stamp per half pixel, and never more than the window can show
        let n = steps.min(self.width as f64 + self.height as f64);
        let mut i = 0.0;
        while i <= n {
            let t = i / n;
            let x = (x0 + (x1 - x0) * t).round() as i64;
            let y = (y0 + (y1 - y0) * t).round() as i64;
            for dy in -half..=half {
                for dx in -half..=half {
                    self.put(x + dx, y + dy, rgb, 255);
                }
            }
            i += 0.5;
        }
    }

    /// One line of text, drawn from the built-in 5×7 font, scaled so a glyph is `height` pixels tall.
    ///
    /// `align` follows `cc_drawing::Text`: horizontal 0 left / 1 centre / 2 right, vertical 0 on the baseline /
    /// 1 bottom / 2 middle / 3 top. `rot` is the CAD rotation in radians, counter-clockwise in the drawing's
    /// (y up) coordinates, so the screen sees it clockwise; `mirror` reflects the text in its own x.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: f64, y: f64, height: f64, rot: f64, mirror: bool, text: &str, rgb: u32, align: (u8, u8)) {
        if !(x.is_finite() && y.is_finite() && height.is_finite()) || height < 3.0 {
            return;
        }
        // On the target an unrotated label goes through the window's own font as well - the drawing's text should not
        // be the only text in the window still drawn with the bitmap face. Rotated text stays bitmap: Serenity's
        // painter has no rotated text, so it would have to be turned into a bitmap anyway.
        // rotated labels go through the window's font when the patched painter is there (ports/serenity/
        // PAINTER-ROTATED-TEXT.md); a stock painter leaves them on the bitmap face
        let rotated_ok = rot == 0.0 || crate::text::records_rotated();
        if crate::text::records_runs() && !mirror && rotated_ok {
            crate::text::push(crate::text::TextRun {
                x,
                y,
                size: height,
                rot,
                mirror,
                align,
                text: text.to_string(),
                rgb: rgb & 0x00FF_FFFF,
                bold: false,
                clip: self.clip,
            });
            return;
        }
        let scale = (height / crate::font::GLYPH_H as f64).clamp(1.0, 64.0);
        // proportional: every character advances by its own ink width plus a column of space
        let width: f64 = text.chars().map(crate::font::advance_of).sum::<f64>() * scale;
        let total_h = crate::font::GLYPH_H as f64 * scale;
        // alignment happens in the text's own frame, before rotation
        let (left, mut bottom) = match align.0 {
            1 => (-width / 2.0, 0.0),
            2 => (-width, 0.0),
            _ => (0.0, 0.0),
        };
        bottom += match align.1 {
            1 | 3 => -total_h, // top of the box sits on y (screen y grows downwards)
            2 => -total_h / 2.0,
            _ => 0.0, // baseline
        };
        let rot = if rot.is_finite() { rot } else { 0.0 };
        let (sin, cos) = rot.sin_cos();
        // world advance = (cos, sin); world "up" = (-sin, cos). Screen y is inverted.
        let (ux, uy) = (cos, -sin);
        let (vx, vy) = (-sin, -cos);
        let put_glyph = |frame: &mut Frame<'_>, pen: f64, gy: f64| {
            let (fx, fy) = (left + pen, bottom + gy);
            let sx = x + fx * ux + fy * vx;
            let sy = y + fx * uy + fy * vy;
            let x0 = sx.floor() as i64;
            let y0 = sy.floor() as i64;
            let x1 = (sx + scale).ceil() as i64;
            let y1 = (sy + scale).ceil() as i64;
            for py in y0..y1.max(y0 + 1) {
                for px in x0..x1.max(x0 + 1) {
                    frame.put(px, py, rgb, 255);
                }
            }
        };
        let mut pen = 0.0;
        let mut draw_at = |frame: &mut Frame<'_>, pen: f64| {
            let Some(rows) = crate::font::glyph(text.chars().nth(0).unwrap_or(' ')) else { return };
            let _ = rows;
            let _ = frame;
            let _ = pen;
        };
        let _ = &mut draw_at;
        for ch in text.chars() {
            let advance = crate::font::advance_of(ch) * scale;
            if let Some(rows) = crate::font::glyph(ch.to_ascii_uppercase()) {
                // trim the glyph's empty leading columns so a narrow character sits inside its own advance
                let (first, last) = crate::font::ink_columns(ch.to_ascii_uppercase()).unwrap_or((0, crate::font::GLYPH_W - 1));
                let ink_w = (last - first + 1) as f64 * scale;
                for (row, bits) in rows.iter().enumerate() {
                    for col in first..=last {
                        if bits & (1 << (crate::font::GLYPH_W - 1 - col)) == 0 {
                            continue;
                        }
                        let gx = (col - first) as f64 * scale;
                        let gy = (crate::font::GLYPH_H - 1 - row) as f64 * scale;
                        let gx = if mirror { ink_w - scale - gx } else { gx };
                        put_glyph(self, pen + gx, gy);
                        if self.bold {
                            // a synthetic weight: the same glyph one pixel to the right, which is what a bold face
                            // costs here (the mockup has bold headers and this face has one weight)
                            put_glyph(self, pen + gx + scale * 0.34, gy);
                        }
                    }
                }
            }
            pen += advance;
        }
    }

    /// One triangle (the fill geometry's unit — `build_geometry` already tessellated the rings).
    fn triangle(&mut self, p: [(f64, f64); 3], rgb: u32) {
        if !p.iter().all(|(x, y)| x.is_finite() && y.is_finite()) {
            return;
        }
        let min_y = p.iter().map(|q| q.1).fold(f64::INFINITY, f64::min).floor().max(0.0) as i64;
        let max_y = p.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max).ceil().min(self.height as f64) as i64;
        for y in min_y..=max_y {
            let yc = y as f64 + 0.5;
            let mut xs: [f64; 3] = [f64::NAN; 3];
            let mut n = 0;
            for i in 0..3 {
                let (ax, ay) = p[i];
                let (bx, by) = p[(i + 1) % 3];
                if (ay <= yc && by > yc) || (by <= yc && ay > yc) {
                    xs[n] = ax + (yc - ay) / (by - ay) * (bx - ax);
                    n += 1;
                }
            }
            if n < 2 {
                continue;
            }
            let (lo, hi) = if xs[0] <= xs[1] { (xs[0], xs[1]) } else { (xs[1], xs[0]) };
            let x0 = lo.floor().max(0.0) as i64;
            let x1 = hi.ceil().min(self.width as f64) as i64;
            for x in x0..x1 {
                self.put(x, y, rgb, 255);
            }
        }
    }
}

/// Decode a `[r, g, b, code]` byte group: a true colour, or the theme's ink for an "ink" entity.
fn decode(colour: [u8; 4], theme: &Theme) -> (u32, f64) {
    let rgb = if colour[3] >= 128 {
        (u32::from(colour[0]) << 16) | (u32::from(colour[1]) << 8) | u32::from(colour[2])
    } else {
        theme.ink & 0x00FF_FFFF
    };
    let weight = f64::from(colour[3] & 0x7F) * 0.05;
    (rgb, weight)
}

/// Draw one space: fills first, then lines, so a hatch does not paint over the outline it fills.
pub fn draw_space(frame: &mut Frame<'_>, space: &Space, geometry: &SpaceGeometry, view: &crate::view::View, theme: &Theme) {
    let (w, h) = (frame.width as f64, frame.height as f64);
    let (ox, oy) = geometry.origin;
    // the mapper reads only the frame's canvas rect, so take it now: the closure must not borrow the frame while the
    // loops below draw into it
    let (cvx, cvy, cvw, cvh) = frame.canvas();
    let to_screen = move |x: f64, y: f64| {
        let (sx, sy) = view.to_screen(x + ox, y + oy, cvw, cvh);
        (sx + cvx, sy + cvy)
    };

    for range in &geometry.batches {
        let Some(batch) = space.batches.get(range.batch) else {
            continue;
        };
        // the colour travels in the vertex bytes; read it from the geometry so this cannot drift from
        // build_geometry's packing. An empty range still tells us which batch it is, so fall back to the batch.
        let mut colour = match batch.color {
            Color::Ink => [0, 0, 0, 0],
            Color::Rgb(n) => [((n >> 16) & 0xFF) as u8, ((n >> 8) & 0xFF) as u8, (n & 0xFF) as u8, 128],
        };
        let weight = batch.lw;
        if let Some(first) = first_fill_colour(geometry, range) {
            colour = first;
        } else if let Some(first) = first_line_colour(geometry, range) {
            colour = first;
        }
        let (rgb, code_weight) = decode(colour, theme);
        let lw = if colour[3] & 0x7F == 0 { weight } else { code_weight };
        // LWT on: the drawing's own lineweights, scaled with the view. Off: a hairline, which is what the toggle is for
        let width_px = if frame.lwt { (lw * view.scale()).clamp(1.0, 16.0) } else { 1.0 };

        // fills: each triangle is three vertices of FILL_STRIDE bytes
        for tri in triangles(geometry, range) {
            frame.triangle([to_screen(tri[0].0, tri[0].1), to_screen(tri[1].0, tri[1].1), to_screen(tri[2].0, tri[2].1)], rgb);
        }
        // lines: each segment is two points and a colour
        for seg in segments(geometry, range) {
            let (ax, ay) = to_screen(seg[0], seg[1]);
            let (bx, by) = to_screen(seg[2], seg[3]);
            // cheap reject: a segment wholly outside the window on one side
            if (ax < -1.0 && bx < -1.0) || (ax > w + 1.0 && bx > w + 1.0) || (ay < -1.0 && by < -1.0) || (ay > h + 1.0 && by > h + 1.0) {
                continue;
            }
            frame.thick_line(ax, ay, bx, by, rgb, width_px);
        }
    }
}

/// Draw the status strip along the bottom: the space on screen, the zoom, and the keys the window answers to.
///
/// It is part of the frame (not an overlay the window draws) so `--shot` shows exactly what a user sees, and so a
/// test can assert on the text it is told to show.
pub fn status_bar(frame: &mut Frame<'_>, text: &str, theme: &Theme) {
    const H: i64 = 22;
    let (w, h) = (frame.width as i64, frame.height as i64);
    if h <= H {
        return;
    }
    let y0 = h - H;
    for y in y0..h {
        for x in 0..w {
            frame.put(x, y, theme.ruler, 255);
        }
    }
    for x in 0..w {
        frame.put(x, y0, theme.divider, 255);
    }
    frame.text(6.0, y0 as f64 + 4.0, 11.0, 0.0, false, text, theme.ink & 0x00FF_FFFF, (0, 3));
}

/// One row of the layers panel: a colour swatch, the layer's name, and whether it is hidden or current.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelRow {
    pub name: String,
    pub rgb: u32,
    /// not drawn at all: the layer is off or frozen (the row is dimmed and says "off")
    pub off: bool,
    pub current: bool,
    /// the four cells at the row's right, left to right: plot, lock, freeze, on (SER125). The layer table is the
    /// only place they are shown; a click on one is the layer's own flag, not the drawing's.
    pub plot: bool,
    pub locked: bool,
    pub frozen: bool,
    pub on: bool,
}

/// How wide one flag cell of the layer table is.
pub const PANEL_CELL_W: i64 = 10;

/// The four cells a row has, in drawing order.
pub const PANEL_CELLS: usize = 4;

/// A small list drawn over the drawing (the layers panel). It is deliberately data-only: the raster knows how to
/// draw rows, the app decides what is in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub title: String,
    pub rows: Vec<PanelRow>,
}

/// Text at partial opacity over a known fill: mix first, then draw opaquely. `Frame::text` has no alpha and the
/// panel is a handful of rows, so this is cheaper than an alpha-blended text path.
fn draw_dim_text(frame: &mut Frame<'_>, x: i64, y: i64, text: &str, rgb: u32, alpha: u8, bg: u32) {
    let a = u32::from(alpha);
    let mix = |c: u32| -> u32 {
        let ch = |sh: u32| {
            let fg = (c >> sh) & 0xff;
            let back = (bg >> sh) & 0xff;
            (fg * a + back * (255 - a)) / 255
        };
        (ch(16) << 16) | (ch(8) << 8) | ch(0)
    };
    frame.text(x as f64, y as f64, 11.0, 0.0, false, text, mix(rgb), (0, 3));
}

/// Where a panel lands in a `w` x `h` frame. The drawing and the click test both call this, so the row a click
/// hits is the row that was drawn there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelLayout {
    pub x0: i64,
    pub y0: i64,
    /// the panel's outer width including its padding
    pub width: i64,
    pub height: i64,
    pub row_h: i64,
    /// how many rows fit (the rest are reported as `+n more`)
    pub shown: usize,
    /// the first row's top edge
    pub first_row: i64,
}

const PANEL_PAD: i64 = 6;
const PANEL_ROW_H: i64 = 13;

/// The panel's geometry for a frame, or `None` when it would not fit. `title` and the row names decide the width.
pub fn panel_layout(w: i64, h: i64, title: &str, names: &[&str]) -> Option<PanelLayout> {
    if w < 120 || h < 80 || names.is_empty() {
        return None;
    }
    // the name column starts after the swatch, and the four flag cells sit at the right edge: all of it counts, or
    // the names are drawn past the panel (measured: the first version clipped every name at the frame edge)
    const SWATCH: i64 = 7;
    let off_marker = PANEL_CELLS as i64 * PANEL_CELL_W + 2;
    let name_w = names.iter().map(|n| n.chars().count() as i64 * 6).max().unwrap_or(60);
    let title_w = title.chars().count() as i64 * 6;
    let text_w = (PANEL_PAD + SWATCH + 6 + name_w.max(title_w) + off_marker).min(w - 20);
    let rows_fit = ((h - 60 - PANEL_PAD * 2 - PANEL_ROW_H) / PANEL_ROW_H).max(1) as usize;
    let shown = names.len().min(rows_fit);
    let extra = if shown < names.len() { PANEL_ROW_H } else { 0 };
    // the last row's glyphs are 11 px tall inside a 13 px row, so the panel needs one more pad to look even
    let height = PANEL_PAD * 3 + PANEL_ROW_H + shown as i64 * PANEL_ROW_H + extra;
    let y0 = PANEL_PAD + 4;
    Some(PanelLayout {
        x0: w - text_w - PANEL_PAD * 2,
        y0,
        width: text_w + PANEL_PAD * 2,
        height,
        row_h: PANEL_ROW_H,
        shown,
        first_row: y0 + PANEL_PAD + PANEL_ROW_H,
    })
}

/// The row a point falls on, when the point is inside the panel and on a row.
pub fn panel_row_at(layout: &PanelLayout, x: f64, y: f64) -> Option<usize> {
    let (x, y) = (x as i64, y as i64);
    let inside = x >= layout.x0
        && x < layout.x0 + layout.width
        && y >= layout.first_row
        && y < layout.first_row + layout.row_h * layout.shown as i64;
    if !inside {
        return None;
    }
    let row = ((y - layout.first_row) / layout.row_h) as usize;
    (row < layout.shown).then_some(row)
}

/// The rectangle of cell `cell` in row `row` of the layer table: `(x, y, w, h)`. Cells are drawn left to right as
/// plot, lock, freeze, on.
pub fn panel_cell_rect(layout: &PanelLayout, row: usize, cell: usize) -> Option<(i64, i64, i64, i64)> {
    if row >= layout.shown || cell >= PANEL_CELLS {
        return None;
    }
    let cells_w = PANEL_CELLS as i64 * PANEL_CELL_W;
    let x0 = layout.x0 + layout.width - PANEL_PAD - cells_w + 1;
    let y = layout.first_row + row as i64 * layout.row_h;
    Some((x0 + cell as i64 * PANEL_CELL_W, y, PANEL_CELL_W, layout.row_h))
}

/// Which row and cell a click hit in the layer table: `(row, cell)`, cells as in [`panel_cell_rect`].
pub fn panel_cell_at(layout: &PanelLayout, x: f64, y: f64) -> Option<(usize, usize)> {
    let row = panel_row_at(layout, x, y)?;
    let cells_w = PANEL_CELLS as i64 * PANEL_CELL_W;
    let x0 = layout.x0 + layout.width - PANEL_PAD - cells_w + 1;
    let px = x as i64;
    if px < x0 || px >= x0 + cells_w {
        return None;
    }
    Some((row, ((px - x0) / PANEL_CELL_W) as usize))
}

/// The canvas grid: lines at a world spacing chosen so they are at least `MIN_PIXELS` apart, which keeps the grid
/// readable at every zoom instead of turning into a solid wash. Drawn before the drawing, inside the canvas band.
pub fn draw_grid(frame: &mut Frame<'_>, view: &crate::view::View, theme: &Theme) {
    // the mockup's grid is readable, not a wash: 16 px between lines at the current zoom
    const MIN_PIXELS: f64 = 16.0;
    let (cx, cy, cw, ch) = frame.canvas();
    if cw < 8.0 || ch < 8.0 || view.zoom <= 0.0 {
        return;
    }
    // the world spacing: 1, 2 or 5 times a power of ten, whichever first gives MIN_PIXELS on screen
    let mut step = 10f64.powf((MIN_PIXELS / view.zoom).log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if step * m * view.zoom >= MIN_PIXELS {
            step *= m;
            break;
        }
    }
    let (x0, y0) = frame.to_world(view, cx, cy + ch);
    let (x1, y1) = frame.to_world(view, cx + cw, cy);
    if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
        return;
    }
    let colour = theme.grid;
    let mut x = (x0 / step).floor() * step;
    let mut guard = 0;
    while x <= x1 && guard < 4096 {
        let (sx, _) = frame.to_screen(view, x, 0.0);
        if sx >= cx && sx < cx + cw {
            frame.fill_rect(sx.round() as i64, cy as i64, 1, ch as i64, colour);
        }
        x += step;
        guard += 1;
    }
    let mut y = (y0 / step).floor() * step;
    guard = 0;
    while y <= y1 && guard < 4096 {
        let (_, sy) = frame.to_screen(view, 0.0, y);
        if sy >= cy && sy < cy + ch {
            frame.fill_rect(cx as i64, sy.round() as i64, cw as i64, 1, colour);
        }
        y += step;
        guard += 1;
    }
}

/// A paper space's sheet: fill the paper rectangle and stroke its edge. The layout's own linework (border, title
/// block) is drawn by `draw_space` afterwards, so this is only the background the sheet sits on.
///
/// What goes *in* them is `draw_viewports`' job: the display layer never walks model geometry into a sheet, so that
/// pass transforms and clips the model into each viewport itself.
pub fn draw_paper(frame: &mut Frame<'_>, space: &Space, view: &crate::view::View, theme: &Theme) {
    let Some(paper) = space.paper else { return };
    let (w, h) = (frame.width as f64, frame.height as f64);
    let (x0, y0) = frame.to_screen(view, paper.min_x, paper.max_y);
    let (x1, y1) = frame.to_screen(view, paper.max_x, paper.min_y);
    let (x0, y0, x1, y1) = (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
    let (x0, y0, x1, y1) = (x0.max(0.0), y0.max(0.0), x1.min(w), y1.min(h));
    if !(x1 > x0 && y1 > y0) {
        return;
    }
    for y in y0 as i64..y1 as i64 {
        for x in x0 as i64..x1 as i64 {
            frame.put(x, y, theme.paper & 0x00FF_FFFF, 255);
        }
    }
    // the sheet's edge, so its size reads even when the drawing on it is empty
    for x in x0 as i64..x1 as i64 {
        frame.put(x, y0 as i64, theme.divider, 255);
        frame.put(x, y1 as i64 - 1, theme.divider, 255);
    }
    for y in y0 as i64..y1 as i64 {
        frame.put(x0 as i64, y, theme.divider, 255);
        frame.put(x1 as i64 - 1, y, theme.divider, 255);
    }
}

/// One sheet viewport: the model → paper transform and the paper rectangle it may paint inside.
///
/// The convention is `cc_cad_geom::geom::viewport_matrix`'s: the model point `(vx, vy)` lands on the sheet point
/// `(cx, cy)` at scale `k = h / view_height`, turned by `twist`. Keeping the same matrix means a sheet drawn here and a
/// sheet plotted to PDF cannot disagree about where the model is.
#[derive(Clone, Copy, Debug)]
struct SheetViewport {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
    e: f64,
    f: f64,
    /// paper-space clip: min_x, min_y, max_x, max_y
    rect: [f64; 4],
}

impl SheetViewport {
    fn new(vp: &cc_drawing::Viewport) -> Option<SheetViewport> {
        if !(vp.w > 0.0 && vp.h > 0.0 && vp.view_height.abs() > 1e-12) {
            return None;
        }
        let k = vp.h / vp.view_height;
        let m = cc_cad_geom::geom::viewport_matrix(vp.cx, vp.cy, vp.vx, vp.vy, k, Some(vp.twist));
        Some(SheetViewport {
            a: m[0],
            b: m[1],
            c: m[2],
            d: m[3],
            e: m[4],
            f: m[5],
            rect: [vp.cx - vp.w / 2.0, vp.cy - vp.h / 2.0, vp.cx + vp.w / 2.0, vp.cy + vp.h / 2.0],
        })
    }

    fn map(&self, x: f64, y: f64) -> (f64, f64) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    /// The model scale this viewport draws at (paper units per model unit), for text heights.
    fn scale(&self) -> f64 {
        (self.a * self.a + self.b * self.b).sqrt()
    }

    fn twist(&self) -> f64 {
        self.b.atan2(self.a)
    }
}

/// Clip a paper-space segment to the viewport's rectangle (Liang-Barsky).
fn clip_to_rect(rect: [f64; 4], mut ax: f64, mut ay: f64, mut bx: f64, mut by: f64) -> Option<[f64; 4]> {
    let [x0, y0, x1, y1] = rect;
    let (dx, dy) = (bx - ax, by - ay);
    let mut t0 = 0.0f64;
    let mut t1 = 1.0f64;
    for (p, q) in [(-dx, ax - x0), (dx, x1 - ax), (-dy, ay - y0), (dy, y1 - ay)] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            t0 = t0.max(r);
        } else {
            t1 = t1.min(r);
        }
        if t0 > t1 {
            return None;
        }
    }
    let (sx, sy) = (ax + t0 * dx, ay + t0 * dy);
    let (ex, ey) = (ax + t1 * dx, ay + t1 * dy);
    ax = sx;
    ay = sy;
    bx = ex;
    by = ey;
    Some([ax, ay, bx, by])
}

/// Clip a convex polygon to a rectangle (Sutherland-Hodgman), for the fills a viewport shows.
fn clip_poly_to_rect(rect: [f64; 4], poly: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let [x0, y0, x1, y1] = rect;
    let mut out: Vec<(f64, f64)> = poly.to_vec();
    // each edge: keep the inside half-plane
    for (axis, bound, keep_greater) in [(0usize, x0, true), (0, x1, false), (1, y0, true), (1, y1, false)] {
        if out.is_empty() {
            return out;
        }
        let inside = |p: (f64, f64)| {
            let v = if axis == 0 { p.0 } else { p.1 };
            if keep_greater { v >= bound } else { v <= bound }
        };
        let mut next = Vec::with_capacity(out.len() + 2);
        for i in 0..out.len() {
            let cur = out[i];
            let prev = out[(i + out.len() - 1) % out.len()];
            let (cin, pin) = (inside(cur), inside(prev));
            if cin {
                if !pin {
                    next.push(intersect_rect(prev, cur, axis, bound));
                }
                next.push(cur);
            } else if pin {
                next.push(intersect_rect(prev, cur, axis, bound));
            }
        }
        out = next;
    }
    out
}

fn intersect_rect(a: (f64, f64), b: (f64, f64), axis: usize, bound: f64) -> (f64, f64) {
    let (av, bv) = if axis == 0 { (a.0, b.0) } else { (a.1, b.1) };
    let t = if (bv - av).abs() < 1e-12 { 0.0 } else { (bound - av) / (bv - av) };
    (a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1))
}

/// The model's pictures inside one sheet viewport: each record's pixel→model affine composed with the viewport's
/// model→paper transform, its clip polygon carried through the same transform, and the frame's clip dropped to the
/// viewport's own rectangle while it draws (`SER146`).
fn draw_viewport_pictures(
    frame: &mut Frame<'_>,
    xf: &SheetViewport,
    view: &crate::view::View,
    model: &Space,
    pictures: &std::collections::HashMap<String, std::rc::Rc<Picture>>,
) {
    if model.images.is_empty() {
        return;
    }
    let (cvx, cvy, cvw, cvh) = frame.canvas();
    // a paper rectangle is an axis-aligned screen rectangle here: the window's view pans and zooms but does not turn
    let (ax, ay) = frame.to_screen(view, xf.rect[0], xf.rect[1]);
    let (bx, by) = frame.to_screen(view, xf.rect[2], xf.rect[3]);
    frame.set_clip(ax.min(bx) as i64, ay.min(by) as i64, (ax.max(bx) - ax.min(bx)) as i64, (ay.max(by) - ay.min(by)) as i64);
    for im in &model.images {
        let [a, b, c, d, e, f] = im.m;
        // paper = xf(model), model = record(pixel): compose so the record maps straight to paper
        let m = [
            xf.a * a + xf.c * b,
            xf.b * a + xf.d * b,
            xf.a * c + xf.c * d,
            xf.b * c + xf.d * d,
            xf.a * e + xf.c * f + xf.e,
            xf.b * e + xf.d * f + xf.f,
        ];
        let clip = im.clip.as_ref().map(|cl| {
            let mut out = Vec::with_capacity(cl.len());
            for [x, y] in cl.as_chunks::<2>().0 {
                let (px, py) = xf.map(*x, *y);
                out.push(px);
                out.push(py);
            }
            out
        });
        let composed = cc_drawing::SpaceImage { m, clip, ..im.clone() };
        draw_one_picture(frame, &composed, view, pictures);
    }
    frame.set_clip(cvx as i64, cvy as i64, cvw as i64, cvh as i64);
}

/// Draw what a sheet's viewports look onto: the model, transformed into each viewport and clipped to it.
///
/// The display layer never walks model geometry into a paper space (`cc_drawing::Space::batches` for a sheet holds
/// only the sheet's own linework), so this takes the model space and its geometry and does that walk per viewport. The
/// transforms come from `Viewport` fields, not from a frontend's own idea of a sheet.
pub fn draw_viewports(
    frame: &mut Frame<'_>,
    sheet: &Space,
    view: &crate::view::View,
    model: &Space,
    geometry: &SpaceGeometry,
    theme: &Theme,
    pictures: &std::collections::HashMap<String, std::rc::Rc<Picture>>,
) {
    if sheet.viewports.is_empty() {
        return;
    }
    let (ox, oy) = geometry.origin;
    for vp in &sheet.viewports {
        let Some(xf) = SheetViewport::new(vp) else { continue };
        for range in &geometry.batches {
            let Some(batch) = model.batches.get(range.batch) else { continue };
            let mut colour = match batch.color {
                Color::Ink => [0, 0, 0, 0],
                Color::Rgb(n) => [((n >> 16) & 0xFF) as u8, ((n >> 8) & 0xFF) as u8, (n & 0xFF) as u8, 128],
            };
            if let Some(first) = first_fill_colour(geometry, range) {
                colour = first;
            } else if let Some(first) = first_line_colour(geometry, range) {
                colour = first;
            }
            let (rgb, code_weight) = decode(colour, theme);
            let lw = if colour[3] & 0x7F == 0 { batch.lw } else { code_weight };
            // LWT on: the drawing's own lineweights, scaled with the view. Off: a hairline, which is what the toggle is for
            let width_px = if frame.lwt { (lw * view.scale()).clamp(1.0, 16.0) } else { 1.0 };
            // fills: clip the polygon to the viewport, then fan it into the raster's triangles
            for tri in triangles(geometry, range) {
                let paper: Vec<(f64, f64)> = tri.iter().map(|p| xf.map(p.0 + ox, p.1 + oy)).collect();
                let clipped = clip_poly_to_rect(xf.rect, &paper);
                if clipped.len() < 3 {
                    continue;
                }
                let first = clipped[0];
                for i in 1..clipped.len() - 1 {
                    let (ax, ay) = frame.to_screen(view, first.0, first.1);
                    let (bx, by) = frame.to_screen(view, clipped[i].0, clipped[i].1);
                    let (cx, cy) = frame.to_screen(view, clipped[i + 1].0, clipped[i + 1].1);
                    frame.triangle([(ax, ay), (bx, by), (cx, cy)], rgb);
                }
            }
            // lines: paper space, clipped, then to the screen
            for seg in segments(geometry, range) {
                let (ax, ay) = xf.map(seg[0] + ox, seg[1] + oy);
                let (bx, by) = xf.map(seg[2] + ox, seg[3] + oy);
                let Some([ax, ay, bx, by]) = clip_to_rect(xf.rect, ax, ay, bx, by) else { continue };
                let (sx0, sy0) = frame.to_screen(view, ax, ay);
                let (sx1, sy1) = frame.to_screen(view, bx, by);
                frame.thick_line(sx0, sy0, sx1, sy1, rgb, width_px);
            }
        }
        // texts: the insertion point transforms, the height scales with the viewport, the rotation adds its twist.
        // A text whose insertion point is outside the viewport is skipped - glyph-level clipping would need a clip
        // rect through the font path, and a label is either in the view or it is not.
        for batch in &model.batches {
            let rgb = match batch.color {
                Color::Ink => theme.ink & 0x00FF_FFFF,
                Color::Rgb(n) => n & 0x00FF_FFFF,
            };
            for t in &batch.texts {
                let (px, py) = xf.map(t.x + ox, t.y + oy);
                if px < xf.rect[0] || px > xf.rect[2] || py < xf.rect[1] || py > xf.rect[3] {
                    continue;
                }
                let (sx, sy) = frame.to_screen(view, px, py);
                let size = (t.h * xf.scale() * view.zoom).clamp(4.0, 400.0);
                frame.text(sx, sy, size, t.rot + xf.twist(), t.mirror, &t.s, rgb, (t.ha, t.va));
            }
        }
        // the model's pictures, through this viewport's transform (`SER146`): after the lines, so a picture is the
        // background they sit on, and clipped to the viewport's rectangle by the frame's own clip
        draw_viewport_pictures(frame, &xf, view, model, pictures);
        // the viewport's own frame, drawn on screen over its contents (as CAD does) so a filled viewport still reads
        let (cx0, cy0) = frame.to_screen(view, xf.rect[0], xf.rect[1]);
        let (cx1, cy1) = frame.to_screen(view, xf.rect[2], xf.rect[3]);
        let (lx, ty) = (cx0.min(cx1), cy0.min(cy1));
        let (rx, by2) = (cx0.max(cx1), cy0.max(cy1));
        for (ax, ay, bx, by) in [(lx, ty, rx, ty), (rx, ty, rx, by2), (rx, by2, lx, by2), (lx, by2, lx, ty)] {
            frame.thick_line(ax, ay, bx, by, theme.divider, 1.0);
        }
    }
}

/// Draw `panel` in the top-right corner, over the drawing. It never covers the status strip, and a long list is cut
/// to what fits (with a `+n more` marker) instead of running off the edge.
pub fn draw_panel(frame: &mut Frame<'_>, panel: &Panel, theme: &Theme) {
    const SWATCH: i64 = 7;
    let (w, h) = (frame.width as i64, frame.height as i64);
    let names: Vec<&str> = panel.rows.iter().map(|r| r.name.as_str()).collect();
    let Some(layout) = panel_layout(w, h, &panel.title, &names) else { return };
    let (x0, y0, width, height) = (layout.x0, layout.y0, layout.width, layout.height);
    // body + border: the panel is opaque, so the drawing behind it does not bleed through the text
    for y in y0..y0 + height {
        for x in x0..x0 + width {
            frame.put(x, y, theme.ruler, 255);
        }
    }
    for x in x0..x0 + width {
        frame.put(x, y0, theme.accent, 255);
        frame.put(x, y0 + height - 1, theme.accent, 255);
    }
    for y in y0..y0 + height {
        frame.put(x0, y, theme.accent, 255);
        frame.put(x0 + width - 1, y, theme.accent, 255);
    }
    frame.text((x0 + PANEL_PAD) as f64, y0 as f64 + 3.0, 11.0, 0.0, false, &panel.title, theme.accent, (0, 3));
    for (i, row) in panel.rows.iter().take(layout.shown).enumerate() {
        let y = layout.first_row + i as i64 * layout.row_h;
        // a colour swatch, then the name; a hidden layer is dimmed rather than struck out, like CAD does
        for dy in 0..SWATCH {
            for dx in 0..SWATCH {
                frame.put(x0 + PANEL_PAD + dx, y + 2 + dy, row.rgb & 0x00FF_FFFF, 255);
            }
        }
        let ink = theme.ink & 0x00FF_FFFF;
        let alpha = if row.off { 110 } else { 255 };
        let label = if row.current { format!("> {}", row.name) } else { format!("  {}", row.name) };
        draw_dim_text(frame, x0 + PANEL_PAD + SWATCH + 6, y, &label, ink, alpha, theme.ruler);
        // the four flag cells: a filled box when the flag is on, hollow when it is not, with its letter under it
        let cells_w = PANEL_CELLS as i64 * PANEL_CELL_W;
        let cells_x = x0 + width - PANEL_PAD - cells_w + 1;
        for (cell, (letter, on)) in [("P", row.plot), ("L", row.locked), ("F", row.frozen), ("O", row.on)].iter().enumerate() {
            let cx = cells_x + cell as i64 * PANEL_CELL_W + 2;
            let cy = y + 3;
            if *on {
                for dy in 0..6 {
                    for dx in 0..6 {
                        frame.put(cx + dx, cy + dy, theme.accent, 255);
                    }
                }
            } else {
                frame.stroke_rect(cx, cy, 6, 6, theme.ink & 0x00FF_FFFF);
            }
            frame.text((cx + 1) as f64, (cy + 6) as f64 - 2.0, 6.0, 0.0, false, letter, theme.ink & 0x00FF_FFFF, (0, 0));
        }
    }
    if layout.shown < panel.rows.len() {
        let y = layout.first_row + layout.shown as i64 * layout.row_h;
        draw_dim_text(
            frame,
            x0 + PANEL_PAD,
            y,
            &format!("+{} more", panel.rows.len() - layout.shown),
            theme.ink & 0x00FF_FFFF,
            160,
            theme.ruler,
        );
    }
}

/// Draw the annotations of a space: one pass over `Space::batches`, because `build_geometry` carries geometry only
/// (texts were never part of the GPU vertex data either).
pub fn draw_texts(frame: &mut Frame<'_>, space: &Space, view: &crate::view::View, theme: &Theme) {
    for batch in &space.batches {
        let rgb = match batch.color {
            Color::Ink => theme.ink & 0x00FF_FFFF,
            Color::Rgb(n) => n & 0x00FF_FFFF,
        };
        for t in &batch.texts {
            let (sx, sy) = frame.to_screen(view, t.x, t.y);
            let size = (t.h * view.zoom).clamp(4.0, 400.0);
            frame.text(sx, sy, size, t.rot, t.mirror, &t.s, rgb, (t.ha, t.va));
        }
    }
}

/// A decoded picture (`SER146`): RGBA pixels, four bytes each, row 0 at the top — the shape `cc-io-cad`'s `raster`
/// gives a PNG or JPEG after its own size caps. The raster does not decode; the app hands it the pixels, so this crate
/// stays free of file formats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Picture {
    /// The bytes this picture holds, for the window's cache budget.
    pub fn bytes(&self) -> usize {
        self.px.len()
    }

    /// One source position's colour and alpha, or `None` outside the picture.
    fn at(&self, u: f64, v: f64) -> Option<(u32, u8)> {
        if u < 0.0 || v < 0.0 {
            return None;
        }
        let x = (u.floor() as usize).min(self.w.checked_sub(1)? as usize);
        let y = (v.floor() as usize).min(self.h.checked_sub(1)? as usize);
        let i = y.checked_mul(self.w as usize)?.checked_add(x)?.checked_mul(4)?;
        let p = self.px.get(i..i.checked_add(4)?)?;
        let rgb = (u32::from(*p.first()?) << 16) | (u32::from(*p.get(1)?) << 8) | u32::from(*p.get(2)?);
        Some((rgb, *p.get(3)?))
    }
}

/// Is `(x, y)` inside the polygon? An even-odd crossing count, the same rule a clipped picture's frame is drawn with.
fn point_in_poly(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let mut inside = false;
    let n = poly.len();
    for i in 0..n {
        let Some(&(x1, y1)) = poly.get(i) else { continue };
        let Some(&(x2, y2)) = poly.get((i + 1) % n) else { continue };
        if (y1 > y) != (y2 > y) && x < (x2 - x1) * (y - y1) / (y2 - y1) + x1 {
            inside = !inside;
        }
    }
    inside
}

/// Draw a space's pictures (`Space::images`) under its linework (`SER146`).
///
/// `pictures` is the window's decode cache, keyed by the file name the drawing gives a picture
/// ([`cc_drawing::SpaceImage::file`]; the display layer has already resolved the layer and the clip). Each record's
/// affine maps *source pixels* to world, so this inverts the whole chain (screen → world → source pixel) once per
/// screen pixel; a clip polygon is tested in source-pixel space, where the record's own inverse puts it. An absent file
/// is skipped silently — the frame and the file name are still drawn by the display layer, so a missing picture is a
/// frame, not an error.
pub fn draw_pictures(
    frame: &mut Frame<'_>,
    space: &Space,
    view: &crate::view::View,
    pictures: &std::collections::HashMap<String, std::rc::Rc<Picture>>,
) {
    for im in &space.images {
        draw_one_picture(frame, im, view, pictures);
    }
}

/// One picture record into the frame, through the view and the record's own affine (the body of [`draw_pictures`],
/// shared with the sheet viewports, which compose their paper transform into a temporary record).
fn draw_one_picture(
    frame: &mut Frame<'_>,
    im: &cc_drawing::SpaceImage,
    view: &crate::view::View,
    pictures: &std::collections::HashMap<String, std::rc::Rc<Picture>>,
) {
    let (cvx, cvy, cvw, cvh) = frame.canvas();
    {
        let Some(pic) = pictures.get(&im.file) else { return };
        if pic.w == 0 || pic.h == 0 || pic.px.len() < (pic.w as usize * pic.h as usize).saturating_mul(4) {
            return;
        }
        let [a, b, c, d, e, f] = im.m;
        let det = a * d - b * c;
        let finite = [a, b, c, d, e, f].iter().all(|v| v.is_finite());
        if !finite || !(det.is_finite() && det.abs() > 1e-300) || !(im.w > 0.0 && im.h > 0.0) {
            return;
        }
        let alpha = im.alpha.unwrap_or(1.0).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            return;
        }
        let to_screen = |u: f64, v: f64| -> (f64, f64) {
            let (wx, wy) = (a * u + c * v + e, b * u + d * v + f);
            let (sx, sy) = view.to_screen(wx, wy, cvw, cvh);
            (sx + cvx, sy + cvy)
        };
        // the picture's four corners on screen decide the pixels worth visiting
        let corners = [to_screen(0.0, 0.0), to_screen(im.w, 0.0), to_screen(im.w, im.h), to_screen(0.0, im.h)];
        if corners.iter().any(|p| !(p.0.is_finite() && p.1.is_finite())) {
            return;
        }
        let pad = 1.0;
        let x0 = corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min).floor().max(cvx).max(0.0) - pad;
        let x1 = corners.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max).ceil().min(cvx + cvw) + pad;
        let y0 = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).floor().max(cvy).max(0.0) - pad;
        let y1 = corners.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).ceil().min(cvy + cvh) + pad;
        if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite()) || x1 < x0 || y1 < y0 {
            return;
        }
        // a clip polygon, when the block has one, in the file's own pixels: world clip → inverse affine → source pixel
        let clip: Option<Vec<(f64, f64)>> = im.clip.as_ref().filter(|c| c.len() >= 6).map(|cl| {
            cl.as_chunks::<2>()
                .0
                .iter()
                .map(|[x, y]| {
                    let (dx, dy) = (x - e, y - f);
                    ((d * dx - c * dy) / det, (a * dy - b * dx) / det)
                })
                .collect()
        });
        let (bx0, bx1, by0, by1) =
            (x0.max(0.0) as i64, x1.min(frame.width as f64) as i64, y0.max(0.0) as i64, y1.min(frame.height as f64) as i64);
        for py in by0..by1 {
            for px in bx0..bx1 {
                // the pixel centre, back through the view and the affine to the file's own pixel grid
                let (wx, wy) = frame.to_world(view, px as f64 + 0.5, py as f64 + 0.5);
                let (dx, dy) = (wx - e, wy - f);
                let u = (d * dx - c * dy) / det;
                let v = (a * dy - b * dx) / det;
                if u < 0.0 || v < 0.0 || u >= im.w || v >= im.h {
                    continue;
                }
                if let Some(poly) = &clip
                    && !point_in_poly(poly, u, v)
                {
                    continue;
                }
                let Some((rgb, src_a)) = pic.at((u / im.w) * f64::from(pic.w), (v / im.h) * f64::from(pic.h)) else { continue };
                // the record's own opacity (a faded picture) times the file's alpha: PNG and JPEG both decode RGBA here
                let a8 = (f64::from(src_a) * alpha).round().clamp(0.0, 255.0) as u8;
                if a8 == 0 {
                    continue;
                }
                frame.put(px, py, rgb, a8);
            }
        }
    }
}

const LINE_STRIDE: usize = 20;
const FILL_STRIDE: usize = 16;

fn first_line_colour(geometry: &SpaceGeometry, range: &BatchRange) -> Option<[u8; 4]> {
    let start = usize::try_from(range.lines.start).ok()?.checked_mul(LINE_STRIDE)?;
    let bytes = geometry.line_bytes.get(start..start.checked_add(LINE_STRIDE)?)?;
    let c = bytes.get(16..20)?;
    Some([*c.first()?, *c.get(1)?, *c.get(2)?, *c.get(3)?])
}

fn first_fill_colour(geometry: &SpaceGeometry, range: &BatchRange) -> Option<[u8; 4]> {
    let start = usize::try_from(range.fills.start).ok()?.checked_mul(FILL_STRIDE)?;
    let bytes = geometry.fill_bytes.get(start..start.checked_add(FILL_STRIDE)?)?;
    let c = bytes.get(8..12)?;
    Some([*c.first()?, *c.get(1)?, *c.get(2)?, *c.get(3)?])
}

/// The visible triangles of one batch: `(x, y)` triples, relative to the space origin.
fn triangles(geometry: &SpaceGeometry, range: &BatchRange) -> Vec<[(f64, f64); 3]> {
    let mut out = Vec::new();
    let (from, to) = (range.fills.start as usize, range.fills.end as usize);
    let mut i = from;
    while i + 2 < to {
        let mut tri = [(0.0, 0.0); 3];
        let mut ok = true;
        for (k, slot) in tri.iter_mut().enumerate() {
            let at = (i + k).saturating_mul(FILL_STRIDE);
            let Some(b) = geometry.fill_bytes.get(at..at.saturating_add(8)) else {
                ok = false;
                break;
            };
            let x = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            let y = f32::from_le_bytes([b[4], b[5], b[6], b[7]]);
            *slot = (f64::from(x), f64::from(y));
        }
        if ok {
            out.push(tri);
        }
        i = i.saturating_add(3);
    }
    out
}

/// The segments of one batch as `[x0, y0, x1, y1]`, relative to the space origin.
fn segments(geometry: &SpaceGeometry, range: &BatchRange) -> Vec<[f64; 4]> {
    let mut out = Vec::new();
    let (from, to) = (range.lines.start as usize, range.lines.end as usize);
    for i in from..to {
        let at = i.saturating_mul(LINE_STRIDE);
        let Some(b) = geometry.line_bytes.get(at..at.saturating_add(16)) else {
            break;
        };
        let f = |o: usize| f64::from(f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]));
        out.push([f(0), f(4), f(8), f(12)]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::View;
    use cc_drawing::{Bounds, SpaceKind};

    /// A viewport whose sheet rectangle is at `(cx, cy)` sized `(w, h)`, looking at model `(vx, vy)`.
    fn vp(cx: f64, cy: f64, (w, h): (f64, f64), (vx, vy): (f64, f64), view_height: f64, twist: f64) -> cc_drawing::Viewport {
        cc_drawing::Viewport { cx, cy, w, h, vx, vy, view_height, twist, frozen: Vec::new() }
    }

    #[test]
    fn a_viewport_maps_its_model_centre_to_its_own_centre() {
        let xf = SheetViewport::new(&vp(100.0, 50.0, (200.0, 100.0), (1000.0, -500.0), 100.0, 0.0)).expect("xf");
        let (px, py) = xf.map(1000.0, -500.0);
        assert!((px - 100.0).abs() < 1e-9 && (py - 50.0).abs() < 1e-9, "model centre -> ({px}, {py})");
        // k = h / view_height = 1: ten model units are ten paper units
        let (px, py) = xf.map(1010.0, -500.0);
        assert!((px - 110.0).abs() < 1e-9 && (py - 50.0).abs() < 1e-9, "one model step -> ({px}, {py})");
        assert!((xf.scale() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_viewport_scale_and_twist_come_from_its_fields() {
        // half scale, a quarter turn: a step along +x in the model becomes a step along -y on the sheet
        let xf = SheetViewport::new(&vp(0.0, 0.0, (100.0, 100.0), (0.0, 0.0), 200.0, core::f64::consts::FRAC_PI_2)).expect("xf");
        assert!((xf.scale() - 0.5).abs() < 1e-9, "scale {}", xf.scale());
        // the matrix's convention is counter-clockwise: +x in the model becomes +y on the sheet
        let (px, py) = xf.map(10.0, 0.0);
        assert!(px.abs() < 1e-9 && (py - 5.0).abs() < 1e-9, "10 along +x -> ({px}, {py})");
    }

    /// A picture attached in the model must show through a sheet's viewport, at the viewport's own scale and clipped
    /// to its rectangle (`SER146`): the model's picture affine composes with the viewport's model→paper matrix.
    #[test]
    fn a_model_picture_shows_through_a_sheet_viewport() {
        use std::collections::HashMap;
        let pic = Picture { w: 1, h: 1, px: vec![255, 122, 17, 255] };
        let mut map: HashMap<String, std::rc::Rc<Picture>> = HashMap::new();
        map.insert("p.png".to_string(), std::rc::Rc::new(pic));
        // the picture covers model (0, 0)..(4, 4); the viewport shows model (0, 0)..(2, 2), so half of it is outside
        let model = Space {
            key: "model".to_string(),
            name: "model".to_string(),
            kind: SpaceKind::Model,
            batches: Vec::new(),
            bounds: Bounds::default(),
            paper: None,
            paper_unit: None,
            viewports: Vec::new(),
            images: vec![cc_drawing::SpaceImage {
                m: [4.0, 0.0, 0.0, -4.0, 0.0, 4.0],
                w: 1.0,
                h: 1.0,
                file: "p.png".to_string(),
                layer: "0".to_string(),
                clip: None,
                alpha: None,
            }],
        };
        let sheet = Space {
            key: "layout:1".to_string(),
            name: "Layout1".to_string(),
            kind: SpaceKind::Paper,
            batches: Vec::new(),
            bounds: Bounds::default(),
            paper: None,
            paper_unit: None,
            viewports: vec![vp(5.0, 5.0, (4.0, 4.0), (1.0, 1.0), 2.0, 0.0)],
            images: Vec::new(),
        };
        let geo = cc_render::build_geometry(&model);
        let mut px = vec![0u32; 100 * 100];
        {
            let mut f = Frame::new(&mut px, 100, 100);
            draw_viewports(&mut f, &sheet, &View { cx: 5.0, cy: 5.0, zoom: 10.0 }, &model, &geo, &Theme::default(), &map);
        }
        let at = |x: usize, y: usize| px.get(y * 100 + x).copied().unwrap_or(0) & 0x00FF_FFFF;
        // the viewport covers paper (3, 3)..(7, 7) → screen (30, 30)..(70, 70)
        assert_eq!(at(40, 40), 0xFF7A11, "the picture is not inside the viewport");
        assert_eq!(at(20, 20), 0, "the picture painted outside the viewport");
        assert_eq!(at(80, 80), 0, "the picture painted past the viewport's right edge");
    }

    #[test]
    fn a_segment_is_clipped_to_the_viewport_rectangle() {
        let rect = [0.0, 0.0, 10.0, 10.0];
        // wholly inside: untouched
        assert_eq!(clip_to_rect(rect, 1.0, 1.0, 9.0, 9.0), Some([1.0, 1.0, 9.0, 9.0]));
        // crossing: cut at the edge
        let c = clip_to_rect(rect, -5.0, 5.0, 15.0, 5.0).expect("crossing");
        assert!((c[0] - 0.0).abs() < 1e-9 && (c[2] - 10.0).abs() < 1e-9, "clipped to {c:?}");
        // wholly outside: nothing
        assert_eq!(clip_to_rect(rect, 20.0, 20.0, 30.0, 30.0), None);
    }

    #[test]
    fn a_fill_is_clipped_to_the_viewport_rectangle() {
        let rect = [0.0, 0.0, 10.0, 10.0];
        let square = [(-5.0, -5.0), (15.0, -5.0), (15.0, 15.0), (-5.0, 15.0)];
        let clipped = clip_poly_to_rect(rect, &square);
        assert!(clipped.len() >= 3, "{clipped:?}");
        for (x, y) in &clipped {
            assert!((-1e-9..=10.0 + 1e-9).contains(x) && (-1e-9..=10.0 + 1e-9).contains(y), "({x}, {y}) escaped");
        }
        // the visible area is the whole rectangle (shoelace, closing edge included)
        let mut area = 0.0;
        for i in 0..clipped.len() {
            let (x0, y0) = clipped[i];
            let (x1, y1) = clipped[(i + 1) % clipped.len()];
            area += x0 * y1 - x1 * y0;
        }
        let area = (area / 2.0).abs();
        assert!((area - 100.0).abs() < 1e-6, "area {area}");
    }

    fn space_with(lines: Vec<Vec<f64>>) -> Space {
        Space {
            key: "model".to_string(),
            name: "Model".to_string(),
            kind: SpaceKind::Model,
            batches: vec![cc_drawing::Batch {
                layer: "0".to_string(),
                color: Color::Rgb(0xFF0000),
                lw: 0.25,
                lines,
                fills: Vec::new(),
                texts: Vec::new(),
            }],
            bounds: Bounds { min_x: 0.0, min_y: 0.0, max_x: 100.0, max_y: 100.0 },
            paper: None,
            paper_unit: None,
            viewports: Vec::new(),
            images: Vec::new(),
        }
    }

    fn painted(pixels: &[u32], background: u32) -> usize {
        pixels.iter().filter(|p| **p != background).count()
    }

    #[test]
    fn an_empty_frame_is_only_the_canvas() {
        let theme = Theme::default();
        let mut px = vec![0u32; 64 * 64];
        let mut f = Frame::new(&mut px, 64, 64);
        f.clear(theme.canvas);
        assert_eq!(painted(&px, theme.canvas), 0);
    }

    #[test]
    fn rotated_text_climbs_the_y_axis_instead_of_lying_along_it() {
        // The assertion is about pixels, so the bitmap face must draw them: on SerenityOS text is recorded for the
        // window's painter by default (SER157), and a recorded run leaves the frame empty.
        let (records, rotated) = (crate::text::records_runs(), crate::text::records_rotated());
        crate::text::set_recording(false);
        crate::text::set_recording_rotated(false);
        // "III" at 90 degrees: the *run* of glyphs, which lies along x unrotated, must lie along y afterwards
        let mut space = space_with(Vec::new());
        space.batches.push(cc_drawing::Batch {
            layer: "T".into(),
            color: cc_drawing::Color::Ink,
            lw: 0.0,
            lines: Vec::new(),
            fills: Vec::new(),
            texts: vec![cc_drawing::Text {
                x: 50.0,
                y: 50.0,
                h: 6.0,
                rot: core::f64::consts::FRAC_PI_2,
                s: "III".into(),
                ha: 0,
                va: 0,
                mirror: false,
            }],
        });
        let mut px = vec![0u32; 400 * 400];
        let mut frame = Frame::new(&mut px, 400, 400);
        frame.clear(0xFF00_0000);
        let view = crate::view::View::fit(&space.bounds, 400.0, 400.0);
        draw_space(&mut frame, &space, &cc_render::build_geometry(&space), &view, &Theme::default());
        draw_texts(&mut frame, &space, &view, &Theme::default());
        let lit = painted(&px, 0xFF00_0000);
        assert!(lit > 0, "the glyph painted nothing");
        // bounding box of the painted pixels must be taller than it is wide
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (usize::MAX, 0usize, usize::MAX, 0usize);
        for (i, p) in px.iter().enumerate() {
            if *p == 0xFF00_0000 {
                continue;
            }
            let (x, y) = (i % 400, i / 400);
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        // the run of three glyphs now climbs: taller than wide
        assert!(max_y - min_y > max_x - min_x, "rotated text box {}x{} is not tall", max_x - min_x, max_y - min_y);
        crate::text::set_recording(records);
        crate::text::set_recording_rotated(rotated);
    }

    #[test]
    fn a_horizontal_line_paints_a_row_through_the_centre() {
        let theme = Theme::default();
        let space = space_with(vec![vec![0.0, 50.0, 100.0, 50.0]]);
        let geometry = cc_render::build_geometry(&space);
        let view = View::fit(&space.bounds, 64.0, 64.0);
        let mut px = vec![0u32; 64 * 64];
        let mut f = Frame::new(&mut px, 64, 64);
        f.clear(theme.canvas);
        draw_space(&mut f, &space, &geometry, &view, &theme);
        let lit = painted(&px, theme.canvas);
        assert!(lit > 30, "painted {lit}");
        // and nothing far from the middle row
        let top = px.get(..64 * 8).map_or(1, |r| painted(r, theme.canvas));
        assert_eq!(top, 0);
    }

    #[test]
    fn a_short_buffer_draws_less_instead_of_panicking() {
        let theme = Theme::default();
        let space = space_with(vec![vec![0.0, 50.0, 100.0, 50.0]]);
        let geometry = cc_render::build_geometry(&space);
        let view = View::fit(&space.bounds, 64.0, 64.0);
        let mut px = vec![0u32; 16];
        let mut f = Frame::new(&mut px, 64, 64);
        f.clear(theme.canvas);
        draw_space(&mut f, &space, &geometry, &view, &theme);
        // no panic is the assertion
    }

    #[test]
    fn ink_is_drawn_in_the_themes_ink_colour_not_black_on_a_dark_canvas() {
        let theme = Theme::default();
        let mut space = space_with(vec![vec![0.0, 50.0, 100.0, 50.0]]);
        if let Some(b) = space.batches.first_mut() {
            b.color = Color::Ink;
        }
        let geometry = cc_render::build_geometry(&space);
        let view = View::fit(&space.bounds, 64.0, 64.0);
        let mut px = vec![0u32; 64 * 64];
        let mut f = Frame::new(&mut px, 64, 64);
        f.clear(theme.canvas);
        draw_space(&mut f, &space, &geometry, &view, &theme);
        let has_ink = px.iter().any(|p| (p & 0x00FF_FFFF) == (theme.ink & 0x00FF_FFFF));
        assert!(has_ink);
    }

    /// The four cells sit inside the row, on the row's right, and they do not reach the name: a click there is the
    /// flag's, and it maps back to the cell it came from.
    #[test]
    fn the_layer_tables_four_cells_are_inside_the_row_and_map_back() {
        let names = ["0", "WALLS", "A-VERY-LONG-LAYER-NAME"];
        let layout = panel_layout(1024, 768, "LAYERS", &names).expect("a layout");
        for row in 0..layout.shown {
            for cell in 0..PANEL_CELLS {
                let (x, y, w, h) = panel_cell_rect(&layout, row, cell).expect("a cell");
                assert!(x >= layout.x0 && x + w <= layout.x0 + layout.width, "cell {cell} of row {row} leaves the panel");
                assert!(y >= layout.first_row && y + h <= layout.first_row + layout.shown as i64 * layout.row_h);
                assert_eq!(panel_cell_at(&layout, (x + 2) as f64, (y + 2) as f64), Some((row, cell)));
            }
            // the row's left half is not a cell: that is the name, which makes the layer current or toggles it
            let (x, y, _, h) = panel_cell_rect(&layout, row, 0).expect("a cell");
            assert_eq!(panel_cell_at(&layout, (layout.x0 + 4) as f64, (y + h / 2) as f64), None);
            assert!(x > layout.x0 + 40, "the cells start too far left, over the name");
        }
    }

    /// A picture's own pixels, at the four corners the record's affine names. The source is 2x2 (red, green / blue,
    /// yellow), the record maps source pixels straight to a 2x2-unit square, and the view is 10 px a unit: each source
    /// pixel must cover a 10x10 block of screen, in the file's own top-left-first order.
    #[test]
    fn a_picture_maps_its_source_pixels_through_the_record_affine() {
        use std::collections::HashMap;
        let pic = Picture { w: 2, h: 2, px: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 255] };
        let mut map: HashMap<String, std::rc::Rc<Picture>> = HashMap::new();
        map.insert("p.png".to_string(), std::rc::Rc::new(pic));
        let space = Space {
            key: "model".to_string(),
            name: "model".to_string(),
            kind: SpaceKind::Model,
            batches: Vec::new(),
            bounds: Bounds::default(),
            paper: None,
            paper_unit: None,
            viewports: Vec::new(),
            // source (u, v) -> (u, 2 - v) world, so v = 0 is the top row
            images: vec![cc_drawing::SpaceImage {
                m: [1.0, 0.0, 0.0, -1.0, 0.0, 2.0],
                w: 2.0,
                h: 2.0,
                file: "p.png".to_string(),
                layer: "0".to_string(),
                clip: None,
                alpha: None,
            }],
        };
        let mut px = vec![0u32; 40 * 40];
        {
            let mut f = Frame::new(&mut px, 40, 40);
            draw_pictures(&mut f, &space, &View { cx: 1.0, cy: 1.0, zoom: 10.0 }, &map);
        }
        let at = |x: usize, y: usize| px.get(y * 40 + x).copied().unwrap_or(0) & 0x00FF_FFFF;
        assert_eq!(at(11, 11), 0xFF0000, "the file's top-left pixel is not at the world square's top left");
        assert_eq!(at(28, 11), 0x00FF00, "the file's top-right pixel is not at the top right");
        assert_eq!(at(11, 28), 0x0000FF, "the file's bottom-left pixel is not at the bottom left");
        assert_eq!(at(28, 28), 0xFFFF00, "the file's bottom-right pixel is not at the bottom right");
        assert_eq!(at(0, 0), 0, "the picture painted outside its own square");
    }

    /// The two clips a picture has: the record's opacity (a faded picture) and its clip polygon, plus the frame's own
    /// clip, which must hold as it does for lines (SER128).
    #[test]
    fn a_faded_clipped_picture_respects_its_frame_and_the_frames_own_clip() {
        use std::collections::HashMap;
        let pic = Picture { w: 2, h: 1, px: vec![255, 0, 0, 255, 0, 0, 255, 255] };
        let mut map: HashMap<String, std::rc::Rc<Picture>> = HashMap::new();
        map.insert("p.png".to_string(), std::rc::Rc::new(pic));
        // the left half of a 2x1 picture: the clip polygon cuts at u = 1, in world x (0..1 is kept)
        let mut space = Space {
            key: "model".to_string(),
            name: "model".to_string(),
            kind: SpaceKind::Model,
            batches: Vec::new(),
            bounds: Bounds::default(),
            paper: None,
            paper_unit: None,
            viewports: Vec::new(),
            images: vec![cc_drawing::SpaceImage {
                m: [1.0, 0.0, 0.0, -1.0, 0.0, 1.0],
                w: 2.0,
                h: 1.0,
                file: "p.png".to_string(),
                layer: "0".to_string(),
                clip: Some(vec![0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0]),
                alpha: Some(0.5),
            }],
        };
        let mut px = vec![0x00FF_FFFFu32; 40 * 40];
        {
            let mut f = Frame::new(&mut px, 40, 40);
            draw_pictures(&mut f, &space, &View { cx: 1.0, cy: 0.5, zoom: 10.0 }, &map);
        }
        // world x 0..2 -> screen 10..30, world y 1 (top) -> 5, 0 -> 15. The kept half is the red left pixel,
        // blended 50% over the white canvas; the blue right pixel is outside the clip polygon.
        let at = |x: usize, y: usize| px.get(y * 40 + x).copied().unwrap_or(0) & 0x00FF_FFFF;
        assert_eq!(at(12, 18), 0x00FF7F7F, "the faded red pixel is not half-blended over the canvas");
        assert_eq!(at(28, 18), 0x00FF_FFFF, "the clip polygon did not keep the blue half out");

        // the frame's clip drops the picture the way it drops a line
        let mut px = vec![0u32; 40 * 40];
        {
            let mut f = Frame::new(&mut px, 40, 40);
            f.set_clip(0, 0, 5, 5);
            draw_pictures(&mut f, &space, &View { cx: 1.0, cy: 0.5, zoom: 10.0 }, &map);
        }
        assert!(px.iter().all(|p| *p == 0), "the picture painted outside the frame's clip");

        // an unpainted record: no opaque pixels
        space.images[0].alpha = Some(0.0);
        let mut px = vec![0u32; 40 * 40];
        {
            let mut f = Frame::new(&mut px, 40, 40);
            draw_pictures(&mut f, &space, &View { cx: 1.0, cy: 0.5, zoom: 10.0 }, &map);
        }
        assert!(px.iter().all(|p| *p == 0), "a fully transparent picture painted pixels");
    }

    /// A line must not paint outside the frame's clip: the drawing lives inside the canvas band, and a preview that
    /// leaves it used to draw over the menu bar (found on the target).
    #[test]
    fn a_line_respects_the_frames_clip() {
        let (w, h) = (64usize, 48usize);
        let mut pixels = vec![0u32; w * h];
        let mut frame = Frame::new(&mut pixels, w, h);
        frame.clear(0);
        frame.set_clip(16, 16, 16, 16);
        // a line right across the whole frame: only the clipped square may change
        frame.wu_line(0.0, 0.0, 63.0, 47.0, 0xFF4EA1FF);
        frame.wu_line(0.0, 47.0, 63.0, 0.0, 0xFF4EA1FF);
        let mut inside_painted = 0;
        for y in 0..h {
            for x in 0..w {
                let inside = (16..32).contains(&x) && (16..32).contains(&y);
                let painted = pixels[y * w + x] != 0;
                if !inside {
                    assert!(!painted, "pixel ({x}, {y}) is outside the clip and was painted");
                } else if painted {
                    inside_painted += 1;
                }
            }
        }
        // and the part inside the clip really was drawn (the two diagonals cross it)
        assert!(inside_painted > 8, "the clipped part of the line is missing: {inside_painted} pixels");
    }
}
