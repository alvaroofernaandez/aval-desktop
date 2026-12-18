//! The docked permission card (SessionPermission): warn border, the tool's
//! title and one button per choice. Keys 1 to 3 and Esc are `Permission::key`
//! and `Choice::Cancelled`; the initial focus on "No permitir" waits for the
//! live wiring.

use aval_desktop_core::conversation::{Choice, Permission};
use gpui::{AnyElement, Div, FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use crate::features::decisions::card::{MAX_WIDTH, OnAnswer};
use crate::theme::colors::Colors;
use crate::theme::led::{LedSize, LedState, led};

pub fn card(
    p: &Permission,
    reduce: bool,
    c: &'static Colors,
    press: impl Fn(Choice) -> OnAnswer,
) -> Div {
    let choices = p.buttons().into_iter().chain(p.link());
    div()
        .w_full()
        .max_w(px(MAX_WIDTH))
        .flex()
        .flex_col()
        .gap(px(8.))
        .py(px(14.))
        .px(px(16.))
        .rounded(px(12.))
        .border_1()
        .border_color(c.warn)
        .bg(c.raised)
        .text_color(c.fg)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(led(LedState::Waiting, LedSize::Sm, c, reduce))
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(p.title.clone()),
                ),
        )
        .child(
            div().flex().justify_end().gap(px(8.)).children(
                choices
                    .enumerate()
                    .map(|(i, choice)| button(i, choice, press(choice), c)),
            ),
        )
}

fn button(i: usize, choice: Choice, on: OnAnswer, c: &'static Colors) -> AnyElement {
    let label = SharedString::from(choice.label());
    let main = matches!(choice, Choice::Once);
    div()
        .id(("choice", i))
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(32.))
        .flex()
        .items_center()
        .px(px(12.))
        .rounded(px(8.))
        .text_size(px(13.))
        .when(main, |d| d.bg(c.fg).text_color(c.panel))
        .when(!main, |d| d.border_1().border_color(c.border))
        .on_click(on)
        .child(label)
        .into_any_element()
}
