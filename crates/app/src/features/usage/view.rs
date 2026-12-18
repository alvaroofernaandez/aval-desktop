//! The overlay: a card over the scrim; Esc closes it. It reads when it opens,
//! on "Reintentar", and every 30 s while it stays open; never in the background.

use std::time::{Duration, Instant};

use aval_desktop_core::i18n::t;
use aval_desktop_core::settings::Theme;
use aval_desktop_core::usage::{Billing, POLL_MS, ProviderView, View};
use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::source::Fetch;
use super::state::{Model, Shown};
use crate::features::keys::kbd;
use crate::features::scrim::scrim;
use crate::theme::colors::Colors;
use crate::theme::palette;

pub const WIDTH: f32 = 760.;
const TOP: f32 = 70.;

pub enum UsageEvent {
    Dismissed,
}

pub struct UsageView {
    model: Model,
    fetch: Fetch,
    theme: Theme,
    focus: FocusHandle,
    opened: Instant,
}

impl EventEmitter<UsageEvent> for UsageView {}

impl Focusable for UsageView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl UsageView {
    pub fn new(fetch: Fetch, theme: Theme, cx: &mut Context<Self>) -> Self {
        let mut view = UsageView {
            model: Model::default(),
            fetch,
            theme,
            focus: cx.focus_handle(),
            opened: Instant::now(),
        };
        view.refresh(cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(POLL_MS))
                    .await;
                // The overlay closed: the view is gone and the loop ends.
                let alive = this.update(cx, |view, cx| {
                    if view.model.due(view.now()) {
                        view.refresh(cx);
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        view
    }

    fn now(&self) -> u64 {
        self.opened.elapsed().as_millis() as u64
    }

    /// One read off the UI thread; the answer lands in the model.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.model.begin(self.now());
        let fetch = self.fetch.clone();
        let task = cx.background_spawn(async move { fetch() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            if let Err(err) = &result {
                tracing::warn!("usage not read: {err}");
            }
            let _ = this.update(cx, |view, cx| {
                view.model.finish(result);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn shown(&self) -> Shown {
        self.model.shown()
    }
}

impl Render for UsageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let focus = self.focus.clone();
        let shown = self.model.shown();
        let billing = self.model.billing();
        scrim(&focus)
            .flex()
            .justify_center()
            .pt(px(TOP))
            .bg(c.scrim)
            .child(
                div()
                    .id("usage")
                    .occlude()
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| {
                        if ev.keystroke.key == "escape" {
                            cx.emit(UsageEvent::Dismissed);
                        }
                    }))
                    .role(Role::Dialog)
                    .aria_label(SharedString::from(t("usage.title")))
                    .w(px(WIDTH))
                    .max_h(px(680.))
                    .flex()
                    .flex_col()
                    .rounded(px(16.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.raised)
                    .text_size(px(13.))
                    .text_color(c.fg)
                    .overflow_hidden()
                    .child(header(billing, c))
                    .child(
                        div()
                            .id("usage-body")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(16.))
                            .children(body(shown, billing, c, cx)),
                    ),
            )
    }
}

fn header(billing: Option<Billing>, c: &'static Colors) -> impl IntoElement {
    let mode = |label: &'static str, on: bool| {
        div()
            .h(px(22.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .text_size(px(12.))
            .when(on, |d| d.bg(c.sel).text_color(c.fg))
            .when(!on, |d| d.text_color(c.muted))
            .child(t(label))
    };
    div()
        .h(px(52.))
        .flex_none()
        .px(px(20.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_b_1()
        .border_color(c.border)
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::MEDIUM)
                .child(t("usage.title")),
        )
        .child(div().text_color(c.muted).child(t("usage.range")))
        .child(div().flex_1())
        .child(div().text_color(c.muted).child(t("usage.billing")))
        // Read only: aval's own `usage.billing` decides, the app never writes it.
        .child(
            div()
                .flex()
                .p(px(2.))
                .gap(px(2.))
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .child(mode(
                    "usage.billing.subscription",
                    billing == Some(Billing::Subscription),
                ))
                .child(mode("usage.billing.api", billing == Some(Billing::Api))),
        )
        .child(kbd(t("keys.glyph.esc"), false, c))
}

fn body(
    shown: Shown,
    billing: Option<Billing>,
    c: &'static Colors,
    cx: &mut Context<UsageView>,
) -> Vec<AnyElement> {
    let note = |key: &str| div().text_color(c.muted).child(t(key)).into_any_element();
    match shown {
        Shown::Loading => vec![note("usage.loading")],
        Shown::Empty => vec![note("usage.empty")],
        Shown::Ready(view) => ready(&view, billing, c),
        Shown::Failed(last) => {
            let mut out = vec![failure(c, cx)];
            out.extend(
                last.map(|view| ready(&view, billing, c))
                    .unwrap_or_default(),
            );
            out
        }
    }
}

fn failure(c: &'static Colors, cx: &mut Context<UsageView>) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(12.))
        .rounded(px(8.))
        .bg(c.fail_bg)
        .text_color(c.fail)
        .child(div().flex_1().child(t("usage.error")))
        .child(
            div()
                .id("usage-retry")
                .role(Role::Button)
                .px(px(10.))
                .h(px(28.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.fail)
                .cursor_pointer()
                .on_click(cx.listener(|view, _, _, cx| view.refresh(cx)))
                .child(t("usage.retry")),
        )
        .into_any_element()
}

fn ready(view: &View, billing: Option<Billing>, c: &'static Colors) -> Vec<AnyElement> {
    let api = billing == Some(Billing::Api);
    let (today, week, footer) = if api {
        ("usage.today.spend", "usage.week.spend", "usage.footer.api")
    } else {
        (
            "usage.today.tokens",
            "usage.week.tokens",
            "usage.footer.subscription",
        )
    };
    let mut out = vec![
        div()
            .flex()
            .gap(px(16.))
            .child(tile(today, &view.today, c))
            .child(tile(week, &view.week, c))
            .into_any_element(),
        section("usage.limits", c)
            .children(view.providers.iter().map(|p| provider_row(p, c)))
            .children(
                view.block
                    .as_ref()
                    .map(|line| div().pt(px(8.)).text_color(c.muted).child(line.clone())),
            )
            .into_any_element(),
    ];
    if api && !view.per_day.is_empty() {
        out.push(
            section("usage.per_day", c)
                .children(view.per_day.iter().map(|(day, value)| {
                    div()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .child(div().flex_1().text_color(c.muted).child(day.clone()))
                        .child(value.clone())
                }))
                .into_any_element(),
        );
    }
    out.push(
        div()
            .text_color(c.muted)
            .child(t(footer))
            .into_any_element(),
    );
    out
}

fn section(title: &str, c: &'static Colors) -> gpui::Div {
    div().flex().flex_col().child(
        div()
            .h(px(28.))
            .flex()
            .items_center()
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.muted)
            .child(t(title)),
    )
}

fn tile(label: &str, value: &str, c: &'static Colors) -> impl IntoElement {
    div()
        .flex_1()
        .p(px(12.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .child(div().text_color(c.muted).child(t(label)))
        .child(div().text_size(px(20.)).child(value.to_string()))
}

fn provider_row(p: &ProviderView, c: &'static Colors) -> impl IntoElement {
    div()
        .h(px(40.))
        .flex()
        .items_center()
        .gap(px(12.))
        .child(div().w(px(96.)).child(p.name.clone()))
        .child(div().w(px(96.)).child(p.used.clone()))
        .child(div().w(px(110.)).child(p.limit.clone()))
        .child(div().flex_1().text_color(c.muted).child(p.source.clone()))
}
