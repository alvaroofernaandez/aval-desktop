//! Probar un comando (#47): what guard would do with a typed command. Core answers with
//! `guard.why` and runs nothing; the command is never logged.

use std::time::Duration;

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_guard::{Level, Verdict};
use aval_desktop_core::i18n::t;
use gpui::{
    Context, Div, FocusHandle, FontWeight, Keystroke, Role, SharedString, Window, div, prelude::*,
    px,
};

use super::guard::{MONO, meaning};
use super::reads;
use super::shell::HubView;
use crate::assets::Icon;
use crate::features::settings::field;
use crate::theme::colors::Colors;

/// The pause in typing before core is asked.
const DEBOUNCE_MS: u64 = 250;

pub struct Probe {
    pub command: String,
    pub focus: FocusHandle,
    /// None while there is no command.
    pub result: Option<Load<Verdict>>,
    /// Counts the changes: an answer to an older command is dropped.
    seq: u64,
}

impl Probe {
    pub fn new(focus: FocusHandle) -> Probe {
        Probe {
            command: String::new(),
            focus,
            result: None,
            seq: 0,
        }
    }
}

impl HubView {
    pub(super) fn probe_key(&mut self, ks: &Keystroke, cx: &mut Context<Self>) {
        if ks.key == "enter" {
            return self.probe_now(cx);
        }
        let paste = ks.key == "v" && ks.modifiers.platform;
        let pasted = paste
            .then(|| cx.read_from_clipboard().and_then(|c| c.text()))
            .flatten();
        let changed = match pasted {
            Some(text) => {
                self.probe.command.push_str(&text);
                true
            }
            None => field::edit(&mut self.probe.command, ks),
        };
        if changed {
            self.probe_later(cx);
        }
    }

    /// Asks once typing has paused; a newer change cancels it.
    fn probe_later(&mut self, cx: &mut Context<Self>) {
        self.probe.seq += 1;
        let seq = self.probe.seq;
        // The answer on show was about another command.
        self.probe.result = None;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.probe.seq == seq {
                    view.probe_now(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Asks core now; a blank command asks nothing.
    pub(super) fn probe_now(&mut self, cx: &mut Context<Self>) {
        self.probe.seq += 1;
        let seq = self.probe.seq;
        let command = self.probe.command.trim().to_string();
        cx.notify();
        if command.is_empty() {
            self.probe.result = None;
            return;
        }
        self.probe.result = Some(Load::Loading);
        let reads = self.reads.clone();
        let task = cx.background_spawn(async move { reads::probe(&reads, &command) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |view, cx| {
                if view.probe.seq == seq {
                    view.probe.result = Some(result);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn probe_card(&self, window: &Window, c: &'static Colors) -> Div {
        let field = div()
            .mt(px(4.))
            .h(px(30.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(c.border)
            .bg(c.panel)
            .child(Icon::SquareTerminal.view(14.).text_color(c.muted))
            .child(
                field::line(
                    "hub-guard-probe",
                    // One line: a pasted line break would push the text out of the field.
                    &self.probe.command.replace('\n', " "),
                    &t("hub.guard.probe.placeholder"),
                    &self.probe.focus,
                    window,
                    c,
                )
                .role(Role::TextInput)
                .aria_label(SharedString::from(t("hub.guard.probe.field")))
                .font_family(MONO)
                .text_size(px(11.)),
            );
        div()
            .h(px(114.))
            .flex_none()
            .px(px(16.))
            .py(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(
                div()
                    .h(px(22.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("hub.guard.probe")),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(c.muted)
                            .child(t("hub.guard.probe.note")),
                    ),
            )
            .child(field)
            .children(self.probe.result.as_ref().map(|r| result_row(r, c)))
    }
}

/// What guard would do: the chip, the rule that matched and whether the allow-list lets it run.
fn result_row(result: &Load<Verdict>, c: &'static Colors) -> Div {
    let row = div()
        .mt(px(6.))
        .h(px(22.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.));
    let verdict = match result {
        Load::Loading => return row.text_color(c.muted).child("…"),
        Load::Unsupported => return row.text_color(c.muted).child(t("hub.needs_newer")),
        Load::Failed(_) => return row.text_color(c.fail).child(t("hub.read_failed")),
        Load::Ready(verdict) => verdict,
    };
    let (key, fg, bg) = match verdict.level {
        Level::Deny => ("hub.guard.blocked", c.fail, c.fail_bg),
        Level::Ask => ("hub.guard.probe.ask", c.warn, c.warn_bg),
        Level::Allow => ("hub.guard.probe.runs", c.ok, c.ok_bg),
    };
    let rule = match &verdict.rule {
        Some(rule) => meaning(rule),
        None => t("hub.guard.probe.safe"),
    };
    row.child(
        div()
            .h(px(18.))
            .px(px(8.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(9.))
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .bg(bg)
            .child(t(key)),
    )
    .child(div().flex_1().min_w_0().truncate().child(rule))
    .children(verdict.allowed.then(|| {
        div()
            .flex_none()
            .text_color(c.muted)
            .child(t("hub.guard.probe.allowed"))
    }))
}
