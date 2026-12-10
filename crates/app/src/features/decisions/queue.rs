//! The decision queue: the 380 px panel the title-bar pill opens, oldest first
//! (DecisionQueue board).

use aval_desktop_core::decisions::Decision;
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Theme;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    Render, Role, SharedString, Window, div, prelude::*, px,
};

use crate::features::keys::kbd;
use crate::theme::colors::Colors;
use crate::theme::led::{LedSize, LedState, led};
use crate::theme::palette;

/// The board's panel width in px.
pub const WIDTH: f32 = 380.;
/// Where the board hangs the panel: 40 px from the top and 156 px from the
/// right edge of its 1280 px window (the pill's end of the title bar).
pub const ANCHOR_TOP: f32 = 40.;
pub const ANCHOR_RIGHT: f32 = 156.;
const HEAD: f32 = 40.;
const ROW: f32 = 56.;
const FOOT: f32 = 36.;
/// The age column's width.
const AGE: f32 = 72.;

pub enum QueueEvent {
    /// The row of this pane was picked.
    Pick(String),
    Dismissed,
}

pub struct QueueView {
    items: Vec<Decision>,
    /// Seconds on the caller's clock, for the ages.
    now: u64,
    /// The key that jumps to the next decision, as key caps (`⌘J`).
    binding: String,
    selected: usize,
    theme: Theme,
    focus: FocusHandle,
}

impl EventEmitter<QueueEvent> for QueueView {}

impl Focusable for QueueView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl QueueView {
    pub fn new(
        items: Vec<Decision>,
        now: u64,
        binding: String,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        QueueView {
            items,
            now,
            binding,
            selected: 0,
            theme,
            focus: cx.focus_handle(),
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let last = self.items.len().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "escape" => cx.emit(QueueEvent::Dismissed),
            "down" => self.selected = (self.selected + 1).min(last),
            "up" => self.selected = self.selected.saturating_sub(1),
            "enter" => {
                if let Some(d) = self.items.get(self.selected) {
                    cx.emit(QueueEvent::Pick(d.pane.clone()));
                }
            }
            _ => return,
        }
        cx.notify();
    }
}

impl Render for QueueView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let reduce = cx.reduce_motion();
        let n = self.items.len().to_string();
        let rows = self.items.iter().enumerate().map(|(i, d)| {
            let pane = d.pane.clone();
            row(d, self.now, i == self.selected, reduce, c)
                .id(("decision", i))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(QueueEvent::Pick(pane.clone()))))
        });
        div()
            .id("decisions")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .role(Role::Dialog)
            .aria_label(SharedString::from(t("decisions.title")))
            .w(px(WIDTH))
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .text_color(c.fg)
            .font_family("Inter")
            .child(
                div()
                    .h(px(HEAD))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("decisions.title")),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .font_family("JetBrains Mono")
                            .text_size(px(12.))
                            .text_color(c.warn)
                            .child(t_with("decisions.count", &[("n", &n)])),
                    ),
            )
            .children(rows)
            .child(
                div()
                    .h(px(FOOT))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .border_t_1()
                    .border_color(c.border)
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(c.muted)
                    .child(kbd(self.binding.clone(), false, c))
                    .child(t("decisions.next")),
            )
    }
}

/// One decision: the LED, who waits and for what, and for how long.
fn row(d: &Decision, now: u64, selected: bool, reduce: bool, c: &'static Colors) -> gpui::Div {
    let heading = match d.kind_label() {
        Some(kind) => (d.agent.clone(), Some(kind)),
        // Without aval#412 the agent has no kind: "<agent> te espera".
        None => (d.title(), None),
    };
    div()
        .w_full()
        .h(px(ROW))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_t_1()
        .border_color(c.border)
        .when(selected, |r| r.bg(c.hover))
        .child(led(LedState::Waiting, LedSize::Sm, c, reduce))
        .child(
            div()
                .relative()
                .top(px(1.))
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(heading.0),
                        )
                        .children(heading.1.map(|kind| {
                            div()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(c.muted)
                                .child(kind)
                        })),
                )
                .children(d.detail().map(|msg| {
                    div()
                        .overflow_hidden()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(c.muted)
                        .child(msg)
                })),
        )
        .child(
            div()
                .w(px(AGE))
                .flex_none()
                .flex()
                .justify_end()
                .font_family("JetBrains Mono")
                .text_size(px(12.))
                .line_height(px(16.))
                .child(d.age(now)),
        )
}
