//! "Comandos": the `/` menu over the box, at most 256 px tall.

use aval_desktop_core::i18n::t;
use gpui::{FontWeight, IntoElement, Role, div, prelude::*, px};

use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

pub fn view(rows: &[(&str, &str)], selected: usize, c: &'static Colors) -> impl IntoElement {
    div()
        .id("slash-menu")
        .role(Role::ListBox)
        .w_full()
        .max_h(px(256.))
        .p(px(6.))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(12.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .shadow_lg()
        .text_color(c.fg)
        .child(
            div()
                .h(px(24.))
                .px(px(10.))
                .flex()
                .items_center()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(t("composer.menu.commands")),
        )
        .children(rows.iter().enumerate().map(|(i, (name, help))| {
            div()
                .id(("slash-option", i))
                .role(Role::ListBoxOption)
                .h(px(36.))
                .flex_none()
                .px(px(10.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .gap(px(12.))
                .text_size(px(13.))
                .when(i == selected, |d| d.bg(c.sel))
                .child(
                    div()
                        .flex_none()
                        .font_family(MONO)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("/{name}")),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(c.muted)
                        .child(help.to_string()),
                )
        }))
        .child(
            div()
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .text_size(px(11.))
                .text_color(c.muted)
                .child(t("composer.menu.close")),
        )
}
