//! "The menus do not fit this window" (0.12.1 `app-fit.js`, owner 2026-11-01): a moment after the layout settles, the
//! drawing area is measured against the window. When it has under 40 % of the window's height (or 260 px), or the top
//! bars reach past 45 % of it, or the drawing has under 20 % of the window's *area* (side panels and tables count), the
//! window asks one question:
//!
//!   Yes, tighten it       one scrolling toolbar row, icons only if still short (Settings › Toolbar rows / Top area)
//!   No, not now           no more questions in this run
//!   Don't ask again       remembered in the one "Don't show this again" list (Settings › Messages you hid)
//!   Learn more            the layout choices and full screen, with buttons for Settings and full screen
//!
//! Nothing changes without the Yes. The measurement is pure ([`measure`]) and the thresholds are the reference's, so the
//! rule is tested without a window; [`FitUi`] holds the question's state and the window draws it.

/// The reference's `FIT`: `share` and `band` are fractions of the window, `minPx` a floor for a short drawing, `area` the
/// smallest acceptable share of the window's area.
pub const SHARE: f64 = 0.4;
pub const BAND: f64 = 0.45;
pub const MIN_PX: f64 = 260.0;
pub const AREA: f64 = 0.2;
/// The reference waits this long after the page settles (and after a resize) before it asks again.
pub const SETTLE_MS: f64 = 1800.0;

/// Why the question is asked: the height is short, or the drawing's share of the window's area is small.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Height,
    Area,
}

/// The measurement `app-fit.js` `measure()` returns.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measure {
    pub tight: bool,
    /// the drawing's room as shown to the person (1 for a drawing that covers the window)
    pub share: f64,
    /// how far down the window the top bars reach, 0–1
    pub top: f64,
    pub height: f64,
    pub window: f64,
    /// the drawing's share of the window's area
    pub area: f64,
    pub why: Option<Why>,
}

/// `measure()`: `canvas` = the drawing's (width, height) in points, `None` when the app has none yet; `top` = how far
/// down the window the top bars reach (0–1); `window` = (width, height).
pub fn measure(canvas: Option<(f64, f64)>, window: (f64, f64), top: f64) -> Measure {
    let (ww, wh) = (window.0.max(0.0), window.1.max(0.0));
    if wh <= 0.0 {
        return Measure { tight: false, share: 1.0, top, height: 0.0, window: wh, area: 1.0, why: None };
    }
    let top = top.clamp(0.0, 1.0);
    let Some((cw, ch)) = canvas.filter(|c| c.0 > 0.0 && c.1 > 0.0) else {
        let tight = top > BAND;
        return Measure { tight, share: 1.0 - top, top, height: 0.0, window: wh, area: 1.0 - top, why: tight.then_some(Why::Height) };
    };
    let covers = ch / wh > 0.9 && ww > 0.0 && cw / ww > 0.9;
    let area = if ww > 0.0 { ((cw * ch) / (ww * wh)).min(1.0) } else { 1.0 };
    let short = if covers { top > BAND } else { ch / wh < SHARE || ch < MIN_PX || (top > BAND && ch / wh < 0.6) };
    let small = !covers && area < AREA;
    Measure {
        tight: short || small,
        share: if covers { 1.0 - top } else { ch / wh },
        top,
        height: ch,
        window: wh,
        area,
        why: if short {
            Some(Why::Height)
        } else if small {
            Some(Why::Area)
        } else {
            None
        },
    }
}

/// The question's state in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FitUi {
    /// the dialog is on screen
    pub open: bool,
    /// the Learn more page is shown in the dialog
    pub more: bool,
    /// the last time the window was measured (egui's seconds)
    pub last: f64,
    /// "No, not now": no more questions in this run
    pub no_more: bool,
    /// "Don't ask again" (the shared hidden list owns the memory; this mirrors it for the frame)
    pub never: bool,
    /// what the last measurement said, for the dialog's words
    pub last_measure: Option<Measure>,
}

/// Should the window ask now? `settled` = the window has been this layout for [`SETTLE_MS`]; an open dialog is never
/// interrupted (the caller checks `modals`), and a person's "No" or "Don't ask again" is honoured.
pub fn should_ask(fit: &FitUi, m: Measure, now: f64, settled_at: f64) -> bool {
    m.tight && !fit.open && !fit.no_more && !fit.never && (now - settled_at) * 1000.0 >= SETTLE_MS && (now - fit.last) * 1000.0 >= SETTLE_MS
}

fn tr(k: &str, vars: &[(&str, String)]) -> String {
    crate::edit::lang_text(k, vars)
}

/// Measure the window this frame and, when the drawing is short, ask the one question. Nothing changes without the Yes.
pub fn window(app: &mut crate::UiApp, ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    if app.started == 0.0 {
        app.started = now;
    }
    if !app.fit.open {
        if app.settings.open
            || app.plot.open
            || app.psdlg.open
            || app.layer_states.open
            || app.units.pending.is_some()
            || app.choose.is_some()
        {
            app.fit.last = now;
            return;
        }
        let win = ctx.content_rect();
        let canvas = app.last_canvas.map(|(_x, _y, w, h)| (w, h));
        let top = app.last_canvas.map_or(0.0, |(_x, y, _w, _h)| if win.height() > 0.0 { y / f64::from(win.height()) } else { 0.0 });
        let m = measure(canvas, (win.width().into(), win.height().into()), top);
        app.fit.last_measure = Some(m);
        if should_ask(&app.fit, m, now, app.started) {
            app.fit.open = true;
            app.fit.more = false;
        } else {
            return;
        }
    }
    let m = app.fit.last_measure.unwrap_or(Measure {
        tight: true,
        share: 0.0,
        top: 0.0,
        height: 0.0,
        window: 0.0,
        area: 0.0,
        why: Some(Why::Height),
    });
    let t = app.tokens;
    let mut open = true;
    let (mut yes, mut no, mut never, mut more) = (false, false, false, false);
    let mut settings = false;
    let mut back = false;
    let title = tr("shell.fit.title", &[]);
    egui::Window::new(title)
        .id(egui::Id::unique("cc_fit_ask"))
        .collapsible(false)
        .resizable(false)
        .default_width(460.0)
        .open(&mut open)
        .pivot(egui::Align2::CENTER_CENTER)
        .show(ctx, |ui| {
            if app.fit.more {
                ui.label(tr("shell.fit.more.lead", &[]));
                for k in ["shell.fit.more.1", "shell.fit.more.2", "shell.fit.more.3", "shell.fit.more.4", "shell.fit.more.5"] {
                    ui.label(egui::RichText::new(format!("• {}", tr(k, &[]))).small().color(t.text_dim));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.add(crate::shell::Btn::new(tr("shell.fit.settings", &[]))).clicked() {
                        settings = true;
                    }
                    if ui.add(crate::shell::Btn::new(tr("shell.fit.full", &[]))).clicked() {
                        crate::shell::note(ui, &t, &tr("shell.fit.full.hint", &[]));
                    }
                    if ui.add(crate::shell::Btn::new(tr("shell.fit.back", &[]))).clicked() {
                        back = true;
                    }
                });
                return;
            }
            let (key, pct) = if m.why == Some(Why::Area) {
                ("shell.fit.why.area", (m.area * 100.0).round())
            } else {
                ("shell.fit.why", (m.share * 100.0).round())
            };
            ui.label(tr(key, &[("pct", format!("{pct}"))]));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr("shell.fit.switch", &[])).small().color(t.text_dim));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add(crate::shell::Btn::new(tr("shell.fit.more", &[]))).clicked() {
                    more = true;
                }
                if ui.add(crate::shell::Btn::new(tr("shell.fit.never", &[]))).clicked() {
                    never = true;
                }
                if ui.add(crate::shell::Btn::new(tr("shell.fit.no", &[]))).clicked() {
                    no = true;
                }
                let yes_key = if m.why == Some(Why::Area) { "shell.fit.yes.area" } else { "shell.fit.yes" };
                if ui.add(crate::shell::Btn::primary(tr(yes_key, &[]))).clicked() {
                    yes = true;
                }
            });
        });
    if !open {
        no = true;
    }
    if more {
        app.fit.more = true;
    } else if back {
        app.fit.more = false;
    } else if yes {
        app.cadset.toolbar_rows = crate::layout::Rows::One.as_str().to_string();
        app.fit.open = false;
        app.message = tr("shell.fit.done", &[("n", "0".into())]);
    } else if no {
        app.fit.no_more = true;
        app.fit.open = false;
    } else if never {
        app.fit.never = true;
        app.cadset.hidden.fit = true;
        app.fit.open = false;
        app.message = tr("shell.fit.never.said", &[]);
    } else if settings {
        app.fit.open = false;
        app.run("settings.show", &crate::Params { name: Some("app:shell.layout".into()), ..Default::default() }).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_window_with_short_menus_is_asked_about() {
        // 1440 × 560, the owner's screenshot: the drawing is a thin strip under tall bars
        let m = measure(Some((1440.0, 180.0)), (1440.0, 560.0), 0.55);
        assert!(m.tight);
        assert_eq!(m.why, Some(Why::Height));
        assert!((m.height - 180.0).abs() < 1e-9);
    }

    #[test]
    fn a_drawing_with_plenty_of_room_is_not() {
        let m = measure(Some((1200.0, 700.0)), (1400.0, 900.0), 0.18);
        assert!(!m.tight);
        assert_eq!(m.why, None);
    }

    #[test]
    fn a_drawing_with_a_small_share_of_the_area_is_asked_about() {
        // side panels and tables leave the drawing 15 % of the window's area
        let m = measure(Some((420.0, 500.0)), (1400.0, 1000.0), 0.15);
        assert!(m.tight);
        assert_eq!(m.why, Some(Why::Area));
    }

    #[test]
    fn a_canvas_that_covers_the_window_is_judged_by_the_bars() {
        let covers = measure(Some((1400.0, 1000.0)), (1400.0, 1000.0), 0.5);
        assert!(covers.tight);
        let bars_fit = measure(Some((1400.0, 1000.0)), (1400.0, 1000.0), 0.2);
        assert!(!bars_fit.tight);
    }

    #[test]
    fn no_canvas_means_only_the_bars_tell() {
        assert!(measure(None, (1200.0, 800.0), 0.5).tight);
        assert!(!measure(None, (1200.0, 800.0), 0.2).tight);
        assert!(!measure(Some((1.0, 1.0)), (0.0, 0.0), 1.0).tight);
    }

    #[test]
    fn the_question_waits_for_the_layout_to_settle_and_respects_a_no() {
        let m = measure(Some((1440.0, 180.0)), (1440.0, 560.0), 0.55);
        let mut f = FitUi::default();
        assert!(!should_ask(&f, m, 1.0, 0.5));
        assert!(should_ask(&f, m, 3.0, 0.5));
        f.no_more = true;
        assert!(!should_ask(&f, m, 3.0, 0.5));
        f.no_more = false;
        f.never = true;
        assert!(!should_ask(&f, m, 3.0, 0.5));
        f.never = false;
        f.open = true;
        assert!(!should_ask(&f, m, 3.0, 0.5));
    }
}
