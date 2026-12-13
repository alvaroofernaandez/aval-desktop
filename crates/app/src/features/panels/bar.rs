//! The "Fijados" bar over the panes (TablePins board): the pins of the repo
//! of the focused terminal, each with its "Quitar", and the hint for `p`.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::panels::{Pin, PinKind};
use gpui::{
    Context, Div, FontWeight, IntoElement, Role, SharedString, Stateful, div, prelude::*, px,
};

use crate::assets::Icon;
use crate::features::terminal::view::pin_chord;
use crate::theme::colors::Colors;

pub const HEIGHT: f32 = 40.;

/// What the bar asks of the view that holds it; the index is the pin's place.
pub struct Handlers<V: 'static> {
    pub open: fn(&mut V, usize, &mut Context<V>),
    pub remove: fn(&mut V, usize, &mut Context<V>),
    /// "Fijar línea": pins the focused terminal's selection.
    pub pin_line: fn(&mut V, &mut Context<V>),
}

/// The bar, or nothing when the repo has no pins.
pub fn bar<V: 'static>(
    pins: &[Pin],
    c: &'static Colors,
    on: &Handlers<V>,
    cx: &mut Context<V>,
) -> Option<Stateful<Div>> {
    if pins.is_empty() {
        return None;
    }
    let (open, remove, pin_line) = (on.open, on.remove, on.pin_line);
    let chips: Vec<_> = pins
        .iter()
        .enumerate()
        .map(|(i, pin)| chip(i, pin, c, open, remove, cx))
        .collect();
    Some(
        div()
            .id("pins-bar")
            .role(Role::Region)
            .aria_label(SharedString::from(t("pins.title")))
            .h(px(HEIGHT))
            .w_full()
            .flex_none()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.win)
            .child(
                div()
                    .text_color(c.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .child(t("pins.title")),
            )
            .children(chips)
            .child(
                div()
                    .id("pins-pin-line")
                    .role(Role::Button)
                    .aria_label(SharedString::from(t("pins.pin_line")))
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_color(c.muted)
                    .cursor_pointer()
                    .on_click(cx.listener(move |v, _, _, cx| pin_line(v, cx)))
                    .child(
                        div()
                            .font_family("JetBrains Mono")
                            .text_size(px(11.))
                            .px(px(5.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(c.border)
                            .child(pin_chord()),
                    )
                    .child(t("pins.pin_line")),
            ),
    )
}

fn chip<V: 'static>(
    i: usize,
    pin: &Pin,
    c: &'static Colors,
    open: fn(&mut V, usize, &mut Context<V>),
    remove: fn(&mut V, usize, &mut Context<V>),
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    let name = SharedString::from(pin.label.clone());
    let openable = pin.kind == PinKind::Link;
    let label = div()
        .id(("pin-open", i))
        .role(if openable { Role::Button } else { Role::Label })
        .aria_label(SharedString::from(t_with(
            "pins.open",
            &[("name", &pin.label)],
        )))
        .font_family("JetBrains Mono")
        .text_size(px(12.))
        .text_color(c.fg)
        .child(name)
        .when(openable, |d| {
            d.cursor_pointer()
                .on_click(cx.listener(move |v, _, _, cx| open(v, i, cx)))
        });
    div()
        .h(px(26.))
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(8.))
        .pr(px(4.))
        .rounded(px(6.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(label)
        .child(
            div()
                .id(("pin-remove", i))
                .role(Role::Button)
                .aria_label(SharedString::from(t_with(
                    "pins.remove",
                    &[("name", &pin.label)],
                )))
                .size(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .text_color(c.muted)
                .cursor_pointer()
                .hover(|d| d.bg(c.hover))
                .on_click(cx.listener(move |v, _, _, cx| remove(v, i, cx)))
                .child(Icon::X.view(12.)),
        )
}
