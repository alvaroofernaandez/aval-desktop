//! "Agente y modelo" and the mode list: a menu over the box, as tall as its rows.

use aval_desktop_core::composer::picker::{Kind, Picker};
use aval_desktop_core::i18n::t;
use gpui::{FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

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

fn head(c: &'static Colors) -> gpui::Div {
    div()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c.muted)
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
            // The header is the vendor's, and Claude's vendor has a mark of its own.
            let logo = brand_of(&row.value).map(|b| match b {
                Brand::Claude => Brand::Anthropic,
                b => b,
            });
            rows.push(
                head(c)
                    .when(i > 0, |d| d.mt(px(4.)))
                    .children(logo.map(|b| mark(b, Tone::Brand, light, 12.)))
                    .child(SharedString::from(row.group.clone()))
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
                // Under a header with a mark, the label lines up with the vendor's name.
                .when(!row.group.is_empty(), |d| d.pl(px(26.)))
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
            head(c)
                .h(px(30.))
                .text_size(px(13.))
                .text_color(c.fg)
                .child(title),
        )
        .children(rows)
        .when(p.footer(), |d| {
            d.child(
                div()
                    .id("picker-settings")
                    .role(Role::MenuItem)
                    .mt(px(6.))
                    .h(px(30.))
                    .flex_none()
                    .px(px(8.))
                    .border_t_1()
                    .border_color(c.border)
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .when(p.selected == p.rows.len(), |d| d.bg(c.sel))
                    .child(t("composer.picker.settings")),
            )
        })
}
