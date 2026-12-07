//! "I'm new…": 0.12.1's first-run guided tour (`devshell/site/assets/js/app-newhere.js` and its include).
//!
//! Five steps — Welcome, The eight apps, Settings, Help and information, You're set — as the reference has them. It is a
//! card beside the work, not a modal: a ring marks the real control it is talking about, and "Show me" presses that
//! control. The reference only rings two steps (`[data-settings-open]` and `[data-help-open]`); this module names every
//! step's anchor, and the two shell steps the port draws itself (Welcome and The eight apps) point at the app name in
//! the app bar rather than inventing a control. You're set points at the card itself.
//!
//! **The one memory.** The offer, finishing and skipping write the same `Hidden::newhere` flag S8a's "Messages you hid"
//! list reads (`shell.hidden.newhere`), so the list's "Show again" brings the offer back; the tour itself can always be
//! opened from Help › I'm new…, as the reference allows. `cc-tours`/`cc-newhere` become `CadSet::tour_auto` and that
//! flag; there is no second store.
//!
//! **What is pure here.** The steps, the progress, start/resume/finish/skip/close, the offer's 3.5 s gate, and the
//! layout maths (the card's bottom-right box, the ring's 4 px halo, and stepping the card round the ring). The overlay
//! in [`window`] only draws them; the crate has no GUI test harness, so the state machine and geometry are what the tests
//! below pin, not pixels.

use egui::{Pos2, Rect, Vec2};

use crate::layout::Hidden;

/// The five steps of the reference's tour.
pub const TOTAL: usize = 5;
/// The reference's one-time offer waits 3.5 s for the app to settle (`setTimeout(maybeOffer, 3500)`).
pub const OFFER_DELAY_S: f64 = 3.5;
/// The card's width, the reference's `min(25rem, 100vw - 2rem)` at a 16 px root (400 px, less the window's 2 × 16 px).
pub const CARD_W: f32 = 400.0;
/// The reference's `1rem` inset from the window's edges.
pub const MARGIN: f32 = 16.0;
/// The reference's `pad = 4` around the marked control.
pub const RING_PAD: f32 = 4.0;

/// What a step points at. The reference's two rings plus the app bar for the two shell steps and the card itself for
/// the last one; an anchor that is not on screen draws no ring, as the reference's `target()` returning null does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// the app's name and swatch in the app bar (Welcome, The eight apps)
    AppBar,
    /// the gear that opens Settings (step 3)
    Settings,
    /// the question-circle that opens the Help panel (step 4)
    Help,
    /// no control: the card is the anchor (You're set)
    Card,
}

/// A step of the tour: its id, the heading's catalog key and the control it marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: StepId,
    pub title: &'static str,
    pub anchor: Anchor,
}

/// The five steps, in the reference's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepId {
    Welcome,
    Apps,
    Settings,
    Help,
    Done,
}

const WELCOME: Step = Step { id: StepId::Welcome, title: "shell.newhere.welcome.h", anchor: Anchor::AppBar };
const APPS_STEP: Step = Step { id: StepId::Apps, title: "shell.newhere.apps.h", anchor: Anchor::AppBar };
const SETTINGS_STEP: Step = Step { id: StepId::Settings, title: "shell.newhere.settings.h", anchor: Anchor::Settings };
const HELP_STEP: Step = Step { id: StepId::Help, title: "shell.newhere.help.h", anchor: Anchor::Help };
const DONE_STEP: Step = Step { id: StepId::Done, title: "shell.newhere.done.h", anchor: Anchor::Card };

/// The reference's `STEPS`: welcome, apps, settings, help, done.
pub const STEPS: [Step; TOTAL] = [WELCOME, APPS_STEP, SETTINGS_STEP, HELP_STEP, DONE_STEP];

/// The eight app slugs in the reference's order, which is also the order of [`TASKS`] and the hub's tiles.
pub const APPS: [&str; 8] = ["cadcraft", "bimcraft", "modelcraft", "markupcraft", "takeoffcraft", "civilcraft", "detailcraft", "partcraft"];

/// What the person mostly does (`shell.newhere.task.*`), in the reference's order; the matching app is suggested in
/// step 2. `TASKS[0]` ("draft") suggests CadCraft, and so on.
pub const TASKS: [&str; 8] = ["draft", "building", "model", "markup", "takeoff", "civil", "detail", "parts"];

/// The app a task suggests (the reference's `APPS[task]`; the two lists are in the same order).
pub fn suggested_app(task: usize) -> &'static str {
    TASKS.get(task).and_then(|_| APPS.get(task)).copied().unwrap_or("cadcraft")
}

/// The rectangles the window recorded for the anchors last frame. Missing = the control was not drawn (a narrow frame,
/// a dialog covering the bar): the step draws no ring, as the reference's `target()` returns null.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchors {
    pub app_bar: Option<Rect>,
    pub settings: Option<Rect>,
    pub help: Option<Rect>,
}

impl Anchors {
    /// The rectangle for an anchor, or None for [`Anchor::Card`] and a control not on screen.
    pub fn rect(&self, anchor: Anchor) -> Option<Rect> {
        match anchor {
            Anchor::AppBar => self.app_bar,
            Anchor::Settings => self.settings,
            Anchor::Help => self.help,
            Anchor::Card => None,
        }
    }
}

/// What the card is showing and what it remembers this run. The shared "don't show again" flag is [`Hidden::newhere`],
/// not a field here (see the module comment).
#[derive(Clone, Debug, PartialEq)]
pub struct Tour {
    pub open: bool,
    /// 0..TOTAL; the reference's `at`
    pub at: usize,
    /// the index into [`TASKS`] the person picked (`shell.newhere.task.*`)
    pub task: usize,
    /// a shell dialog (Settings, About) took the card's place; it returns to the same step when the dialog closes
    pub away: bool,
    /// the one-time offer has been shown this run; it is not shown a second time
    pub offer_seen: bool,
    /// the card's size last frame, for the next frame's bottom-right placement
    pub card_size: Vec2,
    /// the controls the app bar drew last frame
    pub anchors: Anchors,
}

impl Default for Tour {
    fn default() -> Self {
        Tour {
            open: false,
            at: 0,
            task: 0,
            away: false,
            offer_seen: false,
            card_size: Vec2::new(CARD_W, 560.0),
            anchors: Anchors::default(),
        }
    }
}

impl Tour {
    /// The step showing now (the first step if `at` were ever out of range, which the setters prevent).
    pub fn step(&self) -> Step {
        self.at_step().unwrap_or(WELCOME)
    }

    /// The step at `at`, or None when it is out of range.
    pub fn at_step(&self) -> Option<Step> {
        STEPS.get(self.at).copied()
    }

    /// The reference's progress line: 1-based step and the total.
    pub fn progress(&self) -> (usize, usize) {
        (self.at.saturating_add(1).min(TOTAL), TOTAL)
    }

    /// The last step's button reads Finish; every other step's reads Next.
    pub fn is_last(&self) -> bool {
        self.at.saturating_add(1) >= TOTAL
    }

    /// Open at a step (`cadcraftNewHere.open(step)`; the reference clamps 0..STEPS.length-1).
    pub fn open_at(&mut self, at: usize) {
        self.at = at.min(TOTAL.saturating_sub(1));
        self.open = true;
        self.away = false;
    }

    /// Help › I'm new… / the offer's "Show me around": the first step.
    pub fn start(&mut self) {
        self.open_at(0);
    }

    /// The card came back after Settings or About closed: same step, not a restart.
    pub fn resume(&mut self) {
        if self.open {
            self.away = false;
        }
    }

    /// Settings or About opened over the card: it steps aside but keeps `at`.
    pub fn step_aside(&mut self) {
        if self.open {
            self.away = true;
        }
    }

    /// After a dialog closes, take the card back on the same step. Callers pass whether a shell modal is still open.
    pub fn tick(&mut self, modal_open: bool) {
        if self.open && !modal_open {
            self.away = false;
        }
    }

    /// Next; at the last step this is Finish (the reference's Next button becomes Finish). Returns whether it closed.
    pub fn advance(&mut self, hidden: &mut Hidden) -> bool {
        if self.is_last() {
            self.finish(hidden);
            true
        } else {
            self.at = self.at.saturating_add(1);
            false
        }
    }

    /// Back (the reference's non-toast Back button; the port's compact card reaches it with the left arrow).
    pub fn back(&mut self) -> bool {
        if self.at > 0 {
            self.at -= 1;
            true
        } else {
            false
        }
    }

    /// Finish: the reference's `close('done')`; the shared list remembers it.
    pub fn finish(&mut self, hidden: &mut Hidden) {
        hidden.newhere = true;
        self.close();
    }

    /// Skip the whole tour: the reference's `close('skipped')`; the shared list remembers it.
    pub fn skip(&mut self, hidden: &mut Hidden) {
        hidden.newhere = true;
        self.close();
    }

    /// The X / Escape: the reference marks `skipped` only when nothing was remembered before, so a finished tour stays
    /// finished and its own state is not overwritten.
    pub fn close_button(&mut self, hidden: &mut Hidden) {
        if !hidden.newhere {
            hidden.newhere = true;
        }
        self.close();
    }

    /// Escape and the X share the reference's path.
    pub fn escape(&mut self, hidden: &mut Hidden) {
        self.close_button(hidden);
    }

    /// Close without touching the memory (the reference's `close(null)`: `cadcraftNewHere.close()`).
    pub fn close(&mut self) {
        self.open = false;
        self.away = false;
    }

    /// The task picker (`#nh-task`): 0..TASKS.len()-1, anything else keeps the last.
    pub fn set_task(&mut self, task: usize) {
        self.task = task.min(TASKS.len().saturating_sub(1));
    }

    /// The app step's "Suggested for you".
    pub fn suggested(&self) -> &'static str {
        suggested_app(self.task)
    }

    /// Should the one-time offer appear now? The reference: no memory, tours on, no card, no dialog, and the app has
    /// settled for 3.5 s (`started` is the frame clock when the window first drew).
    pub fn offer_due(&self, hidden: &Hidden, auto: bool, modal_open: bool, now: f64, started: f64) -> bool {
        !self.open && !self.offer_seen && !hidden.newhere && auto && !modal_open && started > 0.0 && now - started >= OFFER_DELAY_S
    }

    /// Mark the offer shown (the reference appends it and leaves it until an answer).
    pub fn show_offer(&mut self) {
        self.offer_seen = true;
    }

    /// Is the offer on screen? Once shown, a dialog opening hides it and closing brings it back; it does not reappear
    /// after "No thanks" or after the tour itself has started.
    pub fn offer_visible(&self, hidden: &Hidden, auto: bool, modal_open: bool) -> bool {
        self.offer_seen && !self.open && !hidden.newhere && auto && !modal_open
    }

    /// "Show me around": the offer becomes the tour's first step.
    pub fn accept_offer(&mut self) {
        self.offer_seen = false;
        self.open_at(0);
    }

    /// "No thanks": the shared list remembers it, and the offer goes away.
    pub fn dismiss_offer(&mut self, hidden: &mut Hidden) {
        hidden.newhere = true;
        self.offer_seen = false;
    }
}

/// The ring's rectangle: the control's rectangle grown by [`RING_PAD`], clipped to the window. A control partly off
/// screen keeps the part that shows, as the reference's box would.
pub fn ring_rect(target: Rect, viewport: Rect) -> Rect {
    target.expand(RING_PAD).intersect(viewport)
}

/// The card's size at a window: the reference's width, never wider than the window less two margins, and never taller
/// than the window less two margins (a card larger than the window is the window's size, not a negative rect).
pub fn card_size(viewport: Rect, wanted: Vec2) -> Vec2 {
    let w = CARD_W.min((viewport.width() - 2.0 * MARGIN).max(1.0)).max(1.0);
    let h = wanted.y.max(0.0).min((viewport.height() - 2.0 * MARGIN).max(1.0)).max(1.0);
    Vec2::new(w, h)
}

/// Where the card goes: bottom-right of the window, 16 px in; if that would cover the ring, try bottom-left, top-right,
/// then top-left, and keep bottom-right when every corner overlaps (a tiny window). The result is always inside the
/// viewport (clamped after the corner is chosen).
pub fn card_rect(viewport: Rect, wanted: Vec2, ring: Option<Rect>) -> Rect {
    let size = card_size(viewport, wanted);
    let corners = [
        Pos2::new(viewport.right() - MARGIN - size.x, viewport.bottom() - MARGIN - size.y),
        Pos2::new(viewport.left() + MARGIN, viewport.bottom() - MARGIN - size.y),
        Pos2::new(viewport.right() - MARGIN - size.x, viewport.top() + MARGIN),
        Pos2::new(viewport.left() + MARGIN, viewport.top() + MARGIN),
    ];
    let mut chosen = corners.first().copied().unwrap_or(viewport.left_top());
    if let Some(ring) = ring {
        for corner in corners {
            let r = Rect::from_min_size(corner, size);
            if !r.expand(8.0).intersects(ring) {
                chosen = corner;
                break;
            }
        }
    }
    let r = Rect::from_min_size(chosen, size);
    // a window smaller than the card still gets a rect with its top-left inside the window
    Rect::from_min_size(
        Pos2::new(
            r.left().max(viewport.left()).min(viewport.right() - r.width().max(0.0)),
            r.top().max(viewport.top()).min(viewport.bottom() - r.height().max(0.0)),
        ),
        size,
    )
}

/// Where the one-time offer goes: bottom-right, 16 px in, the reference's `.nh-offer` at `min(20rem, 100vw - 2rem)`.
pub fn offer_rect(viewport: Rect, wanted: Vec2) -> Rect {
    let w = 320.0f32.min((viewport.width() - 2.0 * MARGIN).max(1.0)).max(1.0);
    let h = wanted.y.max(0.0).min((viewport.height() - 2.0 * MARGIN).max(1.0)).max(1.0);
    Rect::from_min_size(
        Pos2::new(
            (viewport.right() - MARGIN - w).max(viewport.left() + MARGIN),
            (viewport.bottom() - MARGIN - h).max(viewport.top() + MARGIN),
        ),
        Vec2::new(w, h),
    )
}

use egui::RichText;

use crate::{Params, UiApp};

// ---------------------------------------------------------------------------------------------- the window's part

/// The tour's commands, as every UI command is: reachable headless through `UiApp::run` too.
pub const UI_COMMANDS: &[(&str, &str, &str, &str)] = &[
    ("app.newhere", "I'm new…", "", "{} → the guided tour (0.12.1 devshell app-newhere.js), from the first step"),
    ("tour.open", "Tour: a step", "", "{index?: 0–4} → opens the tour at that step (default 0)"),
    ("tour.next", "Tour: next", "", "{} → the next step; at the last step this finishes and remembers it"),
    ("tour.back", "Tour: back", "", "{}"),
    ("tour.close", "Tour: close", "", "{} → closes; remembers it as skipped when it was not remembered before"),
    ("tour.skip", "Tour: skip", "", "{} → closes and remembers it"),
    ("tour.task", "Tour: what you mostly do", "", "{index: 0–7} → the task the eight-apps step suggests an app for"),
    ("tour.offer.no", "Tour: no thanks", "", "{} → the one-time offer's No thanks"),
];

pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    match id {
        "app.newhere" => app.tour.start(),
        "tour.open" => app.tour.open_at(params.index.unwrap_or(0)),
        "tour.next" => {
            app.tour.advance(&mut app.cadset.hidden);
        }
        "tour.back" => {
            app.tour.back();
        }
        "tour.close" => app.tour.close_button(&mut app.cadset.hidden),
        "tour.skip" => app.tour.skip(&mut app.cadset.hidden),
        "tour.task" => {
            let i = params.index.ok_or("tour.task: index 0–7 is required")?;
            app.tour.set_task(i);
        }
        "tour.offer.no" => app.tour.dismiss_offer(&mut app.cadset.hidden),
        other => return Err(format!("tour: no command {other}")),
    }
    Ok(())
}

/// What the card's widgets asked for this frame, applied after its `Window` closure (the reference's event handlers).
enum Act {
    Next,
    Close,
    Task(usize),
    Presentation(&'static str),
    TourAuto(bool),
    Settings,
    Help,
    About,
}

/// The card, the ring and (once the app has settled) the one-time offer, over the live window. Called after every other
/// window so the card is on top; it steps aside while Settings or About is open and comes back on the same step.
pub fn window(app: &mut UiApp, ctx: &egui::Context) {
    // The reference hides the card while a shell dialog is open and brings it back on the same step when it closes.
    let shell_modal = app.settings.open || app.about.open;
    app.tour.tick(!shell_modal);
    if app.tour.open && shell_modal {
        app.tour.step_aside();
    }
    if app.tour.open && !app.tour.away {
        let acted = card(app, ctx);
        if !acted {
            keys(app, ctx);
        }
        return;
    }
    // The one-time offer waits for the app to settle and never covers a dialog (the reference's `maybeOffer`).
    let modal = app.settings.open
        || app.about.open
        || app.fit.open
        || app.plot.open
        || app.psdlg.open
        || app.layer_states.open
        || app.choose.is_some()
        || app.caddlg.qs.is_some()
        || app.caddlg.find.is_some()
        || app.units.pending.is_some();
    let now = ctx.input(|i| i.time);
    if app.tour.offer_due(&app.cadset.hidden, app.cadset.tour_auto, modal, now, app.started) {
        app.tour.show_offer();
    }
    if app.tour.offer_visible(&app.cadset.hidden, app.cadset.tour_auto, modal) {
        offer(app, ctx);
    }
}

/// The card's keyboard: Enter and the right arrow go on (Finish at the last step), the left arrow back, Escape closes
/// exactly as the X does. The reference's card handles Escape itself and leaves every other key to the focused control;
/// in egui the focused control (a combo, a checkbox) keeps Enter and the arrows, and only an unfocused card uses them.
fn keys(app: &mut UiApp, ctx: &egui::Context) {
    let (left, right, enter, esc) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::ArrowLeft),
            i.key_pressed(egui::Key::ArrowRight),
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if esc {
        app.tour.escape(&mut app.cadset.hidden);
        return;
    }
    if !ctx.memory(|m| m.focused().is_none()) {
        return;
    }
    if right || enter {
        app.tour.advance(&mut app.cadset.hidden);
    } else if left {
        app.tour.back();
    }
}

/// The ring around the anchored control: the reference's 3 px ink border, a paper halo and the 4 px pad.
fn draw_ring(ctx: &egui::Context, r: Rect, t: crate::theme::Tokens) {
    egui::Area::new(egui::Id::unique("cc_tour_ring")).order(egui::Order::Foreground).fixed_pos(r.min).interactable(false).show(ctx, |ui| {
        let _ = ui.allocate_exact_size(r.size(), egui::Sense::hover());
        let local = Rect::from_min_size(Pos2::ZERO, r.size());
        ui.painter().rect_stroke(local, 4.0, egui::Stroke::new(6.0, t.panel), egui::StrokeKind::Middle);
        ui.painter().rect_stroke(local, 4.0, egui::Stroke::new(3.0, t.rule), egui::StrokeKind::Middle);
    });
}

/// Draw the card and apply what its buttons asked for. Returns whether anything was applied (the keyboard is then left
/// alone this frame, so a click and an Enter cannot advance twice).
fn card(app: &mut UiApp, ctx: &egui::Context) -> bool {
    let t = app.tokens;
    let viewport = ctx.content_rect();
    let step = app.tour.step();
    let ring = app.tour.anchors.rect(step.anchor).map(|r| ring_rect(r, viewport));
    if let Some(r) = ring {
        draw_ring(ctx, r, t);
    }
    let size = card_size(viewport, app.tour.card_size);
    let pos = card_rect(viewport, app.tour.card_size, ring).min;
    let mut act: Option<Act> = None;
    let resp = egui::Window::new("tour")
        .id(egui::Id::unique("cc_tour"))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .movable(false)
        .order(egui::Order::Foreground)
        .current_pos(pos)
        .frame(
            egui::Frame::new()
                .fill(t.panel)
                .stroke(egui::Stroke::new(2.0, t.rule))
                .corner_radius(egui::CornerRadius::same(t.radius))
                .inner_margin(egui::Margin { left: 12, right: 12, top: 10, bottom: 10 }),
        )
        .show(ctx, |ui| {
            ui.set_width((size.x - 24.0).max(120.0));
            ui.set_max_height((size.y - 20.0).max(100.0));
            ui.spacing_mut().item_spacing.y = 6.0;
            // step n of 5, and the X that closes (the reference's one button, Next, with the X beside it)
            ui.horizontal(|ui| {
                let (n, total) = app.tour.progress();
                ui.label(
                    RichText::new(crate::edit::lang_text("shell.newhere.step", &[("n", n.to_string()), ("total", total.to_string())]))
                        .size(12.0)
                        .color(t.text_dim),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("×").on_hover_text(crate::edit::lang_text("shell.newhere.close", &[])).clicked() {
                        act = Some(Act::Close);
                    }
                });
            });
            ui.label(RichText::new(crate::edit::lang_text(step.title, &[])).font(crate::theme::head(20.0)).color(t.text_strong));
            dots(ui, &t, app.tour.at);
            let body_h = (size.y - 152.0).max(80.0);
            egui::ScrollArea::vertical().max_height(body_h).auto_shrink([false, true]).id_salt("cc_tour_body").show(ui, |ui| {
                body(app, ui, &t, step.id, &mut act);
            });
            ui.add_space(2.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if app.tour.is_last() {
                    crate::edit::lang_text("shell.newhere.finish", &[])
                } else {
                    crate::edit::lang_text("shell.newhere.next", &[])
                };
                if ui.add(crate::shell::Btn::primary(label)).clicked() {
                    act = Some(Act::Next);
                }
            });
        });
    if let Some(r) = resp {
        app.tour.card_size = r.response.rect.size();
    }
    let Some(act) = act else {
        return false;
    };
    match act {
        Act::Next => {
            app.tour.advance(&mut app.cadset.hidden);
        }
        Act::Close => app.tour.close_button(&mut app.cadset.hidden),
        Act::Task(i) => app.tour.set_task(i),
        Act::Presentation(v) => {
            app.cadset.presentation = v.to_string();
            app.run_ui("settings.set", &Params { name: Some(format!("cad.presentation={v}")), ..Default::default() });
        }
        Act::TourAuto(on) => {
            app.run_ui(
                "settings.set",
                &Params { name: Some(format!("cad.tour_auto={}", if on { "on" } else { "off" })), ..Default::default() },
            );
        }
        Act::Settings => {
            app.tour.step_aside();
            app.run_ui("settings.open", &Params::default());
        }
        Act::Help => app.run_ui("help.toggle", &Params::default()),
        Act::About => {
            app.tour.step_aside();
            app.run_ui("app.about", &Params::default());
        }
    }
    true
}

/// The five dots: past (dim), current (ink), future (outline).
fn dots(ui: &mut egui::Ui, t: &crate::theme::Tokens, at: usize) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for i in 0..TOTAL {
            let (r, _) = ui.allocate_exact_size(Vec2::new(7.0, 7.0), egui::Sense::hover());
            let c = r.center();
            if i == at {
                ui.painter().circle_filled(c, 3.5, t.text_strong);
            } else if i < at {
                ui.painter().circle_filled(c, 3.0, t.text_dim);
            } else {
                ui.painter().circle_stroke(c, 3.0, egui::Stroke::new(1.0, t.line));
            }
        }
    });
}

/// One step's words and the control it wants pressed. Every string here is 0.12.1's own `shell.newhere.*` (the overlay
/// catalog), not a new one; the app names use the hub's list and the reference's `shell.newhere.app.*` lines.
fn body(app: &mut UiApp, ui: &mut egui::Ui, t: &crate::theme::Tokens, id: StepId, act: &mut Option<Act>) {
    match id {
        StepId::Welcome => {
            ui.label(RichText::new(crate::edit::lang_text("shell.newhere.welcome.p", &[("app", app_name(app))])).size(14.0));
            bullet(ui, &crate::edit::lang_text("shell.newhere.welcome.apps", &[]));
            bullet(ui, &crate::edit::lang_text("shell.newhere.welcome.settings", &[]));
            bullet(ui, &crate::edit::lang_text("shell.newhere.welcome.help", &[]));
            ui.add_space(4.0);
            let current = app.tour.task;
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::edit::lang_text("shell.newhere.welcome.ask", &[])).size(14.0));
                egui::ComboBox::from_id_salt("cc_tour_task").width(250.0).selected_text(task_word(current)).show_ui(ui, |ui| {
                    for i in 0..TASKS.len() {
                        if ui.selectable_label(i == current, task_word(i)).clicked() {
                            *act = Some(Act::Task(i));
                        }
                    }
                });
            });
            crate::shell::note(ui, t, &crate::edit::lang_text("shell.newhere.welcome.skip", &[]));
        }
        StepId::Apps => {
            ui.label(RichText::new(crate::edit::lang_text("shell.newhere.apps.p", &[])).size(14.0));
            let here = app.active_app();
            let suggested = app.tour.suggested();
            for (slug, name, _, _) in crate::hub::APPS {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(name).strong());
                    if slug == here {
                        ui.label(RichText::new(crate::edit::lang_text("shell.newhere.apps.here", &[])).small().color(t.accent));
                    } else if slug == suggested {
                        ui.label(RichText::new(crate::edit::lang_text("shell.newhere.apps.pick", &[])).small().color(t.accent));
                    }
                });
                ui.label(RichText::new(app_word(slug)).small().color(t.text_dim));
            }
        }
        StepId::Settings => {
            ui.label(RichText::new(crate::edit::lang_text("shell.newhere.settings.p", &[])).size(14.0));
            bullet(ui, &crate::edit::lang_text("shell.newhere.settings.l1", &[("app", app_name(app))]));
            bullet(ui, &crate::edit::lang_text("shell.newhere.settings.l2", &[]));
            bullet(ui, &crate::edit::lang_text("shell.newhere.settings.l3", &[]));
            bullet(ui, &crate::edit::lang_text("shell.newhere.settings.l4", &[]));
            ui.add_space(3.0);
            let mode = crate::workspace::Mode::parse(&app.cadset.presentation).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(crate::edit::lang_text("shell.newhere.settings.layout", &[])).size(14.0));
                egui::ComboBox::from_id_salt("cc_tour_style").width(190.0).selected_text(crate::lang::cad(mode.label_key())).show_ui(
                    ui,
                    |ui| {
                        for m in crate::workspace::MODES {
                            if ui.selectable_label(m == mode, crate::lang::cad(m.label_key())).clicked() {
                                *act = Some(Act::Presentation(m.as_str()));
                            }
                        }
                    },
                );
            });
            crate::shell::note(ui, t, &crate::edit::lang_text("shell.newhere.settings.layout.what", &[]));
            let mut auto = app.cadset.tour_auto;
            if ui.checkbox(&mut auto, crate::edit::lang_text("shell.newhere.settings.tours", &[])).changed() {
                *act = Some(Act::TourAuto(auto));
            }
            ui.add_space(3.0);
            if app.tour.anchors.settings.is_some() {
                if ui.add(crate::shell::Btn::new(crate::edit::lang_text("shell.newhere.settings.open", &[]))).clicked() {
                    *act = Some(Act::Settings);
                }
            } else {
                crate::shell::note(ui, t, &crate::edit::lang_text("shell.newhere.settings.none", &[]));
            }
        }
        StepId::Help => {
            ui.label(RichText::new(crate::edit::lang_text("shell.newhere.help.p", &[])).size(14.0));
            if app.tour.anchors.help.is_some() {
                help_row(ui, t, "shell.newhere.help.panel", "shell.newhere.help.panel.what", false, act);
            }
            help_row(ui, t, "shell.newhere.help.about", "shell.newhere.help.about.what", true, act);
            crate::shell::note(ui, t, &crate::edit::lang_text("shell.newhere.help.visit", &[]));
        }
        StepId::Done => {
            ui.label(RichText::new(crate::edit::lang_text("shell.newhere.done.p", &[])).size(14.0));
            bullet(ui, &crate::edit::lang_text("shell.newhere.done.help", &[("key", "F1".into())]));
            bullet(ui, &crate::edit::lang_text("shell.newhere.done.settings", &[("key", "Ctrl+,".into())]));
            bullet(ui, &crate::edit::lang_text("shell.newhere.done.again", &[]));
        }
    }
}

fn help_row(ui: &mut egui::Ui, t: &crate::theme::Tokens, name: &str, what: &str, about: bool, act: &mut Option<Act>) {
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(crate::edit::lang_text(name, &[])).strong());
            ui.label(RichText::new(crate::edit::lang_text(what, &[])).small().color(t.text_dim));
        });
        if ui.add(crate::shell::Btn::new(crate::edit::lang_text("shell.newhere.help.show", &[]))).clicked() {
            *act = Some(if about { Act::About } else { Act::Help });
        }
    });
}

fn bullet(ui: &mut egui::Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label("•");
        ui.label(RichText::new(text).size(14.0));
    });
}

/// The app's name as the reference's welcome line says it.
fn app_name(app: &UiApp) -> String {
    crate::hub::APPS.iter().find(|a| a.0 == app.active_app()).map_or_else(|| "CadCraft Studio".to_string(), |a| a.1.to_string())
}

/// `shell.newhere.task.*`, one literal at a time (the language check walks the literals).
fn task_word(i: usize) -> String {
    match i {
        0 => crate::edit::lang_text("shell.newhere.task.draft", &[]),
        1 => crate::edit::lang_text("shell.newhere.task.building", &[]),
        2 => crate::edit::lang_text("shell.newhere.task.model", &[]),
        3 => crate::edit::lang_text("shell.newhere.task.markup", &[]),
        4 => crate::edit::lang_text("shell.newhere.task.takeoff", &[]),
        5 => crate::edit::lang_text("shell.newhere.task.civil", &[]),
        6 => crate::edit::lang_text("shell.newhere.task.detail", &[]),
        7 => crate::edit::lang_text("shell.newhere.task.parts", &[]),
        _ => String::new(),
    }
}

/// `shell.newhere.app.<slug>`, one literal at a time (the language check walks the literals).
fn app_word(slug: &str) -> String {
    match slug {
        "cadcraft" => crate::edit::lang_text("shell.newhere.app.cadcraft", &[]),
        "bimcraft" => crate::edit::lang_text("shell.newhere.app.bimcraft", &[]),
        "modelcraft" => crate::edit::lang_text("shell.newhere.app.modelcraft", &[]),
        "markupcraft" => crate::edit::lang_text("shell.newhere.app.markupcraft", &[]),
        "takeoffcraft" => crate::edit::lang_text("shell.newhere.app.takeoffcraft", &[]),
        "civilcraft" => crate::edit::lang_text("shell.newhere.app.civilcraft", &[]),
        "detailcraft" => crate::edit::lang_text("shell.newhere.app.detailcraft", &[]),
        "partcraft" => crate::edit::lang_text("shell.newhere.app.partcraft", &[]),
        _ => String::new(),
    }
}

/// The one-time offer: the reference's one line (the question in bold), No thanks and Show me around.
fn offer(app: &mut UiApp, ctx: &egui::Context) {
    let t = app.tokens;
    let viewport = ctx.content_rect();
    let pos = offer_rect(viewport, Vec2::new(320.0, 130.0)).min;
    let mut answer: Option<bool> = None;
    let _resp = egui::Window::new("offer")
        .id(egui::Id::unique("cc_tour_offer"))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .movable(false)
        .order(egui::Order::Foreground)
        .current_pos(pos)
        .frame(
            egui::Frame::new()
                .fill(t.panel)
                .stroke(egui::Stroke::new(2.0, t.rule))
                .corner_radius(egui::CornerRadius::same(t.radius))
                .inner_margin(egui::Margin { left: 12, right: 12, top: 10, bottom: 10 }),
        )
        .show(ctx, |ui| {
            ui.set_width(296.0);
            let said = crate::edit::lang_text("shell.newhere.offer", &[("app", app_name(app))]);
            if let Some((i, c)) = said.char_indices().find(|(_, c)| *c == '?' || *c == '？') {
                let end = i.saturating_add(c.len_utf8());
                let (a, b) = said.split_at(end);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(a).strong());
                    if !b.is_empty() {
                        ui.label(b);
                    }
                });
            } else {
                ui.label(said);
            }
            ui.add_space(6.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(crate::shell::Btn::primary(crate::edit::lang_text("shell.newhere.offer.start", &[]))).clicked() {
                    answer = Some(true);
                }
                if ui.add(crate::shell::Btn::new(crate::edit::lang_text("shell.newhere.offer.no", &[]))).clicked() {
                    answer = Some(false);
                }
            });
        });
    match answer {
        Some(true) => app.tour.accept_offer(),
        Some(false) => app.run_ui("tour.offer.no", &Params::default()),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(w: f32, h: f32) -> Rect {
        Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h))
    }

    #[test]
    fn the_five_steps_are_the_reference_order_and_anchors() {
        assert_eq!(STEPS.len(), TOTAL);
        assert_eq!(STEPS.map(|s| s.id), [StepId::Welcome, StepId::Apps, StepId::Settings, StepId::Help, StepId::Done]);
        assert_eq!(STEPS.map(|s| s.anchor), [Anchor::AppBar, Anchor::AppBar, Anchor::Settings, Anchor::Help, Anchor::Card]);
        assert_eq!(SETTINGS_STEP.title, "shell.newhere.settings.h");
        assert_eq!(HELP_STEP.title, "shell.newhere.help.h");
    }

    #[test]
    fn progress_and_the_last_button() {
        let mut t = Tour::default();
        assert_eq!(t.progress(), (1, 5));
        assert!(!t.is_last());
        for n in 2..=5 {
            t.open_at(n - 1);
            assert_eq!(t.progress(), (n, 5));
        }
        assert!(t.is_last());
        t.open_at(99);
        assert_eq!(t.at, 4);
        assert_eq!(t.progress(), (5, 5));
    }

    #[test]
    fn start_next_back_finish_and_skip_remember_in_one_place() {
        let mut h = Hidden::default();
        let mut t = Tour::default();
        t.start();
        assert!(t.open && t.at == 0 && !t.away);
        assert!(!t.advance(&mut h));
        assert_eq!(t.at, 1);
        assert!(t.back());
        assert_eq!(t.at, 0);
        assert!(!t.back());
        // Finish
        t.open_at(4);
        assert!(t.advance(&mut h));
        assert!(!t.open);
        assert!(h.newhere);
        // Skip marks the same flag
        let mut h = Hidden::default();
        t.start();
        t.skip(&mut h);
        assert!(!t.open && h.newhere);
    }

    #[test]
    fn close_does_not_overwrite_a_finished_tour() {
        let mut h = Hidden::default();
        let mut t = Tour::default();
        t.open_at(2);
        t.close_button(&mut h);
        assert!(!t.open && h.newhere);
        // already remembered: the X closes without changing the fact (the reference on a finished tour)
        t.open_at(2);
        t.close_button(&mut h);
        assert!(h.newhere);
        // the explicit close(null) touches nothing
        let h2 = Hidden::default();
        t.open_at(2);
        t.close();
        assert!(!t.open && !h2.newhere);
    }

    #[test]
    fn settings_steps_aside_and_resumes_on_the_same_step() {
        let mut t = Tour::default();
        t.open_at(2);
        t.step_aside();
        assert!(t.away && t.at == 2);
        t.tick(true);
        assert!(t.away);
        t.tick(false);
        assert!(!t.away && t.at == 2);
        // resume() is the explicit path
        t.step_aside();
        t.resume();
        assert!(!t.away);
    }

    #[test]
    fn the_task_picks_the_suggested_app_in_the_reference_order() {
        let mut t = Tour::default();
        assert_eq!(t.task, 0);
        assert_eq!(t.suggested(), "cadcraft");
        t.set_task(1);
        assert_eq!(t.suggested(), "bimcraft");
        t.set_task(7);
        assert_eq!(t.suggested(), "partcraft");
        t.set_task(99);
        assert_eq!(t.task, 7);
        assert_eq!(t.suggested(), "partcraft");
        assert_eq!(suggested_app(99), "cadcraft");
    }

    #[test]
    fn the_offer_waits_three_and_a_half_seconds_and_honours_the_shared_flags() {
        let t = Tour::default();
        let h = Hidden::default();
        assert!(!t.offer_due(&h, true, false, 3.49, 0.0));
        assert!(!t.offer_due(&h, true, false, 4.0, 0.0));
        assert!(t.offer_due(&h, true, false, 3.6, 0.1));
        // the started clock must be real
        assert!(!t.offer_due(&h, true, false, 4.0, 0.0));
        let h = Hidden { newhere: true, ..Hidden::default() };
        assert!(!t.offer_due(&h, true, false, 4.0, 0.1));
        let h = Hidden::default();
        assert!(!t.offer_due(&h, false, false, 4.0, 0.1));
        assert!(!t.offer_due(&h, true, true, 4.0, 0.1));
        let mut t = Tour::default();
        t.open_at(0);
        assert!(!t.offer_due(&Hidden::default(), true, false, 9.0, 0.1));
    }

    #[test]
    fn the_offer_stays_until_an_answer_and_hides_under_a_dialog() {
        let mut t = Tour::default();
        let h = Hidden::default();
        t.show_offer();
        assert!(t.offer_visible(&h, true, false));
        assert!(!t.offer_visible(&h, true, true));
        t.accept_offer();
        assert!(t.open && t.at == 0 && !t.offer_visible(&h, true, false));
        let mut h = Hidden::default();
        let mut t = Tour::default();
        t.show_offer();
        t.dismiss_offer(&mut h);
        assert!(h.newhere && !t.offer_visible(&h, true, false));
    }

    #[test]
    fn the_ring_has_four_pixels_and_stays_in_the_window() {
        let target = Rect::from_min_size(Pos2::new(20.0, 30.0), Vec2::new(80.0, 18.0));
        let r = ring_rect(target, view(200.0, 100.0));
        assert_eq!(r.min, Pos2::new(16.0, 26.0));
        assert_eq!(r.max, Pos2::new(104.0, 52.0));
        let edge = Rect::from_min_size(Pos2::new(-3.0, -5.0), Vec2::new(10.0, 8.0));
        let r = ring_rect(edge, view(200.0, 100.0));
        assert_eq!(r.min, Pos2::ZERO);
        assert!(r.width() > 0.0 && r.height() > 0.0);
    }

    #[test]
    fn the_card_sits_bottom_right_and_never_leaves_the_window() {
        let v = view(1280.0, 800.0);
        let r = card_rect(v, Vec2::new(400.0, 300.0), None);
        assert_eq!(r.min, Pos2::new(864.0, 484.0));
        assert!(v.contains_rect(r));
        // a tiny window: the card is the window less its margins, and still inside
        let v = view(300.0, 200.0);
        let r = card_rect(v, Vec2::new(400.0, 300.0), None);
        assert!(v.contains_rect(r));
        assert!(r.width() <= 300.0 - 2.0 * MARGIN + 0.01);
        // a wanted size of zero/NaN never makes a negative or non-finite rect
        let r = card_rect(v, Vec2::new(f32::NAN, f32::NAN), None);
        assert!(r.width().is_finite() && r.width() > 0.0 && r.height().is_finite() && r.height() > 0.0);
    }

    #[test]
    fn the_card_steps_round_a_ring_at_its_corner() {
        let v = view(1280.0, 800.0);
        let ring = Rect::from_min_size(Pos2::new(1100.0, 700.0), Vec2::new(80.0, 40.0));
        let r = card_rect(v, Vec2::new(400.0, 260.0), Some(ring));
        assert!(!r.intersects(ring));
        // bottom-left is the first free corner
        assert_eq!(r.min, Pos2::new(16.0, 524.0));
        // a ring in the middle is not in a corner: the card stays bottom-right
        let ring = Rect::from_min_size(Pos2::new(600.0, 300.0), Vec2::new(20.0, 20.0));
        let r = card_rect(v, Vec2::new(400.0, 260.0), Some(ring));
        assert_eq!(r.min, Pos2::new(864.0, 524.0));
    }

    #[test]
    fn the_commands_open_it_and_write_the_one_memory() {
        let mut app = UiApp::default();
        app.run("app.newhere", &Params::default()).expect("app.newhere");
        assert!(app.tour.open && app.tour.at == 0);
        app.run("tour.next", &Params::default()).expect("next");
        assert_eq!(app.tour.at, 1);
        app.run("tour.back", &Params::default()).expect("back");
        assert_eq!(app.tour.at, 0);
        app.run("tour.task", &Params { index: Some(4), ..Default::default() }).expect("task");
        assert_eq!(app.tour.task, 4);
        app.run("tour.close", &Params::default()).expect("close");
        assert!(!app.tour.open && app.cadset.hidden.newhere);
        // Settings › CadCraft › the tour's own rows open it again and keep the auto switch
        app.settings.open = true;
        app.run("settings.set", &Params { name: Some("cad.tour=open".into()), ..Default::default() }).expect("open from settings");
        assert!(app.tour.open && !app.settings.open);
        app.run("settings.set", &Params { name: Some("cad.tour_auto=off".into()), ..Default::default() }).expect("auto off");
        assert!(!app.cadset.tour_auto);
        // the explicit close command changes nothing else
        app.cadset.hidden.newhere = false;
        app.run("tour.open", &Params { index: Some(3), ..Default::default() }).expect("open at 3");
        assert_eq!(app.tour.at, 3);
        assert!(app.run("tour.nope", &Params::default()).is_err());
    }

    #[test]
    fn the_offer_box_is_320_wide_at_the_bottom_right() {
        let v = view(1280.0, 800.0);
        let r = offer_rect(v, Vec2::new(320.0, 120.0));
        assert_eq!(r.min, Pos2::new(944.0, 664.0));
        assert!(v.contains_rect(r));
        let v = view(200.0, 120.0);
        let r = offer_rect(v, Vec2::new(320.0, 120.0));
        assert!(v.contains_rect(r));
    }
}
