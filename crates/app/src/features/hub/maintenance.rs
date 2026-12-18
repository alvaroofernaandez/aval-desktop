//! The maintenance dialogs of ModalsMaintenance (#46), drawn over the sheet. Each
//! goes preview, in progress, result: the confirm runs its command in the runner,
//! exit 0 reads the page's cards again, any other exit shows Falló and the output.

use aval_desktop_core::hub::{Load, fixable};
use aval_desktop_core::hub_run::{self, Phase};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};

use super::overview::Card;
use super::runner::Job;
use super::shell::HubView;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

/// Which dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Reparar: `aval doctor --fix`.
    Repair,
}

impl Kind {
    fn job(self) -> Job {
        match self {
            Kind::Repair => Job::tty(hub_run::repair()),
        }
    }

    /// The cards read again after exit 0.
    fn rereads(self) -> &'static [Card] {
        match self {
            Kind::Repair => &[Card::Doctor],
        }
    }

    fn width(self) -> f32 {
        match self {
            Kind::Repair => 640.,
        }
    }
}

pub struct Dialog {
    pub kind: Kind,
    pub phase: Phase,
}

/// `key` with `{count}`, or its `.one` form for one.
fn counted(key: &str, n: usize) -> String {
    let n_text = n.to_string();
    match n {
        1 => t_with(&format!("{key}.one"), &[("count", &n_text)]),
        _ => t_with(key, &[("count", &n_text)]),
    }
}

impl HubView {
    pub fn open_dialog(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.dialog = Some(Dialog {
            kind,
            phase: Phase::Preview,
        });
        cx.notify();
    }

    /// Closes the dialog; a running one stays until its command ends.
    pub fn close_dialog(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.dialog.as_ref().map(|d| &d.phase), Some(Phase::Running)) {
            self.dialog = None;
            cx.notify();
        }
    }

    /// The confirm button: runs the dialog's command off the UI thread.
    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        if dialog.phase != Phase::Preview {
            return;
        }
        dialog.phase = Phase::Running;
        let (job, runner) = (dialog.kind.job(), self.runner.clone());
        let task = cx.background_spawn(async move { runner(&job) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| view.finish(out, cx));
        })
        .detach();
        cx.notify();
    }

    fn finish(&mut self, out: hub_run::Outcome, cx: &mut Context<Self>) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        dialog.phase = std::mem::replace(&mut dialog.phase, Phase::Preview).finish(out);
        if dialog.phase.rereads() {
            let reads = self.reads.clone();
            for &card in dialog.kind.rereads() {
                self.read(card, &reads, cx);
            }
        }
        cx.notify();
    }

    /// The open dialog over the sheet, with its own scrim.
    pub(super) fn dialog_layer(&self, c: &'static Colors, cx: &mut Context<Self>) -> Option<Div> {
        let dialog = self.dialog.as_ref()?;
        let card = div()
            .id("hub-dialog")
            .occlude()
            .role(Role::Dialog)
            .w(px(dialog.kind.width()))
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(c.strong)
            .bg(c.raised)
            .child(self.dialog_body(dialog, c, cx));
        Some(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(c.scrim)
                .child(card),
        )
    }

    fn dialog_body(&self, dialog: &Dialog, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let fix = match &self.overview.doctor {
            Load::Ready(checks) => fixable(checks),
            _ => 0,
        };
        let body = div().flex().flex_col().gap(px(12.));
        match (&dialog.phase, dialog.kind) {
            (Phase::Preview, Kind::Repair) => body
                .child(title(counted("hub.repair.title", fix)))
                .child(buttons(counted("hub.repair.confirm", fix), c, cx)),
            (Phase::Running, Kind::Repair) => body.child(title(t("hub.repair.running"))),
            (Phase::Done(_), Kind::Repair) => body
                .child(title(counted("hub.repair.done", fix)))
                .child(close_row(c, cx)),
            (Phase::Failed(out), _) => body
                .child(div().text_color(c.fail).child(title(t("hub.run.failed"))))
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px(8.))
                        .bg(c.panel)
                        .font_family(MONO)
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .child(out.output()),
                )
                .child(close_row(c, cx)),
        }
    }
}

fn title(text: String) -> Div {
    div()
        .text_size(px(17.))
        .line_height(px(24.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn button(id: &'static str, label: String, primary: bool, c: &'static Colors) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(label.clone()))
        .h(px(32.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .font_weight(FontWeight::MEDIUM)
        .when(primary, |b| b.bg(c.fg).text_color(c.panel))
        .when(!primary, |b| b.hover(|s| s.bg(c.hover)))
        .child(label)
}

/// Cancelar and the confirm button, right-aligned.
fn buttons(confirm: String, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .justify_end()
        .child(
            button("hub-run-cancel", t("hub.run.cancel"), false, c)
                .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
        )
        .child(
            button("hub-run-confirm", confirm, true, c)
                .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
        )
}

fn close_row(c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    div().flex().justify_end().child(
        button("hub-run-close", t("hub.run.close"), true, c)
            .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
    )
}
