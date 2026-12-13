//! The main area with nothing to draw: it says what to do and offers the button.

use aval_desktop_core::i18n::t;
use aval_desktop_core::shell::Empty;
use gpui::{Context, Div, FontWeight, Role, SharedString, div, prelude::*, px};

use super::FrameView;
use crate::features::keys::kbd;
use crate::theme::colors::Colors;

impl FrameView {
    /// The empty state, when the model asks for one.
    pub(super) fn empty_view(&self, c: &'static Colors, cx: &mut Context<Self>) -> Option<Div> {
        let (key, action) = match self.model.empty? {
            Empty::NoSpace => ("shell.empty.space", "space.new"),
            Empty::NoTab => ("shell.empty.tab", "tab.new"),
        };
        let keys = self
            .keys
            .keymap
            .chord_of(action)
            .map(|k| k.glyphs(self.keys.keymap.mac))
            .unwrap_or_default();
        let label = t(&format!("{key}.action"));
        let button = div()
            .id("empty-action")
            .role(Role::Button)
            .aria_label(SharedString::from(label.clone()))
            .h(px(32.))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(14.))
            .rounded(px(8.))
            .border_1()
            .border_color(c.strong)
            .bg(c.sel)
            .hover(|d| d.bg(c.hover))
            .on_click(cx.listener(move |this, _, window, cx| this.run(action, window, cx)))
            .child(label)
            .child(kbd(keys, false, c));
        Some(
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .max_w(px(420.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.))
                        .text_center()
                        .child(
                            div()
                                .text_size(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(t(&format!("{key}.title"))),
                        )
                        .child(div().text_color(c.muted).child(t(&format!("{key}.hint"))))
                        .child(button),
                ),
        )
    }
}
