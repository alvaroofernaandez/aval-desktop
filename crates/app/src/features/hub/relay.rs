//! Relay (#49) as HubRelay draws it. Estado here; the thresholds, levels and tiers and the
//! history are the next cards.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_relay::{self as model, Relay, State, fill_pct, percent};
use aval_desktop_core::i18n::{active_locale, t, t_with};
use gpui::{Context, Div, FontWeight, Role, SharedString, div, prelude::*, px, relative};

use super::reads;
use super::shell::HubView;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

fn tr(key: &str) -> String {
    t(&format!("hub.relay.{key}"))
}

fn tr_with(key: &str, values: &[(&str, &str)]) -> String {
    t_with(&format!("hub.relay.{key}"), values)
}

impl HubView {
    /// Reads `relay.status` and `relay.log` in the background; the page shows a placeholder meanwhile.
    pub fn read_relay(&mut self, cx: &mut Context<Self>) {
        self.relay = Load::Loading;
        let reads = self.reads.clone();
        let task = cx.background_spawn(async move { reads::relay(&reads) });
        cx.spawn(async move |this, cx| {
            let relay = task.await;
            let _ = this.update(cx, |view, cx| {
                view.relay = relay;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn relay_page(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        match &self.relay {
            Load::Loading => div().text_color(c.muted).child("…"),
            Load::Failed(why) => self.relay_failed(why, c, cx),
            Load::Unsupported => div().text_color(c.muted).child(t("hub.needs_newer")),
            Load::Ready(relay) => self.relay_ready(relay, c),
        }
    }

    fn relay_failed(&self, why: &str, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_color(c.fail).child(t("hub.read_failed")))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(why.to_string()),
            )
            .child(
                div()
                    .id("hub-retry-relay")
                    .role(Role::Button)
                    .aria_label(SharedString::from(t("hub.retry")))
                    .h(px(28.))
                    .w(px(96.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.border)
                    .hover(|s| s.bg(c.hover))
                    .on_click(cx.listener(|this, _, _, cx| this.read_relay(cx)))
                    .child(t("hub.retry")),
            )
    }

    fn relay_ready(&self, relay: &Relay, c: &'static Colors) -> Div {
        div()
            .w(px(452.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(state_card(relay, c))
    }
}

fn card(title: String, sub: Option<String>, c: &'static Colors) -> Div {
    let head = div()
        .h(px(24.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(sub.map(|s| div().text_size(px(11.)).text_color(c.muted).child(s)));
    div()
        .px(px(16.))
        .py(px(12.))
        .flex()
        .flex_col()
        .rounded(px(10.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(head)
}

fn field(label: String, value: impl IntoElement, mono: bool, c: &'static Colors) -> Div {
    let value = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .text_size(px(12.))
        .when(mono, |d| d.font_family(MONO))
        .child(value);
    div()
        .h(px(22.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .w(px(72.))
                .flex_none()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(label),
        )
        .child(value)
}

fn chip(state: State, c: &'static Colors) -> Div {
    let (key, color, bg) = match state {
        State::Active => ("state.active", c.ok, c.ok_bg),
        State::Paused => ("state.paused", c.warn, c.warn_bg),
        State::Disabled => ("state.disabled", c.muted, c.sel),
    };
    div()
        .h(px(18.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .text_size(px(11.))
        .text_color(color)
        .bg(bg)
        .child(tr(key))
}

/// A bar of how full the conversation was.
fn fill_bar(label: String, pct: Option<u32>, tone: gpui::Rgba, c: &'static Colors) -> Div {
    let text = pct.map_or_else(
        || "—".to_string(),
        |p| percent(active_locale(), f64::from(p)),
    );
    div()
        .h(px(16.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .w(px(52.))
                .flex_none()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .h(px(8.))
                .rounded(px(4.))
                .bg(c.sel)
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(relative(f32::from(pct.unwrap_or(0) as u16) / 100.))
                        .bg(tone),
                ),
        )
        .child(
            div()
                .w(px(40.))
                .flex_none()
                .text_size(px(12.))
                .text_right()
                .child(text),
        )
}

fn state_card(relay: &Relay, c: &'static Colors) -> Div {
    let st = &relay.status;
    let locale = active_locale();
    let home = std::env::var("HOME").unwrap_or_default();
    let mut card = card(tr("state"), None, c);
    card = card.child(
        div()
            .h(px(24.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(chip(model::state(st), c)),
    );
    if model::state(st) == State::Disabled {
        card = card.child(div().text_color(c.muted).child(tr("disabled")));
    }
    let today = model::today(&relay.log, unix_now());
    let count = today.to_string();
    let times = match today {
        1 => tr_with("today.count.one", &[("count", &count)]),
        _ => tr_with("today.count", &[("count", &count)]),
    };
    let reads = match st.source.as_str() {
        "exact" => tr("reads.exact"),
        other => other.to_string(),
    };
    let project = st.repo.as_deref().map(|r| model::tilde(r, &home));
    card = card.child(
        div()
            .mt(px(8.))
            .flex()
            .flex_col()
            .child(field(
                tr("agent"),
                model::runtime_name(&st.runtime),
                false,
                c,
            ))
            .child(field(tr("reads"), reads, false, c))
            .child(field(tr("today"), times, false, c))
            .child(field(tr("errors"), percent(locale, st.err_pct), false, c))
            .children(project.map(|p| field(tr("project"), p, true, c))),
    );
    if let Some(last) = &st.last {
        card = card.child(
            div()
                .mt(px(8.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .child(tr("last")),
                )
                .child(fill_bar(
                    tr("before"),
                    fill_pct(last.tokens_before, st.window),
                    c.warn,
                    c,
                ))
                .child(fill_bar(
                    tr("after"),
                    fill_pct(last.tokens_after, st.window),
                    c.ok,
                    c,
                )),
        );
    }
    card.child(
        div()
            .mt(px(8.))
            .pt(px(8.))
            .border_t_1()
            .border_color(c.border)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(note_switch(c))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(tr("note.lede")),
            ),
    )
}

/// The handoff note's switch: off, and inert since neither core nor the CLI has a method for it.
fn note_switch(c: &'static Colors) -> Div {
    let label = tr("note");
    div()
        .h(px(20.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_1()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .child(label.clone()),
        )
        .child(
            div()
                .id("hub-relay-note")
                .role(Role::Switch)
                .aria_label(SharedString::from(label))
                .w(px(32.))
                .h(px(18.))
                .p(px(2.))
                .flex()
                .rounded(px(9.))
                .border_1()
                .border_color(c.strong)
                .child(div().size(px(12.)).rounded(px(6.)).bg(c.strong)),
        )
}
