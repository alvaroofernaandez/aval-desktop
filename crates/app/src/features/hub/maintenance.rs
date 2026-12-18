//! The maintenance dialogs of ModalsMaintenance (#46), drawn over the sheet. Each
//! goes preview, in progress, result: the confirm runs its command in the runner,
//! exit 0 reads the page's cards again, any other exit shows Falló and the output.

use aval_desktop_core::hub::{Load, Status, fixable};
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
    /// The cards read again after exit 0.
    fn rereads(self) -> &'static [Card] {
        match self {
            Kind::Repair => &[Card::Doctor],
        }
    }
}

pub struct Dialog {
    pub kind: Kind,
    pub phase: Phase,
    /// The fixable checks when it opened: the result counts those.
    fixes: usize,
    /// "Ver detalles" is open.
    details: bool,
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
        let fixes = match &self.overview.doctor {
            Load::Ready(checks) => fixable(checks),
            _ => 0,
        };
        self.dialog = Some(Dialog {
            kind,
            phase: Phase::Preview,
            fixes,
            details: false,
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
        let job = Job::tty(hub_run::repair());
        let Some(dialog) = self.dialog.as_mut().filter(|d| d.phase == Phase::Preview) else {
            return;
        };
        dialog.phase = Phase::Running;
        let runner = self.runner.clone();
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
            .w(px(if dialog.kind == Kind::Repair {
                640.
            } else {
                520.
            }))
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

    fn dialog_body(&self, d: &Dialog, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let body = div().flex().flex_col().gap(px(12.));
        match (&d.phase, d.kind) {
            (Phase::Preview, Kind::Repair) => {
                let (fix, total) = (d.fixes.to_string(), self.checks_len());
                let lede = t_with("hub.repair.lede", &[("fixable", &fix), ("total", &total)]);
                body.child(title(counted("hub.repair.title", d.fixes)))
                    .child(muted(lede, c))
                    .child(self.repair_rows(c))
                    .child(muted(t("hub.repair.note"), c))
                    .child(buttons(counted("hub.repair.confirm", d.fixes), c, cx))
            }
            (Phase::Running, _) => {
                body.child(title(t("hub.repair.running")))
                    .child(self.repair_steps(c))
                    .child(div().flex().justify_end().child(
                        button("hub-run-cancel", t("hub.run.cancel"), false, c).opacity(0.5),
                    ))
            }
            (Phase::Done(_), _) => body
                .child(title(counted("hub.repair.done", d.fixes)))
                .child(close_row(c, cx)),
            (Phase::Failed(out), _) => body
                .child(div().text_color(c.fail).child(title(t("hub.run.failed"))))
                .child(details(&out.output(), d.details, c, cx))
                .child(close_row(c, cx)),
        }
    }

    fn checks_len(&self) -> String {
        match &self.overview.doctor {
            Load::Ready(checks) => checks.len().to_string(),
            _ => "0".into(),
        }
    }

    /// One row per check: Bien or Revisar, and whether it can be repaired here.
    fn repair_rows(&self, c: &'static Colors) -> Div {
        let mut rows = div().flex().flex_col().gap(px(6.));
        let Load::Ready(checks) = &self.overview.doctor else {
            return rows;
        };
        for check in checks {
            let ok = check.status == Status::Ok;
            let (tone, chip) = match ok {
                true => (c.ok, t("hub.repair.ok")),
                false => (c.warn, t("hub.repair.review")),
            };
            let note = match (ok, check.fixable) {
                (true, _) => None,
                (false, true) => Some(t("hub.repair.fixable")),
                (false, false) => Some(t("hub.repair.not_here")),
            };
            let note = note.map(|n| div().text_size(px(12.)).text_color(c.muted).child(n));
            rows = rows.child(
                div()
                    .flex()
                    .gap(px(10.))
                    .child(div().w(px(64.)).flex_none().text_color(tone).child(chip))
                    .child(div().flex_1().min_w_0().child(check.message.clone()))
                    .children(note),
            );
        }
        rows
    }

    /// The copy first, a step per fixable check, the check again last.
    fn repair_steps(&self, c: &'static Colors) -> Div {
        let mut steps = vec![t("hub.repair.step.backup")];
        if let Load::Ready(checks) = &self.overview.doctor {
            let fixes = checks
                .iter()
                .filter(|ch| ch.status != Status::Ok && ch.fixable);
            steps.extend(fixes.map(|ch| ch.message.clone()));
        }
        steps.push(t("hub.repair.step.check"));
        let steps = steps
            .into_iter()
            .map(|s| div().text_color(c.muted).child(s));
        div().flex().flex_col().gap(px(6.)).children(steps)
    }
}

fn title(text: String) -> Div {
    div()
        .text_size(px(17.))
        .line_height(px(24.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

fn muted(text: String, c: &'static Colors) -> Div {
    div().text_color(c.muted).line_height(px(20.)).child(text)
}

fn mono(text: String, c: &'static Colors) -> Div {
    div()
        .p(px(10.))
        .rounded(px(8.))
        .bg(c.panel)
        .font_family(MONO)
        .text_size(px(12.))
        .text_color(c.muted)
        .child(text)
}

/// Ver detalles, and the output under it when open.
fn details(output: &str, open: bool, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let label = match open {
        true => t("hub.run.hide_details"),
        false => t("hub.run.details"),
    };
    let toggle = div()
        .id("hub-run-details")
        .role(Role::Button)
        .text_color(c.muted)
        .child(label)
        .on_click(cx.listener(|this, _, _, cx| {
            if let Some(d) = &mut this.dialog {
                d.details = !d.details;
                cx.notify();
            }
        }));
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(toggle)
        .when(open, |d| d.child(mono(output.to_string(), c)))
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

/// esc, Cancelar and the confirm button, right-aligned.
fn buttons(confirm: String, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let esc = div()
        .text_size(px(12.))
        .text_color(c.muted)
        .child(t("hub.run.esc"));
    div()
        .flex()
        .gap(px(8.))
        .items_center()
        .justify_end()
        .child(esc)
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
