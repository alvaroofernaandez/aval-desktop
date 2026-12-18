//! The message box under the transcript (issue #40): the rules are
//! `aval_desktop_core::composer`; these are its keys and its views. Not built
//! yet: the queue strip, the `/` menu, the `@` menu, the agent and model picker,
//! the chips row.

pub mod input;

use aval_desktop_core::composer::{Action, Composer};
use gpui::Keystroke;

/// Runs a key on the composer; `None` when the key is not the box's.
pub fn apply(c: &mut Composer, ks: &Keystroke) -> Option<Action> {
    let m = &ks.modifiers;
    match ks.key.as_str() {
        "enter" if m.shift => Some(c.insert("\n")),
        "enter" => Some(c.enter()),
        "escape" => Some(c.escape()),
        "backspace" => {
            c.backspace();
            Some(Action::None)
        }
        _ if m.control || m.platform || m.function => None,
        _ => match ks.key_char.as_deref() {
            Some(s) if !s.chars().any(char::is_control) => Some(c.insert(s)),
            _ => None,
        },
    }
}
