//! "Archivos": the `@` menu over the box, at most 256 px tall. Each row shows
//! the file name and its folder.

use aval_desktop_core::i18n::t;
use gpui::{FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

pub fn view(paths: &[&str], selected: usize, c: &'static Colors) -> impl IntoElement {
    div()
        .id("mention-menu")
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
                .child(t("composer.menu.files")),
        )
        .children(paths.iter().enumerate().map(|(i, path)| {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            div()
                .id(("mention-option", i))
                .role(Role::ListBoxOption)
                .h(px(36.))
                .flex_none()
                .px(px(10.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .gap(px(10.))
                .when(i == selected, |d| d.bg(c.sel))
                .child(
                    div()
                        .font_family(MONO)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(13.))
                        .child(SharedString::from(name.to_string())),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .child(SharedString::from(folder.to_string())),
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
