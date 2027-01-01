//! The card of the context ring (#42, design/canvas/SessionChips.dc.html, "lleno"): how
//! full the conversation is and the way to make room. The agent sends no breakdown, so
//! the card shows the total only.

use aval_desktop_core::conversation::chips::{Level, tokens};
use aval_desktop_core::i18n::{active_locale, t, t_with};
use gpui::{
    AnyElement, Div, FontWeight, Rgba, Role, SharedString, Stateful, div, prelude::*, px, relative,
};

use super::chip_cards::{mono, pop, shell};
use crate::assets::Icon;
use crate::features::composer::ring::ink;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;

pub const WIDTH: f32 = 372.;
const PAD: f32 = 14.;
/// Between the card and the box.
const LIFT: f32 = 8.;

pub struct Context {
    pub used: u64,
    pub size: u64,
    /// 0 to 100.
    pub pct: u32,
    pub level: Level,
}

pub struct On {
    /// None when the agent lists no command for it, or nothing can be sent now.
    pub compact: Option<OnAnswer>,
}

pub fn view(s: &Context, on: On, reduce: bool, c: &'static Colors) -> AnyElement {
    let locale = active_locale();
    let title = t_with("conversation.chips.context", &[("n", &s.pct.to_string())]);
    let total = t_with(
        "conversation.chips.context.of",
        &[
            ("used", &tokens(locale, s.used)),
            ("size", &tokens(locale, s.size)),
        ],
    );
    let head = div()
        .h(px(20.))
        .flex()
        .items_baseline()
        .justify_between()
        .child(strong(title.clone()))
        .child(mono(12., 16.).text_color(c.muted).child(total));
    let bar = track(8., c)
        .mt(px(12.))
        .child(fill(s.pct, 8., ink(s.level, c)));
    let card = shell(title, WIDTH, PAD, c)
        .child(head)
        .child(bar)
        .children(on.compact.map(|send| {
            section(c)
                .items_start()
                .gap(px(6.))
                .child(
                    button("context-compact", "conversation.chips.context.compact")
                        .border_1()
                        .border_color(c.border)
                        .font_weight(FontWeight::MEDIUM)
                        .hover(|d| d.bg(c.hover))
                        .on_click(send)
                        .child(Icon::Shrink.view(14.))
                        .child(t("conversation.chips.context.compact")),
                )
                .child(hint("conversation.chips.context.compact.hint", c))
        }));
    pop(card, LIFT, reduce)
}

fn strong(text: String) -> Div {
    div()
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(SharedString::from(text))
}

fn hint(key: &str, c: &'static Colors) -> Div {
    div().text_color(c.muted).child(t(key))
}

/// A part of the card, under a line from side to side.
fn section(c: &'static Colors) -> Div {
    div()
        .mt(px(12.))
        .mx(px(-PAD))
        .px(px(PAD))
        .pt(px(12.))
        .border_t_1()
        .border_color(c.border)
        .flex()
        .flex_col()
}

fn button(id: &'static str, key: &str) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(t(key)))
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(8.))
        .whitespace_nowrap()
        .cursor_pointer()
}

fn track(height: f32, c: &'static Colors) -> Div {
    div()
        .h(px(height))
        .rounded(px(height / 2.))
        .overflow_hidden()
        .bg(c.sel)
}

fn fill(pct: u32, height: f32, ink: Rgba) -> Div {
    div()
        .h_full()
        .w(relative(pct as f32 / 100.))
        .rounded(px(height / 2.))
        .bg(ink)
}
