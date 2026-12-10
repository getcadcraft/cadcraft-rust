//! Workspace layout files (`*.ccworkspace.json`): the interface styles of the web shell, read as they are.
//!
//! A layout file names the blocks of the window (title bar, ribbon, options bar, palettes, view tabs, view bar,
//! status bar), where each goes, and a look (density, outline, tab shape, skin). The web shell's engine draws them
//! (`app-workspace.md`, "The workspace layout engine"); this module reads the same files so that the egui interface
//! can arrange its own parts by them. The files under `assets/workspaces/` are copies of the shell's, unchanged.
//!
//! The Pro skin (`look.skin: "pro"`) is paint on its own tokens; [`ProSkin`] carries the values of the shell's
//! stylesheet ("The Pro skin" in `app-workspace.css`), light and dark, and its bar heights.

use std::sync::OnceLock;

use egui::Color32;
use serde_json::Value;

/// `pro-cad1.ccworkspace.json`, byte for byte as the shell ships it.
pub const PRO_CAD1: &str = include_str!("../../../assets/workspaces/pro-cad1.ccworkspace.json");

/// One block of a layout.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub block: String,
    /// "top", "bottom", "left-panel", "view-top", "view-bottom", … or "none" (the block is not shown)
    pub place: String,
    pub order: i64,
    /// the block's other members (`quick`, `file`, `upper`, `lower`, `slots`, `command`, …)
    pub raw: Value,
}

/// The file's `look`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub density: String,
    pub outline: String,
    pub tabs: String,
    /// "pro" or empty
    pub skin: String,
}

/// A layout file.
#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub name_key: String,
    pub look: Look,
    pub blocks: Vec<Block>,
}

impl Workspace {
    /// Read a layout file. The format and version are checked; unknown members are kept in each block's `raw`.
    pub fn parse(text: &str) -> Result<Workspace, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("workspace file: {e}"))?;
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        if s(&v, "format") != "cadcraft-workspace" {
            return Err("workspace file: not a cadcraft-workspace file".into());
        }
        if v.get("version").and_then(Value::as_i64) != Some(1) {
            return Err("workspace file: only version 1 is read".into());
        }
        let id = s(&v, "id");
        if id.is_empty() {
            return Err("workspace file: no id".into());
        }
        let look = v.get("look").cloned().unwrap_or(Value::Null);
        let blocks = v
            .get("blocks")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter(|b| b.get("block").and_then(Value::as_str).is_some())
                    .map(|b| Block {
                        block: s(b, "block"),
                        place: s(b, "place"),
                        order: b.get("order").and_then(Value::as_i64).unwrap_or(0),
                        raw: b.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(Workspace {
            id,
            name: s(&v, "name"),
            name_key: s(&v, "nameKey"),
            look: Look { density: s(&look, "density"), outline: s(&look, "outline"), tabs: s(&look, "tabs"), skin: s(&look, "skin") },
            blocks,
        })
    }

    /// The block named `name`, when the layout shows it (a block placed "none" is not shown).
    pub fn block(&self, name: &str) -> Option<&Block> {
        self.blocks.iter().find(|b| b.block == name && b.place != "none")
    }

    pub fn has(&self, name: &str) -> bool {
        self.block(name).is_some()
    }

    /// A block's list member (`quick`, `file`, `slots`, `lower`): its strings, in order.
    pub fn list(&self, block: &str, key: &str) -> Vec<String> {
        self.block(block)
            .and_then(|b| b.raw.get(key))
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default()
    }

    pub fn pro(&self) -> bool {
        self.look.skin == "pro"
    }
}

/// What CadCraft puts in a view-bar slot: the input table's command ids, as the app's adapter lists them
/// (`slots` in workspace-cadcraft.js: scale = zoom window and previous, detail = line weights, fit = zoom extents,
/// layout = the four pane arrangements). A slot the adapter does not fill (`range`) is empty, as in the shell.
pub fn cadcraft_slot(slot: &str) -> &'static [&'static str] {
    match slot {
        "scale" => &["view.window", "view.previous"],
        "detail" => &["aids.lwt"],
        "fit" => &["view.extents"],
        "layout" => &["view.split-1", "view.split-2v", "view.split-2h", "view.split-4"],
        _ => &[],
    }
}

/// The layout file built into this interface for `id` (None: this interface has no file of that name, and keeps
/// its own arrangement).
pub fn builtin(id: &str) -> Option<&'static Workspace> {
    static PRO1: OnceLock<Option<Workspace>> = OnceLock::new();
    match id {
        "pro-cad1" => PRO1.get_or_init(|| Workspace::parse(PRO_CAD1).ok()).as_ref(),
        _ => None,
    }
}

/// The Pro skin's tokens (`--pro-*` in the shell's stylesheet).
#[derive(Clone, Copy, Debug)]
pub struct ProSkin {
    pub title: Color32,
    pub title_ink: Color32,
    pub title_muted: Color32,
    pub bar: Color32,
    pub band: Color32,
    pub panel: Color32,
    pub line: Color32,
    pub ink: Color32,
    pub muted: Color32,
    pub icon: Color32,
}

/// Bar heights of the skin at the shell's 16 px rem: title 2rem, tabs / options / view bars 1.75rem, status 1.5rem.
pub const PRO_TITLE_H: f32 = 32.0;
pub const PRO_BAR_H: f32 = 28.0;
pub const PRO_STATUS_H: f32 = 24.0;

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const fn pro_skin(dark: bool) -> ProSkin {
    if dark {
        ProSkin {
            title: rgb(0x12161B),
            title_ink: rgb(0xE6ECF2),
            title_muted: rgb(0x8E9BA8),
            bar: rgb(0x232A33),
            band: rgb(0x2A323C),
            panel: rgb(0x1E242C),
            line: rgb(0x3A4551),
            ink: rgb(0xE3E9EF),
            muted: rgb(0x9BA8B5),
            icon: rgb(0xCBD5DF),
        }
    } else {
        ProSkin {
            title: rgb(0x1E2630),
            title_ink: rgb(0xE9EEF3),
            title_muted: rgb(0x9FACB9),
            bar: rgb(0xE3E8ED),
            band: rgb(0xF4F6F8),
            panel: rgb(0xFFFFFF),
            line: rgb(0xC3CBD4),
            ink: rgb(0x18212C),
            muted: rgb(0x5A6774),
            icon: rgb(0x35414F),
        }
    }
}

/// The File tab's fill in the Pro skin: the app's colour mixed 86 % with black (`--pro-file`).
pub fn pro_file(accent: Color32) -> Color32 {
    let m = |c: u8| (f32::from(c) * 0.86).round() as u8;
    Color32::from_rgb(m(accent.r()), m(accent.g()), m(accent.b()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pro_cad1_is_read_as_the_shell_ships_it() {
        let w = builtin("pro-cad1").expect("the file parses");
        assert_eq!((w.id.as_str(), w.name.as_str(), w.name_key.as_str()), ("pro-cad1", "PRO-cad1 Ribbon", "shell.ws.procad1"));
        assert_eq!(w.look, Look { density: "compact".into(), outline: "none".into(), tabs: "underline".into(), skin: "pro".into() });
        assert!(w.pro());
        // the blocks it shows, and the one it places "none"
        for b in ["titlebar", "ribbon", "options", "palettes", "viewtabs", "viewbar", "statusbar"] {
            assert!(w.has(b), "{b}");
        }
        assert!(!w.has("toolbar"));
        assert_eq!(w.list("titlebar", "quick"), ["open", "save", "undo", "redo"]);
        assert_eq!(w.list("ribbon", "file"), ["open", "save"]);
        assert_eq!(w.list("viewbar", "slots"), ["scale", "detail", "range", "fit", "layout"]);
        assert_eq!(w.block("palettes").and_then(|b| b.raw.get("upper")).and_then(Value::as_str), Some("properties"));
        assert_eq!(w.block("statusbar").and_then(|b| b.raw.get("command")).and_then(Value::as_bool), Some(true));
    }

    #[test]
    fn other_files_are_refused_or_unknown() {
        assert!(builtin("docked").is_none());
        assert!(Workspace::parse("{}").is_err());
        assert!(Workspace::parse(r#"{"format":"cadcraft-workspace","version":2,"id":"x"}"#).is_err());
        assert!(Workspace::parse(r#"{"format":"cadcraft-workspace","version":1,"id":"x"}"#).is_ok_and(|w| w.blocks.is_empty() && !w.pro()));
    }

    #[test]
    fn the_file_tab_is_the_app_colour_darkened() {
        assert_eq!(pro_file(Color32::from_rgb(100, 200, 50)), Color32::from_rgb(86, 172, 43));
    }

    #[test]
    fn view_bar_slots_are_commands_of_the_input_table() {
        let ws = builtin("pro-cad1").expect("built in");
        let ids: Vec<&str> = ws.list("viewbar", "slots").iter().flat_map(|s| cadcraft_slot(s).iter().copied()).collect();
        assert_eq!(
            ids,
            ["view.window", "view.previous", "aids.lwt", "view.extents", "view.split-1", "view.split-2v", "view.split-2h", "view.split-4"]
        );
        for id in ids {
            assert!(cc_ribbon::cmd(id).is_some(), "{id} is not in the input table");
        }
        assert_eq!(ws.block("palettes").map(|b| b.place.as_str()), Some("left-panel"));
        assert_eq!(ws.block("viewtabs").map(|b| b.place.as_str()), Some("view-top"));
    }
}
