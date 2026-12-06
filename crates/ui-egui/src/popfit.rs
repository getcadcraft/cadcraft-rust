//! Pop-ups kept on screen (0.12.1 `app-popfit.js`): a menu, a list at the pointer or a computed tip that would cross an
//! edge is moved back inside the window before it is drawn — right and bottom overflow first (the way a menu opens),
//! then left and top, and a pop-up larger than the window is pinned to its top left with a margin. The reference's
//! `fit()` also flips a menu above the pointer when below has no room; egui's own popups do that, and the lists this port
//! places by hand (the cycling list, the quick tip) use [`place`] so a small window never eats them.
//!
//! Pure geometry so the edge cases are tested without a GUI: the window only calls [`place`] with the anchor's rectangle
//! and the pop-up's measured size.

/// A pop-up's or an anchor's rectangle in screen points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }
}

/// The margin the reference keeps from every edge (`app-popfit.js`'s 4 px, the menu's own shadow included).
pub const MARGIN: f32 = 4.0;

/// Where a pop-up of `size` whose anchor is `anchor` goes so it stays inside `screen`: right of and below the anchor
/// when it fits, else moved left/up; never outside the screen plus [`MARGIN`]. A pop-up larger than the screen starts at
/// the screen's top left plus the margin (its far edge is clipped, which is the reference's behaviour for an overlong
/// menu: it scrolls, but egui clips).
pub fn place(anchor: Rect, size: (f32, f32), screen: Rect) -> (f32, f32) {
    let (w, h) = (size.0.max(0.0), size.1.max(0.0));
    let min_x = screen.x + MARGIN;
    let min_y = screen.y + MARGIN;
    let max_x = (screen.right() - MARGIN - w).max(min_x);
    let max_y = (screen.bottom() - MARGIN - h).max(min_y);
    let mut x = anchor.x;
    let mut y = anchor.bottom();
    if x > max_x {
        // to the left of the anchor, as a menu near the right edge opens
        x = anchor.x - w;
    }
    x = x.clamp(min_x, max_x);
    if y > max_y {
        y = anchor.y - h;
    }
    y = y.clamp(min_y, max_y);
    (x, y)
}

/// Does a pop-up of `size` at `pos` stay on screen? (The cycling list asks before it keeps a position.)
pub fn inside(pos: (f32, f32), size: (f32, f32), screen: Rect) -> bool {
    pos.0 >= screen.x && pos.1 >= screen.y && pos.0 + size.0 <= screen.right() && pos.1 + size.1 <= screen.bottom()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::new(0.0, 0.0, 1000.0, 700.0)
    }

    #[test]
    fn a_menu_that_fits_opens_below_its_anchor() {
        let (x, y) = place(Rect::new(100.0, 50.0, 80.0, 20.0), (200.0, 150.0), screen());
        assert_eq!((x, y), (100.0, 70.0));
    }

    #[test]
    fn a_menu_near_the_right_edge_moves_left_and_stays_on_screen() {
        let (x, y) = place(Rect::new(950.0, 50.0, 40.0, 20.0), (200.0, 150.0), screen());
        assert_eq!(y, 70.0);
        assert!(x + 200.0 <= 1000.0 - MARGIN + 0.01);
        assert!(x >= MARGIN);
    }

    #[test]
    fn a_menu_near_the_bottom_flips_above() {
        let (x, y) = place(Rect::new(100.0, 680.0, 80.0, 20.0), (200.0, 150.0), screen());
        assert_eq!(x, 100.0);
        assert!(y + 150.0 <= 700.0 - MARGIN + 0.01);
        assert!(y >= MARGIN);
    }

    #[test]
    fn a_popup_bigger_than_the_screen_is_pinned_inside_the_margin() {
        let (x, y) = place(Rect::new(500.0, 400.0, 10.0, 10.0), (1200.0, 900.0), screen());
        assert_eq!((x, y), (MARGIN, MARGIN));
        assert!(!inside((x, y), (1200.0, 900.0), screen()));
    }

    #[test]
    fn inside_knows_the_edges() {
        assert!(inside((4.0, 4.0), (100.0, 100.0), screen()));
        assert!(!inside((950.0, 4.0), (100.0, 100.0), screen()));
        assert!(!inside((4.0, 650.0), (100.0, 100.0), screen()));
    }
}
