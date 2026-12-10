//! The Settings dialog, 960×720, as the Settings board draws it.

use aval_desktop_core::i18n::t;
use aval_desktop_core::settings::Settings;
use gpui::{
    Context, Div, FontWeight, IntoElement, Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::controls::{self, MONO};
use super::sections::{Control, Row, Section, rows};
use crate::assets::Icon;
use crate::brand::{Brand, Tone, mark};
use crate::theme::colors::Colors;
use crate::theme::palette;

pub const WIDTH: f32 = 960.;
pub const HEIGHT: f32 = 720.;

pub struct SettingsDialog {
    section: Section,
    settings: Settings,
}

impl SettingsDialog {
    pub fn new(section: Section, settings: Settings) -> Self {
        SettingsDialog { section, settings }
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let palette = palette(self.settings.appearance.theme, window.appearance());
        let c = palette.colors;
        div()
            .id("settings")
            .role(Role::Dialog)
            .aria_label(SharedString::from(t("settings.title")))
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .flex()
            .flex_col()
            .rounded(px(16.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(13.))
            .child(header(c))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(nav(self.section, c))
                    .child(content(self.section, &self.settings, c, palette.is_light())),
            )
            .child(footer(c))
    }
}

fn header(c: &Colors) -> Div {
    div()
        .h(px(52.))
        .flex_none()
        .px(px(20.))
        // One extra top pixel puts a centred half pixel where Chrome rounds it (GPUI rounds toward zero).
        .pt(px(13.))
        .pb(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(c.border)
        .child(Icon::Gear.view(16.).text_color(c.muted))
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("settings.title")),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("search")
                .role(Role::SearchInput)
                .aria_label(SharedString::from(t("settings.search")))
                .w(px(240.))
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .bg(c.panel)
                .text_color(c.muted)
                .child(Icon::Search.view(14.).text_color(c.muted))
                // A text field pads its text 2 px, as the board's input does.
                .child(
                    div()
                        .pl(px(2.))
                        .text_size(px(12.))
                        .child(t("settings.search")),
                ),
        )
        .child(
            div()
                .id("close")
                .role(Role::Button)
                .aria_label(SharedString::from(t("settings.close")))
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .text_color(c.muted)
                .hover(|s| s.bg(c.hover))
                .child(Icon::X.view(16.).text_color(c.muted)),
        )
}

fn nav(current: Section, c: &Colors) -> impl IntoElement {
    div()
        .id("nav")
        .role(Role::Navigation)
        .aria_label(SharedString::from(t("settings.nav")))
        .w(px(220.))
        .flex_none()
        .p(px(8.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .border_r_1()
        .border_color(c.border)
        .children(Section::ALL.into_iter().enumerate().map(|(i, section)| {
            let on = section == current;
            div()
                .id(("section", i))
                .role(Role::Tab)
                .aria_selected(on)
                .h(px(32.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(px(8.))
                .when(on, |d| d.bg(c.sel).text_color(c.fg))
                .when(!on, |d| d.text_color(c.muted).hover(|s| s.bg(c.hover)))
                .child(
                    section
                        .icon()
                        .view(16.)
                        .text_color(if on { c.fg } else { c.muted }),
                )
                .child(section.title())
        }))
}

fn content(section: Section, settings: &Settings, c: &Colors, light: bool) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px(px(24.))
        .py(px(20.))
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(section.title()),
                )
                .children(section.hint().map(|hint| {
                    div()
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(c.muted)
                        .child(hint)
                })),
        )
        .child(
            div().flex().flex_col().children(
                rows(section, settings)
                    .into_iter()
                    .map(|r| row(r, c, light)),
            ),
        )
}

fn row(row: Row, c: &Colors, light: bool) -> Div {
    let tall = matches!(row.control, Control::Cards { .. });
    let font_size = matches!(row.control, Control::Stepper { .. });
    let id = SharedString::from(row.title.clone());
    div()
        .h(px(if tall { 96. } else { 64. }))
        // As in the header: Chrome rounds the centred half pixel down the page.
        .pt(px(1.))
        .flex()
        .items_center()
        .gap(px(24.))
        .border_b_1()
        .border_color(c.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(row.title),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(c.muted)
                        .when(font_size, |d| {
                            d.child(mark(Brand::JetBrains, Tone::Brand, light, 12.))
                        })
                        .child(div().flex_1().min_w_0().child(row.hint)),
                ),
        )
        .child(match row.control {
            Control::Segmented { options, selected } => {
                controls::segmented(id, &options, selected, c).into_any_element()
            }
            Control::Cards { options, selected } => {
                controls::cards(id, &options, selected, c).into_any_element()
            }
            Control::Switch { on, .. } => controls::switch(id, on, c).into_any_element(),
            Control::Stepper { value } => controls::stepper(
                &value,
                t("settings.appearance.font_size.smaller"),
                t("settings.appearance.font_size.larger"),
                t("settings.appearance.font_size.decrease"),
                t("settings.appearance.font_size.increase"),
                c,
            )
            .into_any_element(),
            Control::Button { label } => controls::button(label, c).into_any_element(),
        })
}

fn footer(c: &Colors) -> Div {
    div()
        .h(px(44.))
        .flex_none()
        .px(px(20.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_t_1()
        .border_color(c.border)
        .text_size(px(12.))
        .text_color(c.muted)
        .child(div().flex_1().child(t("settings.footer.saved")))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(11.))
                        .px(px(5.))
                        .py(px(1.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c.border)
                        .child(t("settings.footer.esc")),
                )
                .child(t("settings.footer.to_close")),
        )
}
