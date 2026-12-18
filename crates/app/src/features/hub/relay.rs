//! Relay (#49) as HubRelay draws it: Estado, Cuándo actúa and Si algo falla on the left,
//! the tiers and the history on the right. Read-only here; the writes are `relay_write.rs`.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_relay::{
    self as model, Entry, MARKS, Relay, State, Status, Tone, fill_pct, level_of, percent,
    tier_index,
};
use aval_desktop_core::i18n::{active_locale, t, t_with};
use gpui::{
    AnyElement, Context, Div, FontWeight, Role, SharedString, Stateful, Toggled, div, prelude::*,
    px, relative,
};

use super::reads;
use super::runner::Job;
use super::shell::HubView;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";
/// The rows of the history the board draws.
const SHOWN: usize = 6;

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

    /// Pausar, Reanudar or Activar: runs the CLI write, then reads the status again.
    pub fn relay_write(&mut self, cx: &mut Context<Self>) {
        let Load::Ready(relay) = &self.relay else {
            return;
        };
        let write = model::next_write(model::state(&relay.status));
        let mut job = Job::plain(model::write_args(write));
        if let Some(folder) = &self.folder {
            job = job.cwd(folder);
        }
        self.relay_error = None;
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move { runner(&job) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| match out.ok() {
                true => view.read_relay(cx),
                false => {
                    view.relay_error = Some(out.output());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The handoff note's switch: asks core for the opposite, then reads the status again.
    pub fn relay_note_toggle(&mut self, cx: &mut Context<Self>) {
        let Load::Ready(relay) = &self.relay else {
            return;
        };
        let Some(note) = relay.status.note else {
            return;
        };
        self.relay_error = None;
        let write = self.reads.relay_note.clone();
        let task = cx.background_spawn(async move { write(!note) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| match out {
                Ok(()) => view.read_relay(cx),
                Err(why) => {
                    view.relay_error = Some(why);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The Estado header's control: Pausar is a switch (on while paused); a disabled relay
    /// offers Activar instead.
    fn relay_write_control(
        &self,
        relay: &Relay,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let write = model::next_write(model::state(&relay.status));
        let on_click = cx.listener(|this, _, _, cx| this.relay_write(cx));
        if write == model::Write::Enable {
            let label = tr("enable");
            return div().child(
                div()
                    .id("hub-relay-write")
                    .role(Role::Button)
                    .aria_label(SharedString::from(label.clone()))
                    .h(px(22.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
                    .text_size(px(12.))
                    .hover(|s| s.bg(c.hover))
                    .on_click(on_click)
                    .child(label),
            );
        }
        let label = tr("pause");
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.))
            .text_color(c.muted)
            .child(label.clone())
            .child(
                switch("hub-relay-write", label, write == model::Write::Resume, c)
                    .on_click(on_click),
            )
    }

    pub(super) fn relay_page(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        match &self.relay {
            Load::Loading => div().text_color(c.muted).child("…"),
            Load::Failed(why) => self.relay_failed(why, c, cx),
            Load::Unsupported => div().text_color(c.muted).child(t("hub.needs_newer")),
            Load::Ready(relay) => self.relay_ready(relay, c, cx),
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

    fn relay_ready(&self, relay: &Relay, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let history = model::history(&relay.log);
        let last_level = relay.status.last.as_ref().and_then(|l| level_of(&l.action));
        let left = div()
            .w(px(452.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(state_card(
                relay,
                self.relay_write_control(relay, c, cx),
                self.relay_note_switch(relay, c, cx),
                self.relay_error.as_deref(),
                c,
            ))
            .child(thresholds_card(c))
            .child(levels_card(last_level, c));
        let mut right = div()
            .w(px(452.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(tiers_card(&relay.status, c));
        if !history.is_empty() {
            right = right.child(history_card(&history, relay.status.window, c));
        }
        div().flex().gap(px(12.)).child(left).child(right)
    }
}

fn card(title: String, sub: Option<String>, c: &'static Colors) -> Div {
    let sub = sub.map(|s| div().text_size(px(11.)).text_color(c.muted).child(s));
    card_with(title, sub, c)
}

/// A card whose head ends with `trailing`: a sub-title, or the Estado chip and switch.
fn card_with(
    title: String,
    trailing: impl IntoIterator<Item = impl IntoElement>,
    c: &'static Colors,
) -> Div {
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
        .children(trailing);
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

fn state_card(
    relay: &Relay,
    write: Div,
    note: Div,
    error: Option<&str>,
    c: &'static Colors,
) -> Div {
    let st = &relay.status;
    let locale = active_locale();
    let home = std::env::var("HOME").unwrap_or_default();
    // The board draws the badge and Pausar inline in the header, after the title.
    let mut card = card_with(
        tr("state"),
        [
            chip(model::state(st), c).into_any_element(),
            write.into_any_element(),
        ],
        c,
    );
    if let Some(why) = error {
        card = card.child(
            div()
                .text_size(px(12.))
                .text_color(c.fail)
                .child(format!("{} {why}", tr("write_failed"))),
        );
    }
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
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(field(
                                tr("agent"),
                                model::runtime_name(&st.runtime),
                                false,
                                c,
                            ))
                            .child(field(tr("reads"), reads, false, c)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(field(tr("today"), times, false, c))
                            .child(field(tr("errors"), percent(locale, st.err_pct), false, c)),
                    ),
            )
            // The board gives the path a row of its own: it does not fit half the card.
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
                    c.fg,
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
            .child(note)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(tr("note.lede")),
            ),
    )
}

/// A 32x18 switch as the board draws it: filled with the text colour when on.
fn switch(id: &'static str, label: String, on: bool, c: &'static Colors) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Switch)
        .aria_label(SharedString::from(label))
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .w(px(32.))
        .h(px(18.))
        .flex_none()
        .p(px(2.))
        .flex()
        .rounded(px(9.))
        .border_1()
        .when(on, |d| d.justify_end().border_color(c.fg).bg(c.fg))
        .when(!on, |d| d.justify_start().border_color(c.strong))
        .child(
            div()
                .size(px(12.))
                .rounded(px(6.))
                .bg(if on { c.panel } else { c.muted }),
        )
}

impl HubView {
    /// The handoff note's switch; a core that cannot switch it shows it off, disabled, and says why.
    fn relay_note_switch(&self, relay: &Relay, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let label = tr("note");
        let note = relay.status.note;
        let mut track = switch("hub-relay-note", label.clone(), note == Some(true), c);
        track = match note {
            Some(_) => track
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| this.relay_note_toggle(cx))),
            None => track.opacity(0.5).cursor_not_allowed(),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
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
                            .child(label),
                    )
                    .child(track),
            )
            .children(note.is_none().then(|| {
                div()
                    .text_size(px(12.))
                    .text_color(c.warn)
                    .child(tr("note.old"))
            }))
    }
}

fn thresholds_card(c: &'static Colors) -> Div {
    let tone = |tone| match tone {
        Tone::Ok => c.ok,
        Tone::Warn => c.warn,
        Tone::Fail => c.fail,
    };
    let frac = |at: u8| relative(f32::from(at) / 100.);
    let ticks = MARKS.iter().map(|m| {
        div()
            .absolute()
            .left(frac(m.at))
            .top(px(11.))
            .w(px(2.))
            .h(px(16.))
            .ml(px(-1.))
            .rounded(px(1.))
            .bg(tone(m.tone))
    });
    // The two warnings sit above the bar, the rest below it.
    let labels = MARKS.iter().map(|m| {
        let above = matches!(m.at, 50 | 80);
        div()
            .absolute()
            .left(frac(m.at))
            .top(px(if above { 0. } else { 28. }))
            .text_size(px(11.))
            .text_color(c.muted)
            .whitespace_nowrap()
            .child(t(m.key))
    });
    let bar = div()
        .relative()
        .mt(px(8.))
        .h(px(44.))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(14.))
                .w_full()
                .h(px(10.))
                .rounded(px(5.))
                .bg(c.sel)
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .left(frac(50))
                        .w(frac(30))
                        .h(px(10.))
                        .bg(c.warn_bg),
                )
                .child(
                    div()
                        .absolute()
                        .left(frac(80))
                        .w(frac(20))
                        .h(px(10.))
                        .bg(c.fail_bg),
                ),
        )
        .children(ticks)
        .children(labels);
    card(tr("when"), Some(tr("when.sub")), c).child(bar)
}

fn levels_card(current: Option<u8>, c: &'static Colors) -> Div {
    let rows = (0..=4u8).map(|n| {
        let on = current == Some(n);
        div()
            .h(px(24.))
            .mx(px(-8.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(6.))
            .when(on, |d| d.bg(c.sel))
            .child(
                div()
                    .w(px(52.))
                    .flex_none()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr_with("level", &[("n", &n.to_string())])),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(12.))
                    .when(!on, |d| d.text_color(c.muted))
                    .child(tr(&format!("level.{n}"))),
            )
            .child(
                div()
                    .w(px(120.))
                    .flex_none()
                    .text_right()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(tr(&format!("why.{n}"))),
            )
    });
    card(tr("fails"), Some(tr("fails.sub")), c).children(rows)
}

fn tiers_card(st: &Status, c: &'static Colors) -> Div {
    let now = tier_index(&st.tier);
    let rows = (0..=4u8).map(|n| {
        let on = now == Some(n);
        div()
            .h(px(28.))
            .mx(px(-8.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(6.))
            .when(on, |d| d.bg(c.sel))
            .child(
                div()
                    .size(px(20.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(c.border)
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(n.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(12.))
                    .when(!on, |d| d.text_color(c.muted))
                    .child(tr(&format!("tier.{n}"))),
            )
            .children(on.then(|| {
                div()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(tr("tier.now"))
            }))
    });
    card(tr("tiers"), Some(tr("tiers.sub")), c).children(rows)
}

fn history_card(history: &[Entry], window: u64, c: &'static Colors) -> Div {
    let locale = active_locale();
    let sub = tr_with(
        "history.sub",
        &[
            ("shown", &history.len().min(SHOWN).to_string()),
            ("total", &history.len().to_string()),
        ],
    );
    let cols = div()
        .h(px(20.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(11.))
        .text_color(c.muted)
        .child(div().w(px(40.)).flex_none().child(tr("col.time")))
        .child(div().flex_1().child(tr("col.reason")))
        .child(
            div()
                .w(px(44.))
                .flex_none()
                .text_right()
                .child(tr("col.took")),
        )
        .child(
            div()
                .w(px(104.))
                .flex_none()
                .text_right()
                .child(tr("col.size")),
        )
        .child(
            div()
                .w(px(36.))
                .flex_none()
                .text_right()
                .child(tr("col.level")),
        );
    let pct = |tokens| {
        fill_pct(tokens, window).map_or_else(|| "—".to_string(), |p| percent(locale, f64::from(p)))
    };
    let rows = history.iter().take(SHOWN).map(|e| {
        let reason = model::reason_key(&e.trigger).map(t).unwrap_or_default();
        let took = e
            .relay_ms
            .map(|ms| model::took(locale, ms))
            .unwrap_or_default();
        let level = level_of(&e.action).map_or_else(|| "—".to_string(), |n| n.to_string());
        let line = div()
            .h(px(34.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .w(px(40.))
                    .flex_none()
                    .font_family(MONO)
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(model::clock(&e.at).unwrap_or_default()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_size(px(12.))
                    .child(reason),
            )
            .child(
                div()
                    .w(px(44.))
                    .flex_none()
                    .text_right()
                    .text_size(px(12.))
                    .child(took),
            )
            .child(
                div()
                    .w(px(104.))
                    .flex_none()
                    .text_right()
                    .text_size(px(12.))
                    .child(format!(
                        "{} → {}",
                        pct(e.tokens_before),
                        pct(e.tokens_after)
                    )),
            )
            .child(
                div()
                    .w(px(36.))
                    .flex_none()
                    .text_right()
                    .text_size(px(12.))
                    .child(level),
            );
        div()
            .border_t_1()
            .border_color(c.border)
            .child(line)
            .children(
                e.quality
                    .map(|(rereads, repeats)| after_line(rereads, repeats, c)),
            )
    });
    card(tr("history"), Some(sub), c).child(cols).children(rows)
}

fn after_line(rereads: u32, repeats: u32, c: &'static Colors) -> AnyElement {
    let n = |count: u32| count.to_string();
    let pick = |zero: &str, one: &str, many: &str, count: u32| match count {
        0 => tr(zero),
        1 => tr(one),
        _ => tr_with(many, &[("count", &n(count))]),
    };
    let text = tr_with(
        "after.line",
        &[
            (
                "rereads",
                &pick("reread.0", "reread.1", "reread.n", rereads),
            ),
            (
                "repeats",
                &pick("repeat.0", "repeat.1", "repeat.n", repeats),
            ),
        ],
    );
    div()
        .pb(px(6.))
        .text_size(px(11.))
        .text_color(c.muted)
        .child(text)
        .into_any_element()
}
