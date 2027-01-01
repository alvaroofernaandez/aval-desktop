//! The box: the text, the queue strip, the `/` menu and Enviar or Detener.
//! The attach button (#43), the effort chip and the context ring (#42) are not drawn yet.

use std::time::Duration;

use aval_desktop_core::composer::Composer;
use aval_desktop_core::composer::picker::Kind;
use aval_desktop_core::i18n::t;
use gpui::{
    IntoElement, Role, ScrollHandle, SharedString, TimedTransformation, Transformation, div,
    prelude::*, px,
};

use super::chips::{self, Chips};
use super::{mention_menu, offline_strip, picker_menu, queue_strip, slash_menu};
use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;
use crate::theme::motion::MOTION;

/// What the box needs besides the composer.
pub struct State {
    pub running: bool,
    pub locked: bool,
    /// A paste was refused: say so instead of the hint.
    pub refused: bool,
    pub caret: bool,
    /// Reduced motion: the ring around Detener stays still.
    pub reduce: bool,
    /// The scroll of the `/` and `@` rows.
    pub menu: ScrollHandle,
    pub chips: Chips,
}

pub struct Handlers {
    pub send: OnAnswer,
    pub stop: OnAnswer,
    pub unqueue: OnAnswer,
    pub chips: chips::On,
}

pub fn view(composer: &Composer, s: State, c: &'static Colors, on: Handlers) -> impl IntoElement {
    let text = composer.text();
    let sendable = !text.trim().is_empty() && !s.locked && !composer.offline();
    let menu = composer.menu();
    let rows: Vec<_> = menu.iter().map(|n| (*n, composer.describe(n))).collect();
    let files = composer.mention_menu();
    let marked = !text.is_empty();
    let light = s.chips.light;
    let agents = composer.picker().is_some_and(|p| p.kind == Kind::Agent);
    let caret = || div().w(px(1.)).h(px(18.)).flex_none().bg(c.fg);
    let lines = text.split('\n').collect::<Vec<_>>();
    let last = lines.len() - 1;
    let placeholder = t(match s.locked {
        true => "composer.locked",
        false => "composer.placeholder",
    });
    div()
        .relative()
        .w_full()
        .children(composer.picker().map(|p| {
            div()
                .absolute()
                .bottom_full()
                .mb(px(8.))
                .left(px(40.))
                .child(picker_menu::view(p, light, c))
        }))
        .when(!files.is_empty(), |d| {
            d.child(
                div()
                    .absolute()
                    .bottom_full()
                    .mb(px(8.))
                    .left_0()
                    .child(mention_menu::view(&files, composer.selected(), &s.menu, c)),
            )
        })
        .when(!menu.is_empty(), |d| {
            d.child(
                div()
                    .absolute()
                    .bottom_full()
                    .mb(px(8.))
                    .left_0()
                    .w_full()
                    .child(slash_menu::view(&rows, composer.selected(), &s.menu, c)),
            )
        })
        .child(
            div()
                .w_full()
                .min_h(px(112.))
                .px(px(14.))
                .pt(px(12.))
                .pb(px(10.))
                .flex()
                .flex_col()
                .justify_between()
                .rounded(px(14.))
                .border_1()
                .border_color(match (composer.offline(), marked) {
                    (true, _) => c.fail,
                    (_, true) => c.strong,
                    _ => c.border,
                })
                .bg(c.raised)
                .text_color(c.fg)
                .text_size(px(14.))
                .when(s.locked, |d| d.opacity(0.55))
                .child(
                    div()
                        .id("composer")
                        .role(Role::TextInput)
                        .min_h(px(44.))
                        .max_h(px(176.))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .when(composer.offline(), |d| d.child(offline_strip::view(c)))
                        .when(!composer.queue().is_empty(), |d| {
                            d.child(queue_strip::view(composer.queue().len(), c, on.unqueue))
                        })
                        .when(text.is_empty(), |d| {
                            d.child(
                                div()
                                    .h(px(22.))
                                    .flex()
                                    .items_center()
                                    .child(caret_if(s.caret && !s.locked, caret()))
                                    .text_color(c.muted)
                                    .child(placeholder),
                            )
                        })
                        .children((!text.is_empty()).then(|| {
                            div()
                                .flex()
                                .flex_col()
                                .children(lines.iter().enumerate().map(|(i, l)| {
                                    div()
                                        .min_h(px(22.))
                                        .line_height(px(22.))
                                        .flex()
                                        .items_center()
                                        .child(SharedString::from(l.to_string()))
                                        .when(i == last && s.caret, |d| d.child(caret()))
                                }))
                        })),
                )
                .child(
                    div()
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .text_size(px(12.))
                        .child(chips::view(
                            &s.chips,
                            agents,
                            c,
                            on.chips.agent,
                            on.chips.mode,
                        ))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .when(s.refused, |d| {
                                    d.child(div().text_color(c.warn).child(t("composer.too_long")))
                                })
                                .when(s.running && !s.refused, |d| {
                                    d.child(
                                        div().text_color(c.muted).child(t("composer.hint.stop")),
                                    )
                                })
                                .child(chips::usage(&s.chips, c, on.chips.context))
                                .child(match s.running {
                                    true => stop(s.reduce, c, on.stop).into_any_element(),
                                    false => send(sendable, c, on.send).into_any_element(),
                                }),
                        ),
                ),
        )
}

fn caret_if(show: bool, caret: gpui::Div) -> gpui::Div {
    div().when(show, |d| d.child(caret))
}

fn round() -> gpui::Div {
    div()
        .size(px(32.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
}

fn send(on: bool, c: &'static Colors, press: OnAnswer) -> impl IntoElement {
    let b = round()
        .id("send")
        .role(Role::Button)
        .aria_label(SharedString::from(t("composer.send")));
    match on {
        true => b
            .bg(c.fg)
            .on_click(press)
            .child(Icon::ArrowUp.view(16.).text_color(c.win)),
        false => b
            .bg(c.sel)
            .child(Icon::ArrowUp.view(16.).text_color(c.muted)),
    }
}

fn stop(reduce: bool, c: &'static Colors, press: OnAnswer) -> impl IntoElement {
    let ring = Icon::Orbit
        .view(36.)
        .absolute()
        .top(px(-2.))
        .left(px(-2.))
        .text_color(c.fg);
    let ring = match reduce {
        true => ring,
        false => ring.with_timed_transformation(TimedTransformation::rotation(
            Duration::from_millis(MOTION.orbit.ms),
            Transformation::default(),
        )),
    };
    let button = round()
        .id("stop")
        .role(Role::Button)
        .aria_label(SharedString::from(t("composer.stop")))
        .bg(c.fail)
        .on_click(press)
        .child(div().size(px(10.)).rounded(px(2.)).bg(gpui::white()));
    div().relative().flex_none().child(button).child(ring)
}
