//! The selection-cycling list at the pointer (0.12.1 `cadui-cycle-list.js`, ORS3.5): a click where several objects
//! overlap shows the small list when Settings › Selection cycling is "List". Tab and the arrow keys step through it,
//! Enter (or a click) picks, Esc closes; the row under the pointer is shown on the drawing. The engine's own cycling
//! (`Host::pick_all` + `Host::selection_cycling`) decides the objects; this module is the list and its keys.
//!
//! Pure state so the keys are tested: [`cycle_step`] wraps as the reference's `selectpoly.js` does, and [`CycleUi`]
//! holds the rows, the chosen row and the position.

/// `cycleStep(i, n, back?)`: the next index, wrapping; 0 for an empty list.
pub fn cycle_step(i: usize, n: usize, back: bool) -> usize {
    if n == 0 { 0 } else { (i + if back { n - 1 } else { 1 }) % n }
}

/// One row: the object's id and the words the list shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: u64,
    /// "Line (Walls)" — the type and its layer, as the reference's `it.label + (layer ? ' (' + layer + ')' : '')`
    pub label: String,
}

/// What a key asks the list to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Next,
    Prev,
    Pick,
    Close,
    None,
}

/// A key in the list's words (the reference's keydown: Tab, ArrowDown/Up, Enter/Space, Escape).
pub fn key(k: egui::Key, shift: bool) -> Key {
    match k {
        egui::Key::Tab | egui::Key::ArrowDown => Key::Next,
        egui::Key::ArrowUp => Key::Prev,
        egui::Key::Enter | egui::Key::Space => Key::Pick,
        egui::Key::Escape => Key::Close,
        _ => {
            let _ = shift;
            Key::None
        }
    }
}

/// The list's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CycleUi {
    pub open: bool,
    pub rows: Vec<Row>,
    /// the chosen row
    pub cur: usize,
    /// where the list sits (screen points, top left)
    pub at: (f32, f32),
    /// the row under the pointer or the keyboard, shown on the drawing
    pub hover: Option<u64>,
}

impl CycleUi {
    /// Open the list with the objects under the pointer.
    pub fn show(&mut self, rows: Vec<Row>, at: (f32, f32)) {
        if rows.is_empty() {
            self.close();
            return;
        }
        self.rows = rows;
        self.cur = 0;
        self.at = at;
        self.open = true;
        self.hover = self.rows.first().map(|r| r.id);
    }
    pub fn close(&mut self) {
        self.open = false;
        self.rows.clear();
        self.cur = 0;
        self.hover = None;
    }
    /// Step and return the id now under the keyboard.
    pub fn step(&mut self, back: bool) -> Option<u64> {
        self.cur = cycle_step(self.cur, self.rows.len(), back);
        self.hover = self.rows.get(self.cur).map(|r| r.id);
        self.hover
    }
    /// The chosen id.
    pub fn pick(&mut self) -> Option<u64> {
        let id = self.rows.get(self.cur).map(|r| r.id);
        self.close();
        id
    }
}

/// Draw the list and handle its keys. Returns the id picked this frame (the window then selects it).
pub fn window(app: &mut crate::UiApp, ctx: &egui::Context) -> Option<u64> {
    if !app.cycle.open {
        return None;
    }
    let keys: Vec<(egui::Key, bool)> = ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } => Some((*key, modifiers.shift)),
                _ => None,
            })
            .collect()
    });
    let mut picked = None;
    for (k, shift) in keys {
        match key(k, shift) {
            Key::Next => {
                app.cycle.step(false);
            }
            Key::Prev => {
                app.cycle.step(true);
            }
            Key::Pick => {
                picked = app.cycle.pick();
                break;
            }
            Key::Close => {
                app.cycle.close();
                break;
            }
            Key::None => {}
        }
    }
    if !app.cycle.open {
        return picked;
    }
    let tk = app.tokens;
    let mut open = true;
    egui::Window::new(crate::edit::lang_text("cycle.title", &[]))
        .id(egui::Id::unique("cc_cycle_list"))
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .fixed_pos(egui::pos2(app.cycle.at.0, app.cycle.at.1))
        .show(ctx, |ui| {
            for (i, row) in app.cycle.rows.clone().iter().enumerate() {
                let on = i == app.cycle.cur;
                let r = ui.selectable_label(on, &row.label);
                if r.hovered() {
                    app.cycle.cur = i;
                    app.cycle.hover = Some(row.id);
                }
                if r.clicked() {
                    app.cycle.cur = i;
                    picked = app.cycle.pick();
                    open = false;
                }
            }
            ui.label(egui::RichText::new(crate::edit::lang_text("cycle.hint", &[])).small().color(tk.text_dim));
        });
    if !open || picked.is_some() {
        app.cycle.close();
    }
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_step_wraps_both_ways() {
        assert_eq!(cycle_step(0, 3, false), 1);
        assert_eq!(cycle_step(2, 3, false), 0);
        assert_eq!(cycle_step(0, 3, true), 2);
        assert_eq!(cycle_step(0, 0, false), 0);
    }

    #[test]
    fn the_list_opens_on_the_first_row_and_picks_it() {
        let mut c = CycleUi::default();
        c.show(vec![Row { id: 7, label: "Line (Walls)".into() }, Row { id: 9, label: "Circle (Walls)".into() }], (10.0, 20.0));
        assert!(c.open);
        assert_eq!(c.hover, Some(7));
        assert_eq!(c.step(false), Some(9));
        assert_eq!(c.hover, Some(9));
        assert_eq!(c.pick(), Some(9));
        assert!(!c.open);
        assert_eq!(c.hover, None);
    }

    #[test]
    fn an_empty_list_never_opens_and_escape_closes() {
        let mut c = CycleUi::default();
        c.show(Vec::new(), (0.0, 0.0));
        assert!(!c.open);
        c.show(vec![Row { id: 1, label: "x".into() }], (0.0, 0.0));
        assert_eq!(key(egui::Key::Escape, false), Key::Close);
        assert_eq!(key(egui::Key::Tab, false), Key::Next);
        assert_eq!(key(egui::Key::ArrowUp, false), Key::Prev);
        assert_eq!(key(egui::Key::Enter, false), Key::Pick);
        assert_eq!(key(egui::Key::A, false), Key::None);
    }
}
