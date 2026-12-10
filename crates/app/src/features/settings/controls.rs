//! The Settings board's controls, drawn from tokens.

use std::rc::Rc;

use gpui::{
    App, ClickEvent, Div, FontWeight, Role, SharedString, Stateful, Toggled, Window, div,
    prelude::*, px,
};

use crate::assets::Icon;
use crate::theme::colors::{ANSI_DARK, Colors, DARK, LIGHT};

pub const MONO: &str = "JetBrains Mono";

/// Called with the index of the choice clicked, in the row's `picks` order.
pub type Pick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

fn on(pick: &Pick, i: usize) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let pick = pick.clone();
    move |_, window, cx| pick(i, window, cx)
}

/// A row of buttons, one pressed: 28 px on `panel`, 22 px buttons.
pub fn segmented(
    id: SharedString,
    options: &[String],
    selected: usize,
    pick: &Pick,
    c: &Colors,
) -> Stateful<Div> {
    div()
        .id(id.clone())
        .role(Role::Group)
        .aria_label(id)
        .h(px(28.))
        .flex()
        .flex_none()
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .bg(c.panel)
        .children(options.iter().enumerate().map(|(i, option)| {
            let on = i == selected;
            div()
                .id(("option", i))
                .role(Role::Button)
                .aria_label(SharedString::from(option.clone()))
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .h(px(22.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(12.))
                .when(on, |b| b.bg(c.sel).text_color(c.fg))
                .when(!on, |b| b.text_color(c.muted).hover(|s| s.bg(c.hover)))
                .on_click(self::on(pick, i))
                .child(option.clone())
        }))
}

/// 32×18 with a 12 px knob; `enabled: false` is drawn but takes no input.
pub fn switch(id: SharedString, on: bool, enabled: bool, pick: &Pick, c: &Colors) -> Stateful<Div> {
    div()
        .id(id.clone())
        .role(Role::Switch)
        .aria_label(id)
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .w(px(32.))
        .h(px(18.))
        .flex_none()
        .p(px(2.))
        .flex()
        .rounded(px(9.))
        .border_1()
        .when(on, |s| s.justify_end().border_color(c.fg).bg(c.fg))
        .when(!on, |s| s.justify_start().border_color(c.strong))
        .when(enabled, |s| s.on_click(self::on(pick, 0)))
        .child(
            div()
                .size(px(12.))
                .rounded(px(6.))
                .bg(if on { c.win } else { c.muted }),
        )
}

/// "−", the value in JetBrains Mono, "+".
pub fn stepper(
    value: &str,
    smaller: String,
    larger: String,
    minus: String,
    plus: String,
    pick: &Pick,
    c: &Colors,
) -> Div {
    let step = |id: &'static str, label: String, glyph: String, i: usize| {
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(SharedString::from(label))
            .w(px(28.))
            .h(px(26.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(14.))
            .text_color(c.muted)
            .on_click(on(pick, i))
            .child(glyph)
    };
    div()
        .h(px(28.))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .bg(c.panel)
        .child(step("smaller", smaller, minus, 0))
        .child(
            div()
                .w(px(40.))
                .flex()
                .justify_center()
                .font_family(MONO)
                .text_size(px(12.))
                .child(value.to_string()),
        )
        .child(step("larger", larger, plus, 1))
}

/// The swatches of the Tinta and Kanagawa cards, as the board draws them.
fn swatches(card: usize) -> Vec<gpui::Rgba> {
    if card == 0 {
        vec![
            DARK.win,
            DARK.border,
            LIGHT.muted,
            DARK.strong,
            DARK.muted,
            DARK.fg,
        ]
    } else {
        let a = &ANSI_DARK;
        vec![
            a.fg, a.blue, a.violet, a.green, a.yellow, a.pink, a.red, a.cyan,
        ]
    }
}

/// The Colores radio cards, 148×64, the checked one with an `fg` border and a check.
pub fn cards(
    id: SharedString,
    options: &[String],
    selected: usize,
    pick: &Pick,
    c: &Colors,
) -> Stateful<Div> {
    div()
        .id(id.clone())
        .role(Role::RadioGroup)
        .aria_label(id)
        .flex()
        .flex_none()
        .gap(px(8.))
        .children(options.iter().enumerate().map(|(i, option)| {
            let on = i == selected;
            div()
                .id(("card", i))
                .role(Role::RadioButton)
                .aria_label(SharedString::from(option.clone()))
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .w(px(148.))
                .h(px(64.))
                .px(px(12.))
                .py(px(10.))
                .flex()
                .flex_col()
                .justify_between()
                .rounded(px(8.))
                .border_1()
                .border_color(if on { c.fg } else { c.border })
                .bg(c.panel)
                .text_color(if on { c.fg } else { c.muted })
                .on_click(self::on(pick, i))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(option.clone())
                        .when(on, |d| d.child(Icon::Check.view(14.).text_color(c.fg))),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.))
                        .children(swatches(i).into_iter().enumerate().map(|(n, colour)| {
                            div()
                                .size(px(12.))
                                .rounded(px(6.))
                                .bg(colour)
                                // The board rings the black Tinta swatch so it shows on `panel`.
                                .when(i == 0 && n == 0, |s| s.border_1().border_color(DARK.strong))
                        })),
                )
        }))
}

/// An outlined button, 28 px high.
pub fn button(label: String, c: &Colors) -> Stateful<Div> {
    div()
        .id(SharedString::from(label.clone()))
        .role(Role::Button)
        .h(px(28.))
        .px(px(10.))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .text_size(px(12.))
        .text_color(c.fg)
        .child(label)
}
