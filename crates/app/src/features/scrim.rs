//! The scrim of an overlay: a click on it must not take the keys from the overlay.

use gpui::{Div, FocusHandle, MouseButton, div, prelude::*};

/// A scrim covering its parent. A click on it focuses `focus` (the overlay's own
/// handle) and stops the window's click-to-focus, so Esc still reaches the overlay.
/// Put `.occlude()` on the card, or a click inside it would take a child's focus too.
pub fn scrim(focus: &FocusHandle) -> Div {
    let focus = focus.clone();
    div()
        .absolute()
        .size_full()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            window.focus(&focus, cx);
            window.prevent_default();
        })
}
