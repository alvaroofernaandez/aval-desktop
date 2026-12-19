//! "Agente y modelo" and the mode list: a menu over the box, at most 256 px tall.

use aval_desktop_core::composer::picker::{Kind, Picker};
use aval_desktop_core::i18n::t;
use gpui::{IntoElement, Role, SharedString, div, prelude::*, px};

use crate::assets::Icon;
use crate::brand::{Brand, Tone, mark};
use crate::theme::colors::Colors;

/// The mark of an agent of the catalogue.
pub fn brand_of(agent: &str) -> Option<Brand> {
    match agent {
        "claude" => Some(Brand::Claude),
        "codex" => Some(Brand::OpenAi),
        "gemini" => Some(Brand::Gemini),
        "opencode" => Some(Brand::OpenCode),
        _ => None,
    }
}

fn head(text: SharedString, c: &'static Colors) -> gpui::Div {
    div()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(c.muted)
        .child(text)
}

pub fn view(p: &Picker, light: bool, c: &'static Colors) -> impl IntoElement {
    let title = t(match p.kind {
        Kind::Agent => "composer.picker.title",
        Kind::Mode => "composer.picker.modes",
    });
    let mut last = "";
    let mut rows = Vec::new();
    for (i, row) in p.rows.iter().enumerate() {
        if row.group != last && !row.group.is_empty() {
            let logo = brand_of(&row.value).map(|b| mark(b, Tone::Brand, light, 12.));
            rows.push(
                head(SharedString::from(row.group.clone()), c)
                    .mt(px(4.))
                    .children(logo)
                    .into_any_element(),
            );
        }
        last = &row.group;
        rows.push(
            div()
                .id(("picker-option", i))
                .role(Role::MenuItemRadio)
                .h(px(28.))
                .flex_none()
                .px(px(8.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(13.))
                .when(i == p.selected, |d| d.bg(c.sel))
                .child(div().flex_1().child(SharedString::from(row.label.clone())))
                .when(row.checked, |d| d.child(Icon::Check.view(14.)))
                .into_any_element(),
        );
    }
    div()
        .id("picker-menu")
        .role(Role::Menu)
        .w(px(380.))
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
            head(SharedString::from(title), c)
                .h(px(30.))
                .text_size(px(13.))
                .text_color(c.fg),
        )
        .children(rows)
        .when(p.footer(), |d| {
            d.child(
                div()
                    .id("picker-settings")
                    .role(Role::MenuItem)
                    .mt(px(4.))
                    .h(px(28.))
                    .flex_none()
                    .px(px(8.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .when(p.selected == p.rows.len(), |d| d.bg(c.sel))
                    .child(t("composer.picker.settings")),
            )
        })
}
