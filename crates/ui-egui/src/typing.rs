//! Typing anywhere (0.12.1 `cadcraft.js`'s document keydown, `app-input-ui.js`'s one capture handler): a printable
//! key pressed while no text field and no dialog has the keyboard goes to CadCraft's own command line, wherever the
//! pointer is — on the drawing, on a toolbar button, on the status bar. The reference's rules, in its order:
//!
//!   * a modal dialog (`document.querySelector('dialog[open]')`) blocks every key: the dialog's own fields take them;
//!   * a text field (an input, textarea, select or contenteditable) keeps what is typed in it;
//!   * Enter and Space with the focus on the page submit the line; Escape cancels;
//!   * letters, digits and punctuation go into the command line, at its end, with the caret in the line;
//!   * a shortcut (Ctrl/Alt/F-key) is never typing.
//!
//! egui has no per-node key target: the window tracks last frame's focus ([`FocusState`]) and this module says where a
//! key goes ([`route`]). The window then moves the event: a `Text` event is taken out of the raw input and appended to
//! the command line when the line owns the keyboard, or dropped when a dialog with no focused field owns it. The
//! state machine is pure, so the rules are tested without a GUI harness (the window only moves events).

/// What owns the keyboard this frame, as the last frame saw it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FocusState {
    /// the command line's text field has the keyboard
    pub command_line: bool,
    /// another text field (a panel's box, a dialog's field) has it
    pub other_field: bool,
}

/// The dialogs that take the keyboard away from the command line. The reference's `dialog[open]` covers every one;
/// this port keeps one flag per dialog the window can draw, so a dialog that is open is never typed through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modals {
    pub settings: bool,
    pub plot: bool,
    pub page_setup: bool,
    pub layer_states: bool,
    pub choose: bool,
    pub quick_select: bool,
    pub find: bool,
    pub about: bool,
    pub units: bool,
    /// the "I'm new…" tour card (0.12.1 app-newhere.js stops the app's keys while it is open)
    pub tour: bool,
    /// a dialog another module draws (recovery, live, …)
    pub other: bool,
}

impl Modals {
    pub fn any(&self) -> bool {
        self.settings
            || self.plot
            || self.page_setup
            || self.layer_states
            || self.choose
            || self.quick_select
            || self.find
            || self.about
            || self.units
            || self.tour
            || self.other
    }
}

/// The kind of key the route rules care about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyKind {
    /// a printable character (a `Text` event, or a key that types one)
    Printable,
    Enter,
    Space,
    Escape,
    Backspace,
    /// arrows, F-keys, Tab, a shortcut …
    Other,
}

/// Where a key goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    /// append it to the command line (it does not have the keyboard yet)
    CommandLine,
    /// leave it to the text field that has the keyboard
    Field,
    /// a dialog has the keyboard: the key is not the command line's
    Dialog,
    /// Enter/Space with the page focused: submit the command line
    Submit,
    /// Escape with the page focused: cancel the command / drop the selection
    Cancel,
    /// nothing this port does with it
    None,
}

/// Where one key goes. `command_wants_text`: the running command asks for a text answer, so Space is a space rather
/// than Enter (cadcraft.js `engine.expects !== 'string'`).
pub fn route(focus: FocusState, modal: bool, key: KeyKind, command_wants_text: bool) -> Route {
    if modal {
        return if focus.other_field { Route::Field } else { Route::Dialog };
    }
    if focus.other_field {
        return Route::Field;
    }
    match key {
        KeyKind::Printable => Route::CommandLine,
        KeyKind::Enter => {
            if focus.command_line {
                Route::Submit
            } else {
                // Enter on the page (canvas, a button, the status bar) submits, as the reference's handler does
                Route::Submit
            }
        }
        KeyKind::Space => {
            if command_wants_text {
                Route::CommandLine
            } else if focus.command_line {
                Route::Submit
            } else {
                // on the page Space is Enter; with the line focused the window's "ends with a space" path submits too
                Route::Submit
            }
        }
        KeyKind::Escape => Route::Cancel,
        KeyKind::Backspace => {
            if focus.command_line {
                Route::CommandLine
            } else {
                Route::None
            }
        }
        KeyKind::Other => Route::None,
    }
}

/// Append typed text to the command line. Text the person typed is never an instruction to this window: control
/// characters (a newline, a tab a dialog's field sent) are refused, and an empty string appends nothing. Returns
/// whether anything was appended.
pub fn append_typed(line: &mut String, text: &str) -> bool {
    if text.is_empty() || text.chars().any(char::is_control) {
        return false;
    }
    line.push_str(text);
    true
}

/// Is a `Text` event one the command line should take? (A control character, or an empty event, is not typing.)
pub fn is_typing(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cmd() -> FocusState {
        FocusState { command_line: true, other_field: false }
    }
    fn page() -> FocusState {
        FocusState { command_line: false, other_field: false }
    }
    fn field() -> FocusState {
        FocusState { command_line: false, other_field: true }
    }

    #[test]
    fn a_printable_key_anywhere_reaches_the_command_line() {
        for f in [page(), cmd()] {
            assert_eq!(route(f, false, KeyKind::Printable, false), Route::CommandLine);
        }
        // Space at a point prompt types a space; anything else submits
        assert_eq!(route(page(), false, KeyKind::Space, false), Route::Submit);
        assert_eq!(route(page(), false, KeyKind::Space, true), Route::CommandLine);
        assert_eq!(route(page(), false, KeyKind::Enter, false), Route::Submit);
        assert_eq!(route(page(), false, KeyKind::Escape, false), Route::Cancel);
    }

    #[test]
    fn a_text_field_keeps_what_is_typed_in_it() {
        for k in [KeyKind::Printable, KeyKind::Enter, KeyKind::Space, KeyKind::Escape, KeyKind::Backspace] {
            assert_eq!(route(field(), false, k, false), Route::Field);
        }
        // Backspace on the page is not a command-line edit (Delete is the editor's)
        assert_eq!(route(page(), false, KeyKind::Backspace, false), Route::None);
        assert_eq!(route(cmd(), false, KeyKind::Backspace, false), Route::CommandLine);
    }

    #[test]
    fn a_dialog_takes_the_keyboard_even_from_the_command_line() {
        for k in [KeyKind::Printable, KeyKind::Enter, KeyKind::Space, KeyKind::Escape] {
            assert_eq!(route(cmd(), true, k, false), Route::Dialog);
        }
        // but a dialog's own focused field keeps what is typed in it
        assert_eq!(route(field(), true, KeyKind::Printable, false), Route::Field);
        assert_eq!(route(field(), true, KeyKind::Enter, false), Route::Field);
    }

    #[test]
    fn shortcuts_are_never_typing() {
        assert_eq!(route(page(), false, KeyKind::Other, false), Route::None);
        assert_eq!(route(cmd(), false, KeyKind::Other, false), Route::None);
    }

    #[test]
    fn text_is_appended_and_control_characters_are_refused() {
        let mut line = String::from("LI");
        assert!(append_typed(&mut line, "NE"));
        assert_eq!(line, "LINE");
        assert!(!append_typed(&mut line, "\n"));
        assert!(!append_typed(&mut line, ""));
        assert!(!append_typed(&mut line, "a\tb"));
        assert_eq!(line, "LINE");
        assert!(is_typing("0,0"));
        assert!(!is_typing("\r\n"));
    }

    #[test]
    fn every_modal_blocks() {
        let m = Modals { settings: true, ..Modals::default() };
        assert!(m.any());
        assert!(!Modals::default().any());
        for m in [
            Modals { plot: true, ..Modals::default() },
            Modals { page_setup: true, ..Modals::default() },
            Modals { layer_states: true, ..Modals::default() },
            Modals { choose: true, ..Modals::default() },
            Modals { quick_select: true, ..Modals::default() },
            Modals { find: true, ..Modals::default() },
            Modals { about: true, ..Modals::default() },
            Modals { units: true, ..Modals::default() },
            Modals { tour: true, ..Modals::default() },
            Modals { other: true, ..Modals::default() },
        ] {
            assert!(m.any());
        }
    }
}
