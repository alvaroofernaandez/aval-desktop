//! The pieces of a dialog that asks before something is lost, as ModalsDestructive draws it
//! (#47): the window dialog's look, with Cancelar focused.

use aval_desktop_core::i18n::t;
use gpui::{Context, Div, KeyDownEvent, Stateful, div, prelude::*, px};

use super::super::shell::HubView;
use super::MONO;
use crate::features::dialogs::view::{Look, Safety, action, hint, ring, safety};
use crate::theme::colors::Colors;

/// A label and its value in mono, 20 px high.
pub(super) fn row(label: &str, value: &str, c: &'static Colors) -> Div {
    div()
        .flex()
        .h(px(20.))
        .text_size(px(12.))
        .line_height(px(20.))
        .child(
            div()
                .w(px(120.))
                .flex_none()
                .text_color(c.muted)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(MONO)
                .child(value.to_string()),
        )
}

/// What stays as it was: the board's green shield and its line, 19 px high for one line.
pub(super) fn note(text: String, c: &'static Colors) -> Div {
    shield(&Safety::Undoable(text), c)
}

/// The safety line of a dialog that asks; the board's icon makes one line 19 px high.
pub(super) fn shield(line: &Safety, c: &'static Colors) -> Div {
    safety(line, c).text_color(c.fg).gap(px(6.)).min_h(px(19.))
}

impl HubView {
    /// Cancelar takes the focus; a click, Enter or Space on it closes the dialog.
    pub(super) fn cancels(&self, button: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        button
            .track_focus(&self.cancel)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    this.close_dialog(cx);
                    cx.stop_propagation();
                }
            }))
            .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx)))
    }

    /// esc, Cancelar with the focus ring, and the button that runs it.
    pub(super) fn ask_footer(
        &self,
        ok: &str,
        look: Look,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let cancel = self.cancels(action(&t("hub.run.cancel"), Look::Outline, c), cx);
        let ok = action(ok, look, c).on_click(cx.listener(|this, _, _, cx| this.confirm(cx)));
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(hint(t("dialogs.hint.cancel"), true, c))
            .child(ring(cancel, self.cancel_focused, c))
            .child(ring(ok, false, c))
    }

    /// esc, `other` and Cerrar with the focus ring: nothing is left to ask.
    pub(super) fn close_footer(
        &self,
        other: Option<Stateful<Div>>,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let close = self.cancels(action(&t("hub.run.close"), Look::Solid, c), cx);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(hint(t("hub.run.close"), true, c))
            .children(other.map(|b| ring(b, false, c)))
            .child(ring(close, self.cancel_focused, c))
    }
}
