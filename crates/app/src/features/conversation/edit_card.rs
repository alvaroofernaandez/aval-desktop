//! The edit card (Transcript board, "Tarjeta de edición"): the file, `+A −B` and
//! the first 12 changed lines, then how many more with a fade.

use aval_desktop_core::conversation::edit::{EditCard, Mark, Row};
use gpui::{
    AnyElement, Div, IntoElement, Role, SharedString, div, linear_color_stop, linear_gradient,
    prelude::*, px,
};

use crate::assets::Icon;
use crate::theme::colors::{Colors, faded};

const MONO: &str = "JetBrains Mono";
const LINE: f32 = 18.;

fn mono(text: String, color: gpui::Rgba) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(12.))
        .line_height(px(16.))
        .flex_none()
        .text_color(color)
        .child(text)
}

fn row(r: &Row, c: &'static Colors) -> Div {
    let (sign, color, bg) = match r.mark {
        Mark::Context => (" ", c.muted, None),
        Mark::Added => ("+", c.ok, Some(c.ok_bg)),
        Mark::Removed => ("−", c.fail, Some(c.fail_bg)),
    };
    div()
        .h(px(LINE))
        .flex_none()
        .flex()
        .when_some(bg, |d, bg| d.bg(bg))
        .child(
            div()
                .w(px(32.))
                .flex_none()
                .pr(px(6.))
                .text_right()
                .text_color(c.muted)
                .child(r.number.to_string()),
        )
        .child(
            div()
                .w(px(14.))
                .flex_none()
                .text_center()
                .text_color(color)
                .child(sign),
        )
        .child(div().whitespace_nowrap().child(r.text.clone()))
}

pub fn view(card: &EditCard, c: &'static Colors) -> AnyElement {
    let header = div()
        .h(px(33.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .border_b_1()
        .border_color(c.border)
        .child(Icon::FilePlus.view(14.).text_color(c.muted))
        .child(mono(card.path.clone(), c.fg))
        .child(mono(format!("+{}", card.added()), c.ok))
        .child(mono(format!("−{}", card.removed()), c.fail));
    let body = div()
        .relative()
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .py(px(6.))
        .bg(c.raised)
        .font_family(MONO)
        .text_size(px(12.))
        .line_height(px(LINE))
        .text_color(c.fg)
        .children(card.visible().iter().map(|r| row(r, c)))
        .when(card.more() > 0, |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(36.))
                    .bg(linear_gradient(
                        180.,
                        linear_color_stop(faded(c.raised, 0.), 0.),
                        linear_color_stop(c.raised, 1.),
                    )),
            )
        });
    div()
        .id(SharedString::from(format!("edit-{}", card.path)))
        .role(Role::Group)
        .aria_label(SharedString::from(card.path.clone()))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(10.))
        .border_1()
        .border_color(c.border)
        .text_color(c.fg)
        .child(header)
        .child(body)
        .children(card.more_label().map(|label| {
            div()
                .h(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(12.))
                .bg(c.raised)
                .text_size(px(12.))
                .text_color(c.muted)
                .child(Icon::ChevronDown.view(12.))
                .child(label)
        }))
        .into_any_element()
}
