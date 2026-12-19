//! The message box under the transcript (issue #40): the rules are
//! `aval_desktop_core::composer`; these are its keys and its views. Not built
//! yet: the effort chip and the orbit.

pub mod chips;
pub mod files;
pub mod input;
pub mod mention_menu;
pub mod offline_strip;
pub mod picker_menu;
pub mod queue_strip;
pub mod slash_menu;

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
        "up" | "down" if c.menu_open() => {
            c.select(if ks.key == "up" { -1 } else { 1 });
            Some(Action::None)
        }
        _ if m.control || m.platform || m.function => None,
        _ => match ks.key_char.as_deref() {
            Some(s) if !s.chars().any(char::is_control) => Some(c.insert(s)),
            _ => None,
        },
    }
}
