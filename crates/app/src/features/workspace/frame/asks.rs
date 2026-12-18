//! Agent asks (#14) on the #36 docked card: a `ui.shown` form, or a kind the
//! app does not know, docks over the focused pane, takes the keys, and answers
//! through `ui.answer` off the UI thread. Only the kind and the outcome reach
//! the log.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aval_desktop_core::decisions::{CardView, Choice, SHOWN_FOR};
use aval_desktop_core::dialogs::ask::{Ask, Field, Input, Outcome, Press, Reply};
use aval_desktop_core::i18n::t;
use aval_desktop_protocol::types::UiListed;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FocusHandle, KeyDownEvent, SharedString, Window,
    div, prelude::*, px,
};
use serde_json::Value;

use super::{FrameView, wall_now};
use crate::features::decisions::{ask as link, card};
use crate::features::settings::field;
use crate::features::terminal::view::TerminalView;
use crate::theme::colors::Colors;

mod secret;

/// Sends `answer` to revision `rev` of panel `id`; runs off the UI thread.
pub type AskAnswerer = Arc<dyn Fn(&str, u64, &Value) -> Outcome + Send + Sync>;

/// Runs `argv` in a core terminal at `cwd`; gives the terminal's id.
pub type SecretRun = Arc<dyn Fn(&[String], &str) -> Option<String> + Send + Sync>;
/// Waits for terminal `id` to end and removes it; gives its exit code.
pub type SecretWait = Arc<dyn Fn(&str) -> Option<i32> + Send + Sync>;

#[derive(Default)]
pub(super) struct Slot {
    list: Vec<Ask>,
    answerer: Option<AskAnswerer>,
    /// The card's own focus: it takes the keys while it is docked.
    focus: Option<FocusHandle>,
    /// The next render moves the focus to the card (a new ask came).
    focus_now: bool,
    /// The form field the keys type into.
    at: usize,
    offline: bool,
    secrets: Option<(SecretRun, SecretWait)>,
    /// A secret's terminal runs: its view while the value is typed there.
    terminal: Option<Option<Entity<TerminalView>>>,
    /// The next render moves the focus to that terminal.
    focus_terminal: bool,
}

/// The ask's parts the dock draws besides its CardView.
#[derive(Clone)]
pub(super) struct Parts {
    fields: Vec<Field>,
    at: usize,
    focus: FocusHandle,
    terminal: Option<Entity<TerminalView>>,
}

impl Slot {
    pub(super) fn over(&mut self, socket: PathBuf) {
        let (run, wait) = (socket.clone(), socket.clone());
        self.answerer = Some(Arc::new(move |id, rev, answer| {
            link::answer(&socket, id, rev, answer)
        }));
        self.secrets = Some((
            Arc::new(move |argv, cwd| link::run(&run, argv, cwd)),
            Arc::new(move |id| link::wait(&wait, id)),
        ));
    }

    pub(super) fn set_connected(&mut self, connected: bool) {
        self.offline = !connected;
    }

    /// Asks still waiting for the person; the title bar counts them.
    pub(super) fn waiting(&self) -> usize {
        self.list.iter().filter(|a| a.pending()).count()
    }

    fn shown(&mut self) -> Option<&mut Ask> {
        self.list.iter_mut().find(|a| a.shown_now())
    }
}

impl FrameView {
    /// A panel from `ui.shown` or `ui.ls` that is not a checklist.
    pub(super) fn on_ask_shown(&mut self, ui: UiListed, cx: &mut Context<Self>) {
        let slot = &mut self.asks;
        match slot.list.iter().position(|a| a.id() == ui.id) {
            Some(i) if ui.answered => {
                if slot.list[i].pending() {
                    slot.list.remove(i);
                }
            }
            Some(i) => slot.list[i].shown_again(ui.rev, &ui.payload),
            None if ui.answered => return,
            None => {
                // `ui.shown` names no terminal: who asks is the payload's, if it says.
                let agent = ui.payload.get("agent").and_then(Value::as_str);
                let agent = agent.map_or_else(|| t("dialogs.ask.agent"), str::to_string);
                let ask = Ask::shown(&ui.id, ui.rev, &ui.kind, &ui.payload, &agent, wall_now());
                if slot.list.iter().all(|a| !a.shown_now()) {
                    slot.at = 0;
                    slot.focus_now = true;
                }
                slot.list.push(ask);
            }
        }
        slot.focus.get_or_insert_with(|| cx.focus_handle());
        self.retitle(cx);
    }

    /// The card of the oldest ask on screen.
    pub fn ask_card(&self) -> Option<CardView> {
        let ask = self.asks.list.iter().find(|a| a.shown_now())?;
        Some(ask.card_view(wall_now(), self.asks.offline))
    }

    pub(super) fn ask_parts(&self) -> Option<Parts> {
        let ask = self.asks.list.iter().find(|a| a.shown_now())?;
        Some(Parts {
            fields: ask.fields().to_vec(),
            at: self.asks.at,
            focus: self.asks.focus.clone()?,
            terminal: self.secret_view(),
        })
    }

    pub fn ask_focused(&self, window: &Window) -> bool {
        self.asks
            .focus
            .as_ref()
            .is_some_and(|f| f.is_focused(window))
    }

    /// Takes the focus for a new ask; called from `render`.
    pub(super) fn focus_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.asks.focus_terminal)
            && let Some(view) = self.secret_view()
        {
            window.focus(&view.read(cx).focus_handle(), cx);
        } else if std::mem::take(&mut self.asks.focus_now)
            && let Some(focus) = &self.asks.focus
        {
            window.focus(focus, cx);
        }
    }

    /// Answers through `answerer` instead of core's socket.
    pub fn set_ask_answerer(&mut self, answerer: AskAnswerer) {
        self.asks.answerer = Some(answerer);
    }

    /// Runs a secret's terminals through `run` and `wait` instead of core's.
    pub fn set_secret_runner(&mut self, run: SecretRun, wait: SecretWait) {
        self.asks.secrets = Some((run, wait));
    }

    /// A press on the card's button of role `choice`.
    pub fn ask_press(&mut self, choice: Choice, cx: &mut Context<Self>) {
        // While a secret's terminal runs, the card waits for it to end.
        if self.asks.terminal.is_some() {
            return;
        }
        let press = self.asks.shown().and_then(|a| a.press(choice));
        self.pressed(press, cx);
    }

    fn pressed(&mut self, press: Option<Press>, cx: &mut Context<Self>) {
        let Some(ask) = self.asks.shown() else {
            return;
        };
        let id = ask.id().to_string();
        match press {
            None => return,
            Some(Press::Send(Reply::Ui { id, rev, answer })) => self.send(id, rev, answer, cx),
            Some(Press::Dismiss) => {
                tracing::info!("{}", ask.log_line());
                self.close_later(id, cx);
            }
            Some(press @ (Press::SaveSecret | Press::GenerateSecret)) => self.run_secret(press, cx),
            // The ACP wire (#39) comes later.
            Some(_) => {}
        }
        self.asks.list.retain(Ask::shown_now);
        self.retitle(cx);
    }

    fn send(&mut self, id: String, rev: u64, answer: Value, cx: &mut Context<Self>) {
        let Some(answerer) = self.asks.answerer.clone() else {
            return;
        };
        let at = id.clone();
        let task = cx.background_spawn(async move { answerer(&at, rev, &answer) });
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            let _ = this.update(cx, |frame, cx| {
                let mut list = frame.asks.list.iter_mut();
                let Some(ask) = list.find(|a| a.id() == id && a.rev() == rev) else {
                    return;
                };
                ask.outcome(outcome);
                tracing::info!("{}", ask.log_line());
                frame.asks.list.retain(Ask::shown_now);
                frame.close_later(id, cx);
                frame.retitle(cx);
            });
        })
        .detach();
    }

    /// A receipt shows for `SHOWN_FOR` seconds; the next ask then takes its place.
    fn close_later(&mut self, id: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(SHOWN_FOR))
                .await;
            let _ = this.update(cx, |frame, cx| {
                let slot = &mut frame.asks;
                slot.list.retain(|a| a.id() != id || a.pending());
                slot.at = 0;
                slot.focus_now = slot.list.iter().any(Ask::pending);
                cx.notify();
            });
        })
        .detach();
    }

    /// The card's keys: Esc denies, Tab walks the fields, Enter answers.
    fn ask_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let at = self.asks.at;
        let Some(ask) = self.asks.shown() else {
            return;
        };
        let count = ask.fields().len();
        let input = ask
            .fields()
            .get(at)
            .map(|f| (f.name.clone(), f.input.clone()));
        // Enter presses the focused button, else the primary one.
        let primary = ask.card_view(0, false).focus.unwrap_or(Choice::Once);
        match (ev.keystroke.key.as_str(), input) {
            ("escape", _) => {
                let press = ask.escape();
                self.pressed(press, cx);
            }
            ("enter", _) => self.ask_press(primary, cx),
            ("tab", _) if count > 0 => self.asks.at = (at + 1) % count,
            ("space", Some((name, Input::Bool(_)))) => ask.toggle(&name),
            ("space", Some((name, Input::Choice { options, picked }))) => {
                ask.pick(&name, picked.map_or(0, |p| (p + 1) % options.len()));
            }
            (_, Some((name, Input::Text(mut text)))) => {
                if !field::edit(&mut text, &ev.keystroke) {
                    return;
                }
                ask.set_text(&name, &text);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The decision count in the title bar holds the asks that wait too.
    pub(super) fn retitle(&mut self, cx: &mut Context<Self>) {
        let count = (self.decisions.items().len() + self.asks.waiting()) as u32;
        self.model.titlebar.decisions = count;
        if let Some(bar) = &self.titlebar {
            let model = self.model.titlebar.clone();
            bar.update(cx, |v, cx| {
                v.model = model;
                cx.notify();
            });
        }
        cx.notify();
    }
}

/// The docked ask card: its fields over the buttons, and the keys.
pub(super) fn dock(
    view: &CardView,
    parts: &Parts,
    reduce: bool,
    c: &'static Colors,
    cx: &mut Context<FrameView>,
) -> Div {
    let body = match &parts.terminal {
        Some(view) => Some(div().h(px(96.)).child(view.clone()).into_any_element()),
        None => (!parts.fields.is_empty()).then(|| fields(parts, c, cx)),
    };
    let press = |choice| -> card::OnAnswer {
        Box::new(cx.listener(move |this, _, _, cx| this.ask_press(choice, cx)))
    };
    card::dock_with(view, body, reduce, c, press)
        .track_focus(&parts.focus)
        .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.ask_key(ev, cx)))
}

fn fields(parts: &Parts, c: &'static Colors, cx: &mut Context<FrameView>) -> AnyElement {
    let rows = parts.fields.iter().enumerate().map(|(i, f)| {
        let control = match &f.input {
            Input::Text(text) => boxed(i == parts.at, c)
                .font_family("JetBrains Mono")
                .child(text.clone())
                .when(i == parts.at, |d| {
                    d.child(div().w(px(1.)).h(px(14.)).bg(c.fg))
                }),
            Input::Bool(on) => boxed(i == parts.at, c)
                .w(px(32.))
                .justify_center()
                .child(if *on { "✓" } else { "" }),
            Input::Choice { options, picked } => {
                div()
                    .flex()
                    .gap(px(6.))
                    .children(options.iter().enumerate().map(|(o, text)| {
                        let name = f.name.clone();
                        boxed(*picked == Some(o), c)
                            .id(SharedString::from(format!("ask-{}-{o}", f.name)))
                            .child(text.clone())
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                if let Some(ask) = this.asks.shown() {
                                    ask.pick(&name, o);
                                }
                                cx.notify();
                            }))
                            .into_any_element()
                    }))
            }
        };
        let name = f.name.clone();
        div()
            .id(SharedString::from(format!("ask-{}", f.name)))
            .flex()
            .items_center()
            .gap(px(12.))
            .text_size(px(13.))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.asks.at = i;
                if let Some(ask) = this.asks.shown() {
                    ask.toggle(&name);
                }
                cx.notify();
            }))
            .child(div().w(px(120.)).text_color(c.muted).child(f.label.clone()))
            .child(control)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(rows)
        .into_any_element()
}

/// A field's box; `on` draws its border strong (focused or picked).
fn boxed(on: bool, c: &'static Colors) -> Div {
    div()
        .h(px(28.))
        .min_w(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(if on { c.fg } else { c.border })
        .bg(c.panel)
        .text_color(c.fg)
}
