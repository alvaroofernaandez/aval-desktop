//! The agent's checklist panel beside the panes (#11, view B; Panels board,
//! card "Lista de pasos"): core's `ui.shown` and `ui.ls` fill it, the person
//! ticks and sends `{ticked: [ids]}` through `ui.answer`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aval_desktop_core::checklist::{Answer, Outcome, Panel, Panels, State, WAIT_SECS};
use aval_desktop_core::i18n::t;
use aval_desktop_protocol::types::UiListed;
use gpui::{
    ClickEvent, Context, Div, FontWeight, Role, SharedString, Stateful, Toggled, Window, div,
    prelude::*, px,
};

use super::{FrameView, wall_now};
use crate::features::checklist::link;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// Sends an answer to core and says what core did; runs off the UI thread.
pub type Answerer = Arc<dyn Fn(&Answer) -> Outcome + Send + Sync>;

/// The board's card width and row height.
const WIDTH: f32 = 380.;
const ROW: f32 = 32.;

#[derive(Default)]
pub(super) struct Slot {
    panels: Panels,
    /// Skipped panels by id and the rev skipped: hidden in this window until
    /// the agent shows a newer rev, never answered.
    skipped: HashMap<String, u64>,
    answerer: Option<Answerer>,
}

impl Slot {
    pub(super) fn over(&mut self, socket: PathBuf) {
        self.answerer = Some(Arc::new(move |answer| link::answer(&socket, answer)));
    }

    /// The panel to draw: the oldest one still waiting for this person.
    fn shown(&self) -> Option<&Panel> {
        self.panels.iter().find(|p| {
            p.state() != State::Answered
                && self.skipped.get(p.id()).is_none_or(|&rev| p.rev() > rev)
        })
    }

    fn shown_id(&self) -> Option<String> {
        self.shown().map(|p| p.id().to_string())
    }
}

impl FrameView {
    /// A panel from `ui.shown` or `ui.ls`; other kinds are agent asks.
    pub fn on_ui_shown(&mut self, ui: UiListed, cx: &mut Context<Self>) {
        if ui.kind == "table" {
            return self.on_table(&ui, cx);
        }
        if ui.kind != "checklist" {
            return self.on_ask_shown(ui, cx);
        }
        let now = wall_now();
        let slot = &mut self.checklist;
        let before = slot.panels.get(&ui.id).map(Panel::rev);
        slot.panels
            .listed(&ui.id, ui.rev, &ui.kind, &ui.payload, ui.answered, now);
        let Some(rev) = slot.panels.get(&ui.id).map(Panel::rev) else {
            return;
        };
        cx.notify();
        // A re-show of the same rev already has its timer.
        if before == Some(rev) {
            return;
        }
        // The agent stops waiting after WAIT_SECS: close the panel then.
        let id = ui.id;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(WAIT_SECS))
                .await;
            let _ = this.update(cx, |frame, cx| {
                if let Some(panel) = frame.checklist.panels.get_mut(&id) {
                    panel.tick(wall_now());
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The panel drawn now, for tests and the window.
    pub fn checklist(&self) -> Option<&Panel> {
        self.checklist.shown()
    }

    /// Answers through `answerer` instead of core's socket.
    pub fn set_checklist_answerer(&mut self, answerer: Answerer) {
        self.checklist.answerer = Some(answerer);
    }

    pub fn checklist_toggle(&mut self, item: &str, cx: &mut Context<Self>) {
        let Some(id) = self.checklist.shown_id() else {
            return;
        };
        if let Some(panel) = self.checklist.panels.get_mut(&id) {
            panel.toggle(item);
            cx.notify();
        }
    }

    /// "Enviar respuesta": the ticked ids go to core off the UI thread.
    pub fn checklist_send(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.checklist.shown_id() else {
            return;
        };
        let Some(answerer) = self.checklist.answerer.clone() else {
            return;
        };
        let Some(panel) = self.checklist.panels.get_mut(&id) else {
            return;
        };
        let Some(answer) = panel.answer() else {
            return;
        };
        panel.sent();
        cx.notify();
        let task = cx.background_spawn(async move { answerer(&answer) });
        cx.spawn(async move |this, cx| {
            let outcome = task.await;
            let _ = this.update(cx, |frame, cx| {
                if let Some(panel) = frame.checklist.panels.get_mut(&id) {
                    panel.outcome(outcome);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// "Omitir": hides the panel in this window; the agent gets no answer.
    pub fn checklist_skip(&mut self, cx: &mut Context<Self>) {
        if let Some(panel) = self.checklist.shown() {
            let (id, rev) = (panel.id().to_string(), panel.rev());
            self.checklist.skipped.insert(id, rev);
            cx.notify();
        }
    }

    /// The card beside the panes, while a panel waits.
    pub(super) fn checklist_card(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let panel = self.checklist.shown()?;
        let c = palette(self.theme, window.appearance()).colors;
        let open = panel.state() == State::Open;
        let rows = panel.items().enumerate().map(|(i, item)| {
            let id = item.id.clone();
            row(&item.text, item.ticked, i > 0, c)
                .id(SharedString::from(format!("checklist-{}", item.id)))
                .role(Role::CheckBox)
                .aria_label(SharedString::from(item.text.clone()))
                .aria_toggled(if item.ticked {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .when(open, |row| {
                    row.cursor_pointer().on_click(cx.listener(
                        move |this, _: &ClickEvent, _, cx| this.checklist_toggle(&id, cx),
                    ))
                })
        });
        Some(
            div()
                .id("checklist")
                .role(Role::Region)
                .aria_label(SharedString::from(panel.title()))
                .w(px(WIDTH))
                .flex_none()
                .self_start()
                .flex()
                .flex_col()
                .px(px(16.))
                .py(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(c.strong)
                .bg(c.panel)
                .text_size(px(13.))
                .text_color(c.fg)
                .child(
                    div()
                        .h(px(24.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(panel.title()),
                )
                .children(rows)
                .children(panel.notice().map(|n| {
                    div()
                        .py(px(6.))
                        .text_size(px(12.))
                        .text_color(c.warn)
                        .child(n)
                }))
                .child(
                    div()
                        .h(px(32.))
                        .mt(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(c.muted)
                                .child(t("checklist.hint")),
                        )
                        .child(div().flex_1())
                        .child(
                            button(t("checklist.skip"), false, c)
                                .id("checklist-skip")
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.checklist_skip(cx)
                                })),
                        )
                        .child(
                            button(t("checklist.send"), true, c)
                                .id("checklist-send")
                                .when(open, |b| {
                                    b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.checklist_send(cx)
                                    }))
                                }),
                        ),
                ),
        )
    }
}

fn row(text: &str, ticked: bool, rule: bool, c: &Colors) -> Div {
    let check = div()
        .size(px(16.))
        .flex_none()
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center();
    let check = if ticked {
        check
            .bg(c.ok)
            .border_1()
            .border_color(c.ok)
            .text_size(px(11.))
            .text_color(c.panel)
            .child("✓")
    } else {
        check.border_1().border_color(c.strong)
    };
    div()
        .h(px(ROW))
        .flex()
        .items_center()
        .gap(px(10.))
        .when(rule, |d| d.border_t_1().border_color(c.border))
        .child(check)
        .child(
            div()
                .flex_1()
                .when(ticked, |d| d.text_color(c.muted))
                .child(text.to_string()),
        )
}

fn button(label: impl Into<SharedString>, primary: bool, c: &Colors) -> Div {
    let b = div()
        .h(px(32.))
        .px(px(14.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .flex_none()
        .cursor_pointer()
        .font_weight(FontWeight::MEDIUM)
        .child(label.into());
    if primary {
        b.bg(c.fg).text_color(c.panel)
    } else {
        b.border_1().border_color(c.border).text_color(c.fg)
    }
}
