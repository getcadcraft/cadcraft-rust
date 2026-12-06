//! The view transform for the SerenityOS window: world (drawing units, Y up) → window pixels (Y down).
//!
//! One place computes it, the way [`cc_render::View2D`] does for the GPU path: a centre, a zoom (pixels per
//! drawing unit) and the window size. Nothing here knows about pixels; [`crate::raster`] applies it.

/// The visible window of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// world x at the centre of the window
    pub cx: f64,
    /// world y at the centre of the window
    pub cy: f64,
    /// pixels per drawing unit
    pub zoom: f64,
}

/// Zoom is clamped so `to_screen` stays finite and the arithmetic does not lose the drawing.
pub const ZOOM_MIN: f64 = 1e-9;
pub const ZOOM_MAX: f64 = 1e9;

impl Default for View {
    fn default() -> Self {
        View { cx: 0.0, cy: 0.0, zoom: 1.0 }
    }
}

impl View {
    /// A view that fits `bounds` (world) into `width`×`height` pixels with a 5 % margin, centred.
    pub fn fit(bounds: &cc_drawing::Bounds, width: f64, height: f64) -> View {
        if width <= 0.0 || height <= 0.0 || bounds.is_empty() {
            return View::default();
        }
        let w = (bounds.max_x - bounds.min_x).max(1e-9);
        let h = (bounds.max_y - bounds.min_y).max(1e-9);
        let zoom = ((width / w).min(height / h) * 0.95).clamp(ZOOM_MIN, ZOOM_MAX);
        View { cx: (bounds.min_x + bounds.max_x) / 2.0, cy: (bounds.min_y + bounds.max_y) / 2.0, zoom }
    }

    /// World → pixels. Y is flipped: a drawing is Y-up, a window is Y-down.
    pub fn to_screen(&self, x: f64, y: f64, width: f64, height: f64) -> (f64, f64) {
        ((x - self.cx) * self.zoom + width / 2.0, height / 2.0 - (y - self.cy) * self.zoom)
    }

    /// Pixels → world.
    pub fn to_world(&self, px: f64, py: f64, width: f64, height: f64) -> (f64, f64) {
        ((px - width / 2.0) / self.zoom + self.cx, (height / 2.0 - py) / self.zoom + self.cy)
    }

    /// Drag the drawing by a pointer delta in pixels.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        if !(dx.is_finite() && dy.is_finite()) || self.zoom <= 0.0 {
            return;
        }
        self.cx -= dx / self.zoom;
        self.cy += dy / self.zoom;
    }

    /// Zoom by `factor` while keeping the world point under (`px`, `py`) where it is.
    pub fn zoom_at(&mut self, factor: f64, px: f64, py: f64, width: f64, height: f64) {
        if !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let (wx, wy) = self.to_world(px, py, width, height);
        self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        // put (wx, wy) back under the cursor at the new zoom
        self.cx = wx - (px - width / 2.0) / self.zoom;
        self.cy = wy + (py - height / 2.0) / self.zoom;
    }

    /// How wide one drawing unit is on screen.
    pub fn scale(&self) -> f64 {
        self.zoom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_centre_of_the_view_is_the_centre_of_the_window() {
        let v = View { cx: 10.0, cy: 5.0, zoom: 2.0 };
        let (x, y) = v.to_screen(10.0, 5.0, 800.0, 600.0);
        assert!((x - 400.0).abs() < 1e-9 && (y - 300.0).abs() < 1e-9);
    }

    #[test]
    fn y_is_flipped_between_the_drawing_and_the_window() {
        let v = View { cx: 0.0, cy: 0.0, zoom: 1.0 };
        let (_, y_up) = v.to_screen(0.0, 10.0, 800.0, 600.0);
        let (_, y_down) = v.to_screen(0.0, -10.0, 800.0, 600.0);
        assert!(y_up < y_down);
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let mut v = View { cx: 3.0, cy: -2.0, zoom: 0.5 };
        let (before_x, before_y) = v.to_world(123.0, 456.0, 800.0, 600.0);
        v.zoom_at(3.0, 123.0, 456.0, 800.0, 600.0);
        let (after_x, after_y) = v.to_world(123.0, 456.0, 800.0, 600.0);
        assert!((before_x - after_x).abs() < 1e-6, "{before_x} vs {after_x}");
        assert!((before_y - after_y).abs() < 1e-6, "{before_y} vs {after_y}");
    }

    #[test]
    fn pan_moves_the_drawing_with_the_pointer() {
        let mut v = View { cx: 0.0, cy: 0.0, zoom: 2.0 };
        v.pan(10.0, 4.0);
        // The drawing follows the pointer: 10 px right at 2 px/unit moves the view centre 5 units left;
        // 4 px down moves it 2 units up, because the window is Y-down and the drawing is Y-up.
        assert!((v.cx + 5.0).abs() < 1e-9, "{}", v.cx);
        assert!((v.cy - 2.0).abs() < 1e-9, "{}", v.cy);
    }

    #[test]
    fn a_degenerate_bounds_does_not_produce_a_nan_view() {
        let b = cc_drawing::Bounds { min_x: 0.0, min_y: 0.0, max_x: 0.0, max_y: 0.0 };
        let v = View::fit(&b, 800.0, 600.0);
        assert!(v.zoom.is_finite() && v.zoom > 0.0);
    }
}
