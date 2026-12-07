//! The window's own commands.
//!
//! The repository's rule is that user-visible behaviour is a command, not logic buried in an event handler, and
//! that a frontend's UI-only commands live in a table of its own (`UI_COMMANDS`, ids stable because agents and
//! workspaces refer to them). This is that table for the SerenityOS window. It is deliberately separate from the
//! engine's `Session` commands: nothing here touches a document, it moves the camera and picks a space.
//!
//! Rung 4 starts here. Wiring the engine's `Session` behind these is what turns "pan/zoom/fit" into "the same
//! commands the CLI and the agents run", and it is the next rung.

use crate::Ui;

/// One window command: the id an agent would call, and what it does.
pub struct CommandSpec {
    pub id: &'static str,
    pub label: &'static str,
    /// the key that runs it (ASCII, as the shim forwards SerenityOS key codes for printable keys)
    pub key: Option<char>,
}

/// Every command the window answers to. Ids are stable; tests check they are unique and that each has a handler.
pub const UI_COMMANDS: &[CommandSpec] = &[
    CommandSpec { id: "view.fit", label: "Fit the drawing in the window", key: Some('f') },
    CommandSpec { id: "view.zoom_in", label: "Zoom in about the centre", key: Some('+') },
    CommandSpec { id: "view.zoom_out", label: "Zoom out about the centre", key: Some('-') },
    CommandSpec { id: "view.reset", label: "One pixel per drawing unit, at the centre", key: Some('1') },
    CommandSpec { id: "space.next", label: "Next space (model, then each layout)", key: Some('\t') },
    CommandSpec { id: "space.model", label: "Back to the model space", key: Some('m') },
];

/// The command bound to a key, if any.
pub fn for_key(key: char) -> Option<&'static CommandSpec> {
    UI_COMMANDS.iter().find(|c| c.key == Some(key))
}

/// Run one command. Unknown ids are an error naming the id, not a silent no-op.
pub fn dispatch(ui: &mut Ui, id: &str) -> Result<(), String> {
    let (w, h) = (ui.size().0 as f64, ui.size().1 as f64);
    match id {
        "view.fit" => ui.fit(),
        "view.zoom_in" => ui.view.zoom_at(1.25, w / 2.0, h / 2.0, w, h),
        "view.zoom_out" => ui.view.zoom_at(1.0 / 1.25, w / 2.0, h / 2.0, w, h),
        "view.reset" => ui.view.zoom = 1.0,
        "space.next" => {
            let n = ui.scene.spaces.len();
            if n > 0 {
                ui.scene.select((ui.scene.index + 1) % n);
                ui.fit();
            }
        }
        "space.model" => {
            ui.scene.select(0);
            ui.fit();
        }
        other => return Err(format!("unknown command `{other}`")),
    }
    ui.mark_dirty();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ui() -> Ui {
        let mut ui = Ui::new(crate::demo_scene());
        ui.resize(800, 600);
        ui
    }

    #[test]
    fn ids_are_unique_and_every_one_has_a_handler() {
        let mut seen = std::collections::BTreeSet::new();
        for c in UI_COMMANDS {
            assert!(seen.insert(c.id), "duplicate id {}", c.id);
            let mut u = ui();
            assert!(dispatch(&mut u, c.id).is_ok(), "{} has no handler", c.id);
        }
    }

    #[test]
    fn an_unknown_command_is_an_error_naming_the_id() {
        let mut u = ui();
        let e = dispatch(&mut u, "view.teleport").expect_err("must fail");
        assert!(e.contains("view.teleport"), "{e}");
    }

    #[test]
    fn zoom_in_then_out_returns_to_where_it_was() {
        let mut u = ui();
        let before = u.view.zoom;
        dispatch(&mut u, "view.zoom_in").expect("zoom in");
        assert!(u.view.zoom > before);
        dispatch(&mut u, "view.zoom_out").expect("zoom out");
        assert!((u.view.zoom - before).abs() < 1e-9, "{} vs {before}", u.view.zoom);
    }

    #[test]
    fn space_next_cycles_and_wraps() {
        let mut u = ui();
        let n = u.scene.spaces.len();
        assert!(n >= 1);
        for i in 1..=n {
            dispatch(&mut u, "space.next").expect("next");
            assert_eq!(u.scene.index, i % n);
        }
        dispatch(&mut u, "space.model").expect("model");
        assert_eq!(u.scene.index, 0);
    }

    #[test]
    fn keys_resolve_to_the_commands_the_table_names() {
        assert_eq!(for_key('f').map(|c| c.id), Some("view.fit"));
        assert_eq!(for_key('+').map(|c| c.id), Some("view.zoom_in"));
        assert!(for_key('z').is_none());
    }
}
