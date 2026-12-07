//! `viewstate.js`'s Open side: a drawing opens on the view it was saved at, or zoomed to its extents (0.12.1 ORS2.13,
//! the setting `openView`). The record itself and its file form are [`cc_io_cad::viewstate`]; this module is what an Open
//! does with it, kept apart from the window so it can be tested.

use cc_cad::Doc;
use cc_io_cad::viewstate::{self, ViewState};

/// The two values of the setting `openView`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenView {
    /// the view the file was saved at
    #[default]
    Restore,
    /// zoomed to the drawing's extents (the setting's other value)
    Extents,
}

/// `saved.openView === 'extents' ? 'extents' : 'restore'` (anything else is the default).
pub fn open_view_mode(saved: Option<&str>) -> OpenView {
    match saved {
        Some("extents") => OpenView::Extents,
        _ => OpenView::Restore,
    }
}

/// A drawing's extents, as `view.extents()` gives them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extents {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

/// The drawing's saved view (`doc.meta.viewState`), cleaned.
pub fn saved_view(doc: &Doc) -> Option<ViewState> {
    viewstate::from_meta(&doc.meta)
}

/// `saneView(vs, b, aspect)`: a view of this drawing — its rectangle touches the extents, and its size is not absurd next
/// to them (another program writes a default view of the world, or of a unit square, into a file it never zoomed).
pub fn sane_view(vs: &ViewState, b: Option<&Extents>, aspect: f64) -> bool {
    let Some(b) = b else { return true };
    if !(b.max_x >= b.min_x) {
        return true;
    }
    let w = (b.max_x - b.min_x).max(1e-9);
    let h = (b.max_y - b.min_y).max(1e-9);
    let size = w.max(h);
    if vs.h < size * 1e-5 || vs.h > size * 1e5 {
        return false;
    }
    let aspect = if aspect > 0.0 { aspect } else { 1.6 };
    let hw = (vs.h * aspect) / 2.0;
    let hh = vs.h / 2.0;
    vs.cx + hw >= b.min_x && vs.cx - hw <= b.max_x && vs.cy + hh >= b.min_y && vs.cy - hh <= b.max_y
}

/// What a window's view is: its centre and zoom, and its size in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub cx: f64,
    pub cy: f64,
    pub zoom: f64,
    pub w: f64,
    pub h: f64,
}

/// `applyViewState(view, doc, { mode })`: put the saved view back after `fit()`. → true when it moved the model view.
///
/// A sheet open on load gets its own view; the model's view waits for the person's way back to it (the reference stores
/// it on the view's per-space map, which is window state and not ported here).
pub fn apply(vs: Option<&ViewState>, view: &mut View, extents: Option<&Extents>, in_model: bool, mode: OpenView) -> bool {
    if mode == OpenView::Extents {
        return false;
    }
    let Some(vs) = vs else { return false };
    if !(view.h > 0.0) {
        return false;
    }
    let aspect = if view.w > 0.0 && view.h > 0.0 { view.w / view.h } else { 1.6 };
    if !sane_view(vs, if in_model { extents } else { None }, aspect) {
        return false;
    }
    if !in_model {
        return false;
    }
    view.cx = vs.cx;
    view.cy = vs.cy;
    view.zoom = view.h / vs.h;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use cc_io_cad::viewstate::SheetView;
    use std::collections::BTreeMap;

    fn vs(cx: f64, cy: f64, h: f64) -> ViewState {
        ViewState { cx, cy, h, sheets: BTreeMap::new() }
    }

    #[test]
    fn the_setting_has_the_references_two_values() {
        assert_eq!(open_view_mode(Some("extents")), OpenView::Extents);
        assert_eq!(open_view_mode(Some("restore")), OpenView::Restore);
        assert_eq!(open_view_mode(Some("nonsense")), OpenView::Restore);
        assert_eq!(open_view_mode(None), OpenView::Restore);
    }

    #[test]
    fn a_sane_view_touches_the_extents_and_is_not_absurd() {
        assert!(sane_view(&vs(0.0, 0.0, 100.0), None, 1.6));
        assert!(sane_view(&vs(0.0, 0.0, 100.0), Some(&Extents { min_x: -50.0, min_y: -50.0, max_x: 50.0, max_y: 50.0 }), 1.6));
        let b = Extents { min_x: -50.0, min_y: -50.0, max_x: 50.0, max_y: 50.0 };
        assert!(sane_view(&vs(0.0, 0.0, 120.0), Some(&b), 1.6));
        assert!(!sane_view(&vs(0.0, 0.0, 0.00001), Some(&b), 1.6));
        assert!(!sane_view(&vs(1e9, 0.0, 120.0), Some(&b), 1.6));
    }

    #[test]
    fn applying_restores_the_centre_and_the_zoom() {
        let b = Extents { min_x: 0.0, min_y: 0.0, max_x: 100.0, max_y: 100.0 };
        let v = vs(50.0, 50.0, 100.0);
        let mut view = View { cx: 0.0, cy: 0.0, zoom: 1.0, w: 1600.0, h: 1000.0 };
        assert!(apply(Some(&v), &mut view, Some(&b), true, OpenView::Restore));
        assert_eq!((view.cx, view.cy, view.zoom), (50.0, 50.0, 10.0));
        let mut view2 = View { cx: 0.0, cy: 0.0, zoom: 1.0, w: 1600.0, h: 1000.0 };
        assert!(!apply(Some(&v), &mut view2, Some(&b), true, OpenView::Extents));
        assert_eq!(view2, View { cx: 0.0, cy: 0.0, zoom: 1.0, w: 1600.0, h: 1000.0 });
    }

    #[test]
    fn a_sheet_open_on_load_keeps_the_models_view_for_the_way_back() {
        let mut sheets = BTreeMap::new();
        sheets.insert("Sheet 1".to_string(), SheetView { cx: 1.0, cy: 2.0, h: 3.0 });
        let v = ViewState { cx: 50.0, cy: 50.0, h: 100.0, sheets };
        let mut view = View { cx: 0.0, cy: 0.0, zoom: 1.0, w: 1600.0, h: 1000.0 };
        assert!(!apply(Some(&v), &mut view, None, false, OpenView::Restore));
        assert_eq!(view.cx, 0.0);
    }
}
