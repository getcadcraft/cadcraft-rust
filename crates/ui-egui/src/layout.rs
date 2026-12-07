//! The interface's layout choices (0.12.1 `app-settings.js`: `cc-workspace` / `cc-workspace-app`, the toolbar rows and
//! the section order) and the one "Don't show this again" list (the same dialog's "Messages you hid", `shell.hidden.*`).
//!
//! **Layout scope.** One interface style is chosen for every app (`cc-workspace`), and an app may keep one of its own
//! (`cc-workspace-app`: `{app: layout}`). The scope radios say which one the app-tab choice writes: Every app changes the
//! shared choice, This app keeps a copy for this app alone; choosing Every app again drops the app's own entry and goes
//! back to the shared one. A pure [`Layouts`] keeps the two maps and answers [`Layouts::resolved`].
//!
//! **Toolbar rows.** 0.12.1's Toolbar rows: Wrap to fit (auto), 2 rows (scrolls sideways when they do not fit) and 1 row
//! (scrolls). [`rows_for`] lays items out at a width and says how many lines they take and whether the bar scrolls.
//!
//! **Settings order.** The reference sorts the General tab's sections by `data-sec-order` (theme, layout, icons, toolbar,
//! sizes, screen, crosshair, view cube), the unnumbered ones keeping page order. [`sort_by_order`] does the same, and the
//! app tab's own list follows [`CADCRAFT_ORDER`] (settings.inc's fieldsets in their order).
//!
//! **Messages you hid.** Every "Don't show this again" / "Don't ask again" in the shell is one list: the start card (this
//! app and the others), the "I'm new" tour offer and the layout-fit question. [`Hidden`] holds the flags and
//! [`Hidden::items`] gives the rows Settings shows, each with Show again.

use std::collections::BTreeMap;

/// 0.12.1's Toolbar rows setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rows {
    /// wrap to fit the width
    #[default]
    Auto,
    /// two rows; scroll sideways when they still do not fit
    Two,
    /// one row; scroll sideways when it does not fit
    One,
}

impl Rows {
    pub fn parse(s: &str) -> Option<Rows> {
        match s {
            "auto" => Some(Rows::Auto),
            "2" => Some(Rows::Two),
            "1" => Some(Rows::One),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Rows::Auto => "auto",
            Rows::Two => "2",
            Rows::One => "1",
        }
    }
    /// The setting's label key (`set.toolbar_rows.*`; "auto" is the shell's automatic).
    pub fn label_key(self) -> &'static str {
        match self {
            Rows::Auto => "set.toolbar_rows.auto",
            Rows::Two => "set.toolbar_rows.2",
            Rows::One => "set.toolbar_rows.1",
        }
    }
}

/// What a row setting does at one width.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowFit {
    /// how many lines the tools take
    pub lines: usize,
    /// the bar scrolls sideways (more tools than the lines hold)
    pub scroll: bool,
}

/// Lay `widths` (the tools' widths, gaps included) out in a bar `width` px wide, under `rows`.
pub fn rows_for(rows: Rows, width: f32, widths: &[f32]) -> RowFit {
    let width = width.max(0.0);
    let mut total = 0.0f32;
    for w in widths.iter().filter(|w| w.is_finite() && **w > 0.0) {
        total += *w;
    }
    if widths.is_empty() {
        return RowFit { lines: 1, scroll: false };
    }
    let flow = if width <= 0.0 { widths.len() } else { ((total / width).ceil() as usize).max(1) };
    let lines = match rows {
        Rows::Auto => flow,
        Rows::Two => flow.min(2),
        Rows::One => 1,
    };
    RowFit { lines, scroll: flow > lines }
}

/// "The interface style you pick is for": every app, or this app alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scope {
    #[default]
    EveryApp,
    ThisApp,
}

/// The shared layout and each app's own (the reference's two localStorage keys).
#[derive(Clone, Debug, PartialEq)]
pub struct Layouts {
    /// `cc-workspace`: the style every app without its own opens in
    pub global: String,
    /// `cc-workspace-app`: `{app: style}`
    pub by_app: BTreeMap<String, String>,
}

impl Default for Layouts {
    fn default() -> Self {
        Layouts { global: "standard".into(), by_app: BTreeMap::new() }
    }
}

impl Layouts {
    /// What `app` opens in: its own entry when it has one, else the shared choice.
    pub fn resolved(&self, app: &str) -> &str {
        self.by_app.get(app).map_or(self.global.as_str(), String::as_str)
    }
    /// The scope the app's choice is kept in now.
    pub fn scope(&self, app: &str) -> Scope {
        if self.by_app.contains_key(app) { Scope::ThisApp } else { Scope::EveryApp }
    }
    /// Pick a style for `scope`: Every app writes the shared choice and **drops** the app's own (the reference's "go back
    /// to the shared ones"); This app keeps a copy for that app alone.
    pub fn set(&mut self, app: &str, scope: Scope, style: &str) {
        match scope {
            Scope::EveryApp => {
                self.global = style.to_string();
                self.by_app.remove(app);
            }
            Scope::ThisApp => {
                self.by_app.insert(app.to_string(), style.to_string());
            }
        }
    }
    /// `cc-workspace-app` read back as a JSON map: known styles only, app slugs checked.
    pub fn from_json(v: &serde_json::Value) -> Layouts {
        let mut l = Layouts::default();
        if let Some(g) = v.get("global").and_then(serde_json::Value::as_str).filter(|g| valid_style(g)) {
            l.global = g.to_string();
        }
        if let Some(m) = v.get("byApp").and_then(serde_json::Value::as_object) {
            for (app, s) in m.iter().take(64) {
                if valid_app(app)
                    && let Some(s) = s.as_str().filter(|s| valid_style(s))
                {
                    l.by_app.insert(app.clone(), s.to_string());
                }
            }
        }
        l
    }
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({"global": self.global, "byApp": self.by_app})
    }
}

fn valid_app(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn valid_style(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

/// The General tab's sections in 0.12.1's order (`data-sec-order` 1–8, then the unnumbered ones in page order).
pub const GENERAL_ORDER: [&str; 12] = [
    "shell.settings.theme",
    "shell.layout",
    "shell.icons",
    "shell.settings.tb",
    "shell.settings.sizes",
    "shell.settings.screen",
    "shell.crosshair.legend",
    "shell.viewcube.legend",
    "shell.hw.legend",
    "shell.starttips.legend",
    "shell.tours.legend",
    "shell.hidden.legend",
];

/// CadCraft's own tab (settings.inc's fieldsets, in its order).
pub const CADCRAFT_ORDER: [&str; 12] = [
    "set.cursor",
    "set.paste_point",
    "set.clicking_objects",
    "set.lasso",
    "set.toolbar_rows",
    "set.corner_indicator",
    "set.tabs",
    "shell.crosshair.legend",
    "shell.layout",
    "shell.hw.legend",
    "set.tour",
    "shell.hidden.legend",
];

fn rank(key: &str, order: &[&str]) -> usize {
    order.iter().position(|k| *k == key).unwrap_or(order.len())
}

/// Sort section keys by `order`; a key the order does not name keeps its page position after the named ones.
pub fn sort_by_order(keys: &[String], order: &[&str]) -> Vec<String> {
    let mut v: Vec<(usize, usize, String)> = keys.iter().enumerate().map(|(i, k)| (rank(k, order), i, k.clone())).collect();
    v.sort_by_key(|a| (a.0, a.1));
    v.into_iter().map(|x| x.2).collect()
}

/// One row of the "Messages you hid" list.
#[derive(Clone, Debug, PartialEq)]
pub struct HiddenItem {
    pub id: &'static str,
    /// the label in words (filled with the app's name for the start card)
    pub label: String,
}

/// The one list of "Don't show this again" / "Don't ask again" choices. The reference reads four keys; here the window
/// keeps the same four flags with its settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hidden {
    /// this app's start card was put away (`cc-hint-closed:<app>`)
    pub start: bool,
    /// the app's own hidden start-card choice, for the list's first row
    pub start_app: String,
    /// other apps' start cards put away (the reference counts the keys)
    pub start_other: u32,
    /// the "I'm new" tour offer was done or skipped (`cc-newhere`)
    pub newhere: bool,
    /// the layout-fit question was answered "Don't ask again" (`cc-fit = 'never'`)
    pub fit: bool,
}

impl Hidden {
    /// `hiddenItems()`: the rows Settings shows, in the reference's order.
    pub fn items(&self) -> Vec<HiddenItem> {
        let mut out = Vec::new();
        if self.start {
            let app = if self.start_app.is_empty() { "CadCraft".to_string() } else { self.start_app.clone() };
            out.push(HiddenItem { id: "start", label: crate::edit::lang_text("shell.hidden.start", &[("app", app)]) });
        }
        if self.start_other > 0 {
            out.push(HiddenItem {
                id: "start-other",
                label: crate::edit::lang_text("shell.hidden.start_other", &[("n", self.start_other.to_string())]),
            });
        }
        if self.newhere {
            out.push(HiddenItem { id: "newhere", label: crate::edit::lang_text("shell.hidden.newhere", &[]) });
        }
        if self.fit {
            out.push(HiddenItem { id: "fit", label: crate::edit::lang_text("shell.hidden.fit", &[]) });
        }
        out
    }

    /// "Show again" on one row: the choice is forgotten and the thing can show again.
    pub fn show_again(&mut self, id: &str) -> bool {
        match id {
            "start" => {
                self.start = false;
                true
            }
            "start-other" => {
                self.start_other = 0;
                true
            }
            "newhere" => {
                self.newhere = false;
                true
            }
            "fit" => {
                self.fit = false;
                true
            }
            _ => false,
        }
    }

    /// "Show all again".
    pub fn show_all(&mut self) {
        self.start = false;
        self.start_other = 0;
        self.newhere = false;
        self.fit = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_wrap_or_scroll_as_the_setting_says() {
        let widths = [50.0; 10]; // 500 px of tools
        assert_eq!(rows_for(Rows::Auto, 500.0, &widths), RowFit { lines: 1, scroll: false });
        assert_eq!(rows_for(Rows::Auto, 180.0, &widths), RowFit { lines: 3, scroll: false });
        assert_eq!(rows_for(Rows::Two, 180.0, &widths), RowFit { lines: 2, scroll: true });
        assert_eq!(rows_for(Rows::One, 180.0, &widths), RowFit { lines: 1, scroll: true });
        assert_eq!(rows_for(Rows::One, 500.0, &widths), RowFit { lines: 1, scroll: false });
        assert_eq!(rows_for(Rows::Auto, 500.0, &[]), RowFit { lines: 1, scroll: false });
        // a nonsense width never divides by zero
        assert!(!rows_for(Rows::Auto, 0.0, &widths).scroll);
    }

    #[test]
    fn the_scope_keeps_or_drops_the_apps_own_style() {
        let mut l = Layouts::default();
        assert_eq!(l.resolved("cadcraft"), "standard");
        l.set("cadcraft", Scope::ThisApp, "cadcraft-classic");
        assert_eq!(l.resolved("cadcraft"), "cadcraft-classic");
        assert_eq!(l.resolved("modelcraft"), "standard");
        assert_eq!(l.scope("cadcraft"), Scope::ThisApp);
        // Every app drops the app's own and writes the shared one
        l.set("cadcraft", Scope::EveryApp, "ribbon");
        assert_eq!(l.global, "ribbon");
        assert_eq!(l.resolved("cadcraft"), "ribbon");
        assert_eq!(l.scope("cadcraft"), Scope::EveryApp);
    }

    #[test]
    fn a_kept_layout_file_is_checked() {
        let l = Layouts::from_json(&serde_json::json!({
            "global": "Duncan",
            "byApp": {"cadcraft": "file:house", "Bad App": "ribbon", "modelcraft": 4, "bimcraft": ".. /x"}
        }));
        assert_eq!(l.global, "Duncan");
        assert_eq!(l.resolved("cadcraft"), "file:house");
        assert_eq!(l.by_app.len(), 1);
        assert_eq!(l.resolved("modelcraft"), "Duncan");
    }

    #[test]
    fn the_sections_follow_the_reference_order() {
        let keys: Vec<String> =
            ["shell.hidden.legend", "shell.settings.theme", "shell.layout", "zz.custom"].iter().map(|s| (*s).to_string()).collect();
        assert_eq!(sort_by_order(&keys, &GENERAL_ORDER), vec!["shell.settings.theme", "shell.layout", "shell.hidden.legend", "zz.custom"]);
        assert_eq!(GENERAL_ORDER[0], "shell.settings.theme");
        assert_eq!(GENERAL_ORDER[11], "shell.hidden.legend");
        assert_eq!(CADCRAFT_ORDER[4], "set.toolbar_rows");
        assert_eq!(CADCRAFT_ORDER[10], "set.tour");
    }

    #[test]
    fn the_hidden_list_has_the_reference_rows_and_show_again_forgets_one() {
        let mut h = Hidden { start: true, start_app: "CadCraft".into(), start_other: 2, newhere: true, fit: true };
        let ids: Vec<&str> = h.items().iter().map(|i| i.id).collect();
        assert_eq!(ids, ["start", "start-other", "newhere", "fit"]);
        assert!(h.items()[1].label.contains('2'));
        assert!(h.show_again("fit"));
        assert!(!h.items().iter().any(|i| i.id == "fit"));
        assert!(!h.show_again("nope"));
        h.show_all();
        assert!(h.items().is_empty());
    }
}
