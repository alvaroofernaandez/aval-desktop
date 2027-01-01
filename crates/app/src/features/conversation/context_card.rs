//! The card of the context ring (#42, design/canvas/SessionChips.dc.html, "lleno"): how
//! full the conversation is, the way to make room and what relay does about it. The
//! agent sends no breakdown, so the card shows the total only.

use aval_desktop_core::conversation::chips::{Level, tokens};
use aval_desktop_core::hub_relay::{RELAY_AT, State, WARN_AT};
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
    /// Of this folder; none until core says.
    pub relay: Option<State>,
}

pub struct On {
    /// None when the agent lists no command for it, or nothing can be sent now.
    pub compact: Option<OnAnswer>,
    pub relay: OnAnswer,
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
    let card = shell(title.clone(), WIDTH, PAD, c)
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
        }))
        .children(s.relay.map(|state| relay(s, state, &title, on.relay, c)));
    pop(card, LIFT, reduce)
}

/// Relay's own part: its state, and its thresholds while it acts.
fn relay(
    s: &Context,
    state: State,
    title: &str,
    open: OnAnswer,
    c: &'static Colors,
) -> impl IntoElement {
    let (word, color) = match state {
        State::Active => ("conversation.chips.relay.active", c.ok),
        State::Paused => ("conversation.chips.relay.paused", c.warn),
        State::Disabled => ("conversation.chips.relay.disabled", c.muted),
    };
    let (from, always) = (WARN_AT.to_string(), RELAY_AT.to_string());
    let when = match s.level {
        Level::Full => t("conversation.chips.relay.now"),
        _ => t_with(
            "conversation.chips.relay.when",
            &[("from", &from), ("always", &always)],
        ),
    };
    section(c)
        .child(
            div()
                .h(px(20.))
                .flex()
                .items_center()
                .justify_between()
                .child(strong(t("hub.page.relay")))
                .child(div().text_color(color).child(t(word))),
        )
        .child(hint("conversation.chips.relay.hint", c).mt(px(2.)))
        .when(state == State::Active, |d| {
            d.child(
                div()
                    .mt(px(2.))
                    .text_color(c.muted)
                    .child(SharedString::from(when.clone())),
            )
            .child(
                div()
                    .id("context-relay-bar")
                    .role(Role::Meter)
                    .aria_label(SharedString::from(format!("{title}. {when}")))
                    .relative()
                    .mt(px(10.))
                    .h(px(26.))
                    .child(
                        track(6., c)
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(3.))
                            .child(fill(s.pct, 6., c.fg)),
                    )
                    .child(mark(WARN_AT, c.warn))
                    .child(mark(RELAY_AT, c.fail))
                    .child(
                        label("conversation.chips.relay.from", &from, c)
                            .right(relative(1. - share(WARN_AT)))
                            .mr(px(4.)),
                    )
                    .child(
                        label("conversation.chips.relay.always", &always, c)
                            .left(relative(share(RELAY_AT)))
                            .ml(px(6.)),
                    ),
            )
        })
        .child(
            div().mt(px(12.)).h(px(32.)).flex().items_center().child(
                button("context-relay", "settings.title")
                    // Its text lines up with the card's.
                    .ml(px(-10.))
                    .text_color(c.muted)
                    .hover(|d| d.bg(c.hover))
                    .on_click(open)
                    .child(t("settings.title")),
            ),
        )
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

fn share(pct: u8) -> f32 {
    f32::from(pct) / 100.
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

fn mark(at: u8, ink: Rgba) -> Div {
    div()
        .absolute()
        .top_0()
        .left(relative(share(at)))
        .w(px(2.))
        .h(px(12.))
        .bg(ink)
}

fn label(key: &str, n: &str, c: &'static Colors) -> Div {
    mono(11., 14.)
        .absolute()
        .top(px(12.))
        .whitespace_nowrap()
        .text_color(c.muted)
        .child(t_with(key, &[("n", n)]))
}
