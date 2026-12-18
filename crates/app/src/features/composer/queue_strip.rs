//! "1 en cola · se envía al terminar este turno": the warn chip above the text.

use aval_desktop_core::i18n::{t, t_with};
use gpui::{IntoElement, Role, SharedString, div, prelude::*, px};

use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;

/// `on_remove` drops the last queued message.
pub fn view(count: usize, c: &'static Colors, on_remove: OnAnswer) -> impl IntoElement {
    let text = match count {
        1 => t("composer.queue.one"),
        n => t_with("composer.queue.many", &[("n", &n.to_string())]),
    };
    div().h(px(20.)).flex().items_center().child(
        div()
            .h(px(20.))
            .pl(px(7.))
            .pr(px(2.))
            .rounded(px(6.))
            .bg(c.warn_bg)
            .text_color(c.warn)
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.))
            .line_height(px(16.))
            .child(Icon::Clock.view(12.).text_color(c.warn))
            .child(text)
            .child(
                div()
                    .id("unqueue")
                    .role(Role::Button)
                    .aria_label(SharedString::from(t("composer.queue.remove")))
                    .size(px(16.))
                    .rounded(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(on_remove)
                    .child(Icon::X.view(12.).text_color(c.warn)),
            ),
    )
}
