//! A notice line of the transcript: why a turn ended, and what can be done.

use aval_desktop_core::conversation::Notice;
use gpui::{FontWeight, IntoElement, Role, div, prelude::*, px};

use crate::assets::Icon;
use crate::theme::colors::Colors;

pub fn view(notice: &Notice, c: &'static Colors) -> impl IntoElement {
    div()
        .id("notice")
        .role(Role::Status)
        .flex()
        .items_center()
        .gap(px(8.))
        .py(px(4.))
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(c.muted)
        .child(Icon::TriangleAlert.view(14.).text_color(c.warn))
        .child(notice.text())
        .children(notice.actions().into_iter().map(|a| {
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg)
                .child(a)
                .into_any_element()
        }))
}
