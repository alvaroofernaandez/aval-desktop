//! A one-line text field: typed characters and Backspace; no selection, no IME.
//! The owner keeps the text and the focus handle and edits on key down.

use gpui::{Div, FocusHandle, Keystroke, Stateful, Window, div, prelude::*, px};

use crate::theme::colors::Colors;

/// Applies `keystroke` to `text`; true when the text changed.
pub fn edit(text: &mut String, keystroke: &Keystroke) -> bool {
    let m = &keystroke.modifiers;
    if m.control || m.platform || m.function {
        return false;
    }
    if keystroke.key == "backspace" {
        return text.pop().is_some();
    }
    match keystroke.key_char.as_deref() {
        Some(c) if !c.chars().any(char::is_control) => {
            text.push_str(c);
            true
        }
        _ => false,
    }
}

/// The text, or `placeholder` in `muted` while empty, with a caret while focused.
pub fn line(
    id: &'static str,
    text: &str,
    placeholder: &str,
    focus: &FocusHandle,
    window: &Window,
    c: &Colors,
) -> Stateful<Div> {
    let empty = text.is_empty();
    div()
        .id(id)
        .track_focus(focus)
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .overflow_hidden()
        .when(!empty, |d| d.text_color(c.fg).child(text.to_string()))
        .when(focus.is_focused(window), |d| {
            d.child(div().w(px(1.)).h(px(14.)).flex_none().bg(c.fg))
        })
        .when(empty, |d| {
            d.text_color(c.muted).child(placeholder.to_string())
        })
}
