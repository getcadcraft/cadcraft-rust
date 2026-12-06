//! The workspace presentation (0.12.1 S8b): the ribbon, or the classic workspace of docked toolbar rows, a text menu
//! bar, the command line at the bottom and the status bar.
//!
//! **The mode.** [`Mode`] is kept with the other preferences (`CadSet::presentation`, `settings.set
//! {name: "cad.presentation=classic|ribbon"}`). The desktop window keeps the ribbon presentation; the SerenityOS window
//! defaults to the classic one (its own `chrome::Presentation`).
//!
//! **The same commands.** The classic toolbar is [`crate::ribbon::TOOLBAR`] — the table the CadCraft style already
//! draws — and its menu bar is [`menus`], derived from the same groups plus the File and Edit lists the ribbon's own
//! File menu uses. A command cannot exist in one presentation and be missing from the other: both draw only ids and
//! `data-cmd`s that [`crate::ribbon::COMMANDS`] names (the tests check it in both directions).
//!
//! **Docked rows.** [`dock`] is the pure layout: the Toolbar rows setting (S8a's `layout::rows_for` hook) says how many
//! lines the groups may use; Wrap to fit adds rows, 2 rows and 1 row keep that many and the rest scrolls sideways
//! ([`Dock::scroll`]). The widths come from the frontend's font measurement, so this module stays pure.
//!
//! **Tear-off.** A group's title is a grip: dragging it off the dock tears that bar into [`Torn`], which floats inside
//! the window ([`clamp`] keeps it in bounds) and closes back to the dock ([`State::close`]). There is no second OS
//! window: `GUI::Toolbar` on SerenityOS has no tear-off API, and a second LibGUI window would break the single-window
//! model.

use egui::Rect;

use crate::layout::Rows;

/// The menu bar's height (a text row, narrower than the ribbon's head).
pub const MENU_ROW_H: f32 = 22.0;
/// A torn bar's width and height, fixed so [`clamp`] can keep the whole bar inside the window before its content is
/// laid out.
pub const FLOAT_W: f32 = 336.0;
pub const FLOAT_H: f32 = 100.0;
/// The height of a docked group's grip (its title) and of a floating bar's title row.
pub const GRIP_H: f32 = 20.0;
/// How far the pointer must move before a press on a grip becomes a tear-off (px).
pub const TEAR_PX: f32 = 4.0;

/// Which presentation the window draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// the input styles' bar: CadCraft's toolbar, Drafting classic or the Ribbon (the desktop app's default)
    #[default]
    Ribbon,
    /// the classic workspace: text menus, docked toolbar rows, command line and status bar
    Classic,
}

impl Mode {
    /// Read a preference (`"ribbon"` / `"classic"`); anything else is not a mode.
    pub fn parse(s: &str) -> Option<Mode> {
        match s {
            "ribbon" => Some(Mode::Ribbon),
            "classic" => Some(Mode::Classic),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Ribbon => "ribbon",
            Mode::Classic => "classic",
        }
    }
    /// The choice's label: 0.12.1's own style keys (`input.style.ribbon` / `input.style.cadcraft`), so the setting
    /// speaks with the style list's words and no new string is invented.
    pub fn label_key(self) -> &'static str {
        match self {
            Mode::Ribbon => "input.style.ribbon",
            Mode::Classic => "input.style.cadcraft",
        }
    }
    /// A mode by its label key (the Settings radio's value), for the settings command's parser.
    pub fn from_label_key(key: &str) -> Option<Mode> {
        match key {
            "input.style.ribbon" => Some(Mode::Ribbon),
            "input.style.cadcraft" => Some(Mode::Classic),
            _ => None,
        }
    }
}

/// The choices in the order the Settings radio shows them: the classic workspace first (the Serenity default), then
/// the ribbon.
pub const MODES: [Mode; 2] = [Mode::Classic, Mode::Ribbon];

/// One row of a classic menu: the action (a `data-cmd`, or a command id for the File and Edit lists) and the label key
/// — `None` means `input.cmd.<action>`, the registry's own key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub action: &'static str,
    /// `None` for a separator (`action == "-"`) or a command whose label is its `input.cmd.<id>`
    pub label_key: Option<&'static str>,
    /// the key shown on the right of the row ("" when there is none)
    pub key: &'static str,
}

impl Item {
    pub fn is_separator(&self) -> bool {
        self.action == "-"
    }
}

/// One title of the text menu bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    /// the toolbar group the title is named after (`toolbar.group.<key in lower case>`)
    pub group: &'static str,
    pub items: Vec<Item>,
}

/// The classic menu bar: one title per toolbar group, in the toolbar's own order, so the menus and the dock cannot
/// disagree about what exists. File uses the File list the ribbon's File menu uses, Edit the Edit list; the other
/// groups show their buttons and their More menu (View also gets the drafting aids the status bar toggles).
pub fn menus() -> Vec<Menu> {
    let mut out = Vec::new();
    for g in crate::ribbon::TOOLBAR {
        let mut items: Vec<Item> = Vec::new();
        match g.key {
            "File" => {
                for a in crate::ribbon::FILE_MENU {
                    items.push(Item { action: a, label_key: None, key: "" });
                }
            }
            "Edit" => {
                // the Edit group's own buttons (Undo, Redo, Copy, Paste), then the ribbon's Edit list
                for (a, _, l, _) in g.tools {
                    items.push(Item { action: a, label_key: Some(l), key: "" });
                }
                items.push(Item { action: "-", label_key: None, key: "" });
                for (a, l, k) in crate::ribbon::EDIT_MENU {
                    items.push(Item { action: a, label_key: if *a == "-" { None } else { Some(l) }, key: k });
                }
            }
            _ => {
                for (a, _, l, _) in g.tools {
                    items.push(Item { action: a, label_key: Some(l), key: "" });
                }
                for (a, l, k) in g.more {
                    items.push(Item { action: a, label_key: Some(l), key: k });
                }
                if let Some((_, _, _, list)) = g.menu {
                    for (a, l, k) in list {
                        items.push(Item { action: a, label_key: Some(l), key: k });
                    }
                }
                if g.key == "View" {
                    for a in crate::ribbon::AIDS {
                        items.push(Item { action: a, label_key: None, key: "" });
                    }
                }
            }
        }
        out.push(Menu { group: g.key, items });
    }
    out
}

/// Where one docked group goes: its top-left relative to the bar, its width and the row it landed on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub at: (f32, f32),
    pub w: f32,
    pub row: usize,
}

/// A docked toolbar laid out at one width.
#[derive(Clone, Debug, PartialEq)]
pub struct Dock {
    pub slots: Vec<Slot>,
    /// the bar's height (rows × the row height; at least one row)
    pub height: f32,
    /// how wide the groups are together (wider than the bar when [`Dock::scroll`])
    pub content_w: f32,
    pub rows: usize,
    /// the groups do not fit the rows the setting allows: the bar scrolls sideways
    pub scroll: bool,
}

/// Lay `widths` out in a bar `width` px wide under the Toolbar rows setting. Wrap to fit packs left to right and adds
/// a row when the next group does not fit; 2 rows / 1 row keep that many and place the rest on the last row past the
/// edge, which is what the bar scrolls over. A group wider than the bar is never split: it goes on its own row and the
/// bar scrolls.
pub fn dock(setting: Rows, width: f32, widths: &[f32], row_h: f32) -> Dock {
    let width = if width.is_finite() && width > 0.0 { width } else { 0.0 };
    let row_h = if row_h.is_finite() && row_h > 0.0 { row_h } else { 0.0 };
    let max_rows = match setting {
        Rows::Auto => usize::MAX,
        Rows::Two => 2,
        Rows::One => 1,
    };
    let mut slots = Vec::with_capacity(widths.len());
    let (mut x, mut row) = (0.0_f32, 0usize);
    let mut content_w = 0.0_f32;
    let mut scroll = false;
    for raw in widths {
        let w = if raw.is_finite() && *raw > 0.0 { *raw } else { 0.0 };
        if width <= 0.0 {
            // no measured width (the first frame): one row, and it scrolls rather than pretending the tools fit
            slots.push(Slot { at: (x, 0.0), w, row: 0 });
            x += w;
            content_w = content_w.max(x);
            scroll = true;
            continue;
        }
        if x > 0.0 && x + w > width {
            if row.saturating_add(1) < max_rows {
                row = row.saturating_add(1);
                x = 0.0;
            } else {
                // the setting's last row: keep going past the edge; the bar scrolls to it
                scroll = true;
            }
        }
        slots.push(Slot { at: (x, row as f32 * row_h), w, row });
        x += w;
        content_w = content_w.max(x);
        if x > width {
            scroll = true;
        }
    }
    let rows = slots.iter().map(|s| s.row).max().map_or(1, |r| r.saturating_add(1));
    Dock { slots, height: rows as f32 * row_h, content_w, rows, scroll }
}

/// Keep a floating bar of `size` fully inside `bounds`: the position is clamped so the whole bar is visible, and a bar
/// larger than the window pins to its top-left (there is nowhere else to put it). A non-finite position goes to the
/// top-left too; nothing here can panic on a window being resized.
pub fn clamp(pos: (f32, f32), size: (f32, f32), bounds: Rect) -> (f32, f32) {
    let (bw, bh) = (size.0.max(0.0), size.1.max(0.0));
    let max_x = (bounds.right() - bw).max(bounds.left());
    let max_y = (bounds.bottom() - bh).max(bounds.top());
    let x = if pos.0.is_finite() { pos.0.clamp(bounds.left(), max_x) } else { bounds.left() };
    let y = if pos.1.is_finite() { pos.1.clamp(bounds.top(), max_y) } else { bounds.top() };
    (x, y)
}

/// A bar that was torn off the dock and floats inside the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torn {
    /// the docked group's index (a position in `ribbon::TOOLBAR` plus the My tools groups after it)
    pub group: usize,
    /// its top-left in window coordinates, always inside the window
    pub pos: (f32, f32),
    pub size: (f32, f32),
}

/// The press that may become a tear-off: where the grip was grabbed and how the pointer has moved since.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub group: usize,
    /// pointer − the group's top-left when the press started
    pub grab: (f32, f32),
    /// the pointer where the press started
    pub origin: (f32, f32),
    /// the pointer travelled far enough for this to be a drag, not a click
    pub moved: bool,
}

/// What the window keeps of the classic workspace between frames (not persisted: the mode is, the floats are not).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub torn: Vec<Torn>,
    pub drag: Option<Drag>,
}

impl State {
    pub fn is_torn(&self, group: usize) -> bool {
        self.torn.iter().any(|t| t.group == group)
    }

    /// A press on `group`'s grip at `pointer` (the group's docked top-left is `origin`).
    pub fn begin(&mut self, group: usize, pointer: (f32, f32), origin: (f32, f32)) {
        self.drag = Some(Drag { group, grab: (pointer.0 - origin.0, pointer.1 - origin.1), origin: pointer, moved: false });
    }

    /// The pointer moved while the grip is held: once it is past [`TEAR_PX`], the bar is torn and follows the pointer,
    /// kept inside `bounds`. Returns whether the bar is floating.
    pub fn drag_to(&mut self, pointer: (f32, f32), bounds: Rect) -> bool {
        let Some(d) = self.drag else {
            return false;
        };
        let moved = d.moved || (pointer.0 - d.origin.0).hypot(pointer.1 - d.origin.1) > TEAR_PX;
        self.drag = Some(Drag { moved, ..d });
        if !moved {
            return false;
        }
        let pos = clamp((pointer.0 - d.grab.0, pointer.1 - d.grab.1), (FLOAT_W, FLOAT_H), bounds);
        match self.torn.iter_mut().find(|t| t.group == d.group) {
            Some(t) => t.pos = pos,
            None => self.torn.push(Torn { group: d.group, pos, size: (FLOAT_W, FLOAT_H) }),
        }
        true
    }

    /// The press or drag ended. A press that never moved tears nothing off.
    pub fn end(&mut self) {
        self.drag = None;
    }

    /// Close a floating bar: it goes back to its place in the dock (the panel re-packs it next frame).
    pub fn close(&mut self, group: usize) {
        self.torn.retain(|t| t.group != group);
        if self.drag.is_some_and(|d| d.group == group) {
            self.drag = None;
        }
    }

    /// A floating bar moved by its title row: the pointer's delta since the last frame, clamped to the window.
    pub fn move_by(&mut self, group: usize, delta: (f32, f32), bounds: Rect) {
        if let Some(t) = self.torn.iter_mut().find(|t| t.group == group) {
            t.pos = clamp((t.pos.0 + delta.0, t.pos.1 + delta.1), t.size, bounds);
        }
    }

    /// After the window resized, pull every float back inside.
    pub fn clamp_all(&mut self, bounds: Rect) {
        for t in &mut self.torn {
            t.pos = clamp(t.pos, t.size, bounds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect};

    fn bounds() -> Rect {
        Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(800.0, 600.0))
    }

    #[test]
    fn wrap_to_fit_adds_rows() {
        let d = dock(Rows::Auto, 100.0, &[60.0, 60.0, 60.0], 79.0);
        assert_eq!(d.rows, 3);
        assert!((d.height - 237.0).abs() < 1e-3);
        assert!(!d.scroll);
        assert_eq!(d.slots[0].at, (0.0, 0.0));
        assert_eq!(d.slots[1].at, (0.0, 79.0));
        assert_eq!(d.slots[2].at, (0.0, 158.0));
    }

    #[test]
    fn two_rows_keep_two_and_scroll_the_rest() {
        let d = dock(Rows::Two, 100.0, &[60.0, 60.0, 60.0], 79.0);
        assert_eq!(d.rows, 2);
        assert!(d.scroll);
        assert_eq!(d.slots[2].at, (60.0, 79.0), "the third group continues the last row past the edge");
        assert!((d.content_w - 120.0).abs() < 1e-3);
    }

    #[test]
    fn one_row_scrolls_everything() {
        let d = dock(Rows::One, 100.0, &[60.0, 60.0, 60.0], 79.0);
        assert_eq!(d.rows, 1);
        assert!(d.scroll);
        assert_eq!(d.slots[1].at, (60.0, 0.0));
        assert_eq!(d.slots[2].at, (120.0, 0.0));
        assert!((d.height - 79.0).abs() < 1e-3);
    }

    #[test]
    fn an_exact_fit_stays_on_one_row() {
        let d = dock(Rows::Auto, 120.0, &[60.0, 60.0], 79.0);
        assert_eq!(d.rows, 1);
        assert!(!d.scroll);
        assert_eq!(d.slots[1].at, (60.0, 0.0));
    }

    #[test]
    fn a_group_wider_than_the_bar_gets_its_own_row() {
        let d = dock(Rows::Auto, 100.0, &[140.0, 40.0], 79.0);
        assert_eq!(d.rows, 2);
        assert!(d.scroll, "the wide group makes the bar scroll rather than overlap the next");
        assert_eq!(d.slots[0].at, (0.0, 0.0));
        assert_eq!(d.slots[1].at, (0.0, 79.0));
    }

    #[test]
    fn an_unmeasured_width_keeps_one_row_and_says_it_scrolls() {
        let d = dock(Rows::Auto, 0.0, &[10.0, 20.0], 79.0);
        assert_eq!(d.rows, 1);
        assert!(d.scroll);
        assert_eq!(d.slots[1].at, (10.0, 0.0));
        // no groups is still one row tall, so the panel has a stable height
        let e = dock(Rows::One, 100.0, &[], 79.0);
        assert_eq!((e.rows, e.slots.len()), (1, 0));
        assert!((e.height - 79.0).abs() < 1e-3);
    }

    #[test]
    fn non_finite_widths_do_not_panic_or_drive_the_bar() {
        let d = dock(Rows::Auto, 200.0, &[f32::NAN, 40.0, f32::INFINITY], 79.0);
        assert_eq!(d.slots.len(), 3);
        assert_eq!(d.slots[1].at, (0.0, 0.0));
        assert_eq!(d.slots[2].at, (40.0, 0.0));
    }

    #[test]
    fn clamp_keeps_the_whole_bar_inside() {
        assert_eq!(clamp((750.0, 580.0), (200.0, 80.0), bounds()), (600.0, 520.0));
        assert_eq!(clamp((-20.0, -20.0), (200.0, 80.0), bounds()), (0.0, 0.0));
        assert_eq!(clamp((400.0, 300.0), (200.0, 80.0), bounds()), (400.0, 300.0));
        // a bar bigger than the window pins to the top-left rather than leaving the window
        assert_eq!(clamp((500.0, 500.0), (900.0, 700.0), bounds()), (0.0, 0.0));
        assert_eq!(clamp((f32::NAN, 10.0), (200.0, 80.0), bounds()), (0.0, 10.0));
    }

    #[test]
    fn a_short_press_tears_nothing() {
        let mut s = State::default();
        s.begin(3, (100.0, 10.0), (80.0, 5.0));
        assert!(!s.drag_to((102.0, 11.0), bounds()));
        s.end();
        assert!(s.torn.is_empty());
        assert!(!s.is_torn(3));
    }

    #[test]
    fn a_drag_floats_the_bar_under_the_pointer_and_inside_the_window() {
        let mut s = State::default();
        s.begin(3, (100.0, 10.0), (80.0, 5.0));
        assert!(s.drag_to((300.0, 200.0), bounds()));
        let t = s.torn.first().copied().expect("torn");
        assert_eq!(t.group, 3);
        assert_eq!(t.pos, (280.0, 195.0), "the grab offset is kept: pointer - grab");
        // dragged past the right/bottom edge: the bar stops inside
        s.drag_to((790.0, 590.0), bounds());
        let t = s.torn.first().copied().expect("torn");
        assert_eq!(t.pos, (800.0 - FLOAT_W, 600.0 - FLOAT_H));
        s.end();
        assert!(s.is_torn(3));
    }

    #[test]
    fn a_float_moves_by_its_title_and_closes_back_to_the_dock() {
        let mut s = State::default();
        s.begin(1, (0.0, 0.0), (0.0, 0.0));
        assert!(s.drag_to((100.0, 100.0), bounds()));
        s.end();
        s.move_by(1, (700.0, 900.0), bounds());
        let t = s.torn.first().copied().expect("torn");
        assert_eq!(t.pos, (800.0 - FLOAT_W, 600.0 - FLOAT_H));
        s.close(1);
        assert!(s.torn.is_empty());
        assert!(!s.is_torn(1));
    }

    #[test]
    fn a_window_shrinks_and_the_float_comes_back_in() {
        let mut s = State::default();
        s.begin(0, (0.0, 0.0), (0.0, 0.0));
        assert!(s.drag_to((100.0, 250.0), bounds()));
        s.end();
        let small = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(400.0, 300.0));
        s.clamp_all(small);
        let t = s.torn.first().copied().expect("torn");
        assert_eq!(t.pos, (400.0 - FLOAT_W, 300.0 - FLOAT_H));
    }

    #[test]
    fn the_menu_bar_is_the_toolbar_groups_and_only_names_known_commands() {
        let menus = menus();
        assert_eq!(menus.len(), crate::ribbon::TOOLBAR.len());
        for (m, g) in menus.iter().zip(crate::ribbon::TOOLBAR) {
            assert_eq!(m.group, g.key);
            assert!(!m.items.is_empty(), "{} has no menu rows", g.key);
        }
        for m in &menus {
            for it in &m.items {
                if it.is_separator() {
                    continue;
                }
                let known = crate::ribbon::cmd(it.action).is_some() || crate::ribbon::COMMANDS.iter().any(|c| c.cmd == it.action);
                assert!(known, "{} names {}, which the registry does not have", m.group, it.action);
            }
        }
    }

    #[test]
    fn both_presentations_draw_from_the_same_command_registry() {
        // every docked classic tool is in a menu (File and Edit name ids, not data-cmds: resolve them first)
        let menus = menus();
        let exposed = |raw: &str| {
            menus.iter().any(|m| m.items.iter().any(|i| i.action == raw || crate::ribbon::cmd(i.action).is_some_and(|c| c.cmd == raw)))
        };
        for g in crate::ribbon::TOOLBAR {
            for (cmd, _, _, _) in g.tools {
                assert!(exposed(cmd), "{cmd} is on the dock but in no menu");
                assert!(crate::ribbon::COMMANDS.iter().any(|c| c.cmd == *cmd), "classic tool {cmd} is not a registry command");
            }
        }
        // every ribbon style's item is a registry id, which is what its title bar draws
        for st in crate::ribbon::STYLES {
            for x in st.quick {
                assert!(crate::ribbon::cmd(x).is_some(), "{} quick {x}", st.id);
            }
            for (_, panels) in st.tabs {
                for (_, items) in *panels {
                    for x in *items {
                        assert!(crate::ribbon::cmd(x).is_some(), "{} tab {x}", st.id);
                    }
                }
            }
            for (_, items) in st.menus {
                for x in *items {
                    assert!(*x == "-" || crate::ribbon::cmd(x).is_some(), "{} menu {x}", st.id);
                }
            }
        }
    }

    #[test]
    fn the_mode_round_trips_and_unknown_values_are_not_modes() {
        for m in MODES {
            assert_eq!(Mode::parse(m.as_str()), Some(m));
            assert_eq!(Mode::from_label_key(m.label_key()), Some(m));
        }
        assert_eq!(Mode::parse(""), None);
        assert_eq!(Mode::parse("Ribbon"), None);
        assert_eq!(Mode::default(), Mode::Ribbon);
    }
}
