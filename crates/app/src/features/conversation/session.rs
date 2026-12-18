//! One conversation in a window: the transcript, the composer line, the
//! permission dock, and the channel pair of the driver thread. The transcript
//! lives here (the reducer is pure); the thread owns the ACP client.

use std::sync::mpsc::Sender;
use std::time::Instant;

use aval_desktop_core::conversation::{Choice, Led, Transcript};
use aval_desktop_core::i18n::t;
use aval_desktop_core::settings::Theme;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render, ScrollHandle,
    Window, div, prelude::*, px,
};

use super::driver::{Command, Event, reduce};
use super::{new_session, permission, transcript};
use crate::features::decisions::card::OnAnswer;
use crate::features::settings::field::{edit, line};
use crate::theme::palette;

/// What the window needs to hear from the conversation.
pub enum SessionEvent {
    /// Esc with nothing to cancel or answer.
    Close,
}

impl EventEmitter<SessionEvent> for Session {}

pub struct Session {
    transcript: Transcript,
    composer: String,
    focus: FocusHandle,
    scroll: ScrollHandle,
    theme: Theme,
    agent: String,
    folder: String,
    commands: Option<Sender<Command>>,
    clock: Instant,
}

impl Session {
    pub fn new(theme: Theme, agent: &str, folder: &str, cx: &mut Context<Self>) -> Self {
        Session {
            transcript: Default::default(),
            composer: String::new(),
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            theme,
            agent: agent.into(),
            folder: folder.into(),
            commands: None,
            clock: Instant::now(),
        }
    }

    /// Wires the driver thread: its events reduce into the transcript as they arrive.
    /// Dropping the session drops the sender, which ends the agent.
    pub fn connect(
        &mut self,
        commands: Sender<Command>,
        mut events: UnboundedReceiver<Event>,
        cx: &mut Context<Self>,
    ) {
        self.commands = Some(commands);
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this.update(cx, |s, cx| s.event(event, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    pub fn transcript(&self) -> &Transcript {
        &self.transcript
    }

    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn event(&mut self, event: Event, cx: &mut Context<Self>) {
        let now = self.now();
        reduce(&mut self.transcript, event, now, &self.agent);
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    fn send(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(tx) = &self.commands else { return };
        if text.trim().is_empty() || tx.send(Command::Prompt(text.clone())).is_err() {
            return;
        }
        self.transcript.submit(text, self.now());
        self.composer.clear();
        cx.notify();
    }

    fn answer(&mut self, choice: Choice, cx: &mut Context<Self>) {
        if let Some((id, result)) = self.transcript.answer(choice)
            && let Some(tx) = &self.commands
        {
            let _ = tx.send(Command::Respond { id, result });
        }
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if let Some(p) = &self.transcript.pending {
            let choice = match ks.key.as_str() {
                "escape" => Some(Choice::Cancelled),
                k => k.chars().next().and_then(|c| p.key(c)),
            };
            if let Some(choice) = choice {
                self.answer(choice, cx);
            }
            return;
        }
        let running = matches!(self.transcript.led(), Led::Thinking | Led::Tool);
        match ks.key.as_str() {
            "escape" if running => {
                if let Some(tx) = &self.commands {
                    let _ = tx.send(Command::Cancel);
                }
            }
            "escape" => cx.emit(SessionEvent::Close),
            "enter" => self.send(self.composer.clone(), cx),
            _ => {
                if edit(&mut self.composer, ks) {
                    cx.notify();
                }
            }
        }
    }
}

impl Focusable for Session {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Session {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let reduce = cx.reduce_motion();
        let waiting = self.transcript.pending.is_some();
        let blank = self.transcript.items().is_empty();
        let placeholder = t(match waiting {
            true => "conversation.composer.locked",
            false => "conversation.composer.placeholder",
        });
        div()
            .id("conversation")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.key(ev, cx)))
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .bg(c.panel)
            .text_color(c.fg)
            .child(match blank {
                true => {
                    new_session::view(&self.agent, &self.folder, reduce, c, |text| -> OnAnswer {
                        Box::new(cx.listener(move |this, _, _, cx| this.send(text.clone(), cx)))
                    })
                    .into_any_element()
                }
                false => div()
                    .id("transcript")
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .py(px(16.))
                    .child(transcript::view(&self.transcript, reduce, c))
                    .into_any_element(),
            })
            .children(self.transcript.pending.as_ref().map(|p| {
                permission::card(p, reduce, c, |choice| -> OnAnswer {
                    Box::new(cx.listener(move |this, _, _, cx| this.answer(choice, cx)))
                })
            }))
            .child(
                div()
                    .w(px(transcript::COLUMN))
                    .h(px(48.))
                    .my(px(16.))
                    .flex()
                    .items_center()
                    .px(px(16.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.raised)
                    .text_size(px(14.))
                    .when(waiting, |d| d.opacity(0.55))
                    .child(line(
                        "composer",
                        &self.composer,
                        &placeholder,
                        &self.focus,
                        window,
                        c,
                    )),
            )
    }
}
