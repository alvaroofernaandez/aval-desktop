//! The card over the dimmed window, and the pill that says the reminder waits.

use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    Animation, AnimationExt, ClickEvent, FontWeight, Hsla, IntoElement, Role, SharedString, Window,
    div, prelude::*, px, relative,
};

use super::{drops, show_duration, water_color};
use crate::assets::Icon;
use crate::theme::colors::Colors;

pub const CARD_WIDTH: f32 = 360.;

pub fn dark(c: &Colors) -> bool {
    c.win.r + c.win.g + c.win.b < 1.5
}

/// The card, with the drops unless `reduce`; reduced motion shows the card
/// alone, with no dimming, drops or fade, for the same time.
pub fn card(interval_min: u8, reduce: bool, c: &'static Colors, id: u64) -> impl IntoElement {
    let tint = water_color(dark(c));
    let mut dim = Hsla::from(c.scrim);
    dim.a = if reduce { 0. } else { 0.5 };
    let card = div()
        .w(px(CARD_WIDTH))
        .py(px(28.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(6.))
        .rounded(px(12.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(Icon::GlassWater.view(22.).text_color(tint))
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(24.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c.fg)
                .child(t("water.card.title")),
        )
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(c.muted)
                .child(t_with(
                    "water.card.sub",
                    &[("min", &interval_min.to_string())],
                )),
        );
    let layer = div()
        .id(("water-card", id as usize))
        .role(Role::Status)
        .aria_label(SharedString::from(t("water.card.title")))
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(dim)
        .child(card);
    if reduce {
        return layer.into_any_element();
    }
    layer
        .with_animation(
            ("water-rain", id as usize),
            Animation::new(show_duration()),
            move |layer, t| {
                layer.children(drops::at(false, t).into_iter().map(|d| {
                    div()
                        .absolute()
                        .left(relative(d.x))
                        .top(relative(d.y))
                        .size(px(4.))
                        .rounded(px(2.))
                        .bg(tint)
                        .opacity(d.alpha)
                }))
            },
        )
        .into_any_element()
}

/// The pill at the bottom right while the reminder waits for an agent.
pub fn held(
    place: &str,
    c: &'static Colors,
    on_reply: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id("water-held")
        .role(Role::Status)
        .absolute()
        .right(px(20.))
        .bottom(px(20.))
        .w(px(360.))
        .px(px(14.))
        .py(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(12.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(Icon::GlassWater.view(14.).text_color(water_color(dark(c))))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(c.fg)
                        .child(t_with("water.held.title", &[("place", place)])),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .child(t("water.held.sub")),
                ),
        )
        .child(
            div()
                .id("water-reply")
                .role(Role::Button)
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .text_size(px(12.))
                .hover(|d| d.bg(c.hover))
                .on_click(on_reply)
                .child(t("water.held.action")),
        )
}
