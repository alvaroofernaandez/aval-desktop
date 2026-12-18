//! Preparar (`aval init`) and Aplicar ajustes (`aval sync`). Preparar previews with
//! a plain dry run as it opens; Aplicar ajustes is a card inside Resumen, not a modal.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_run::{self, InitPlan, Phase, parse_init};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*, px};

use super::super::runner::Job;
use super::super::shell::HubView;
use super::{Dialog, Kind, buttons, close_row, counted, details, muted, title};
use crate::theme::colors::Colors;

impl HubView {
    /// Runs `aval init --dry-run` for the Preparar preview.
    pub(super) fn preview_init(&mut self, cx: &mut Context<Self>) {
        let mut job = Job::plain(hub_run::init(true));
        if let Some(folder) = &self.folder {
            job = job.cwd(folder);
        }
        let runner = self.runner.clone();
        let task = cx.background_spawn(async move { runner(&job) });
        cx.spawn(async move |this, cx| {
            let out = task.await;
            let _ = this.update(cx, |view, cx| {
                if let Some(d) = view.dialog.as_mut().filter(|d| d.kind == Kind::Init) {
                    d.plan = match out.ok() {
                        true => Load::Ready(parse_init(&out.output())),
                        false => Load::Failed(out.output()),
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Preparar: what init creates, what it leaves, and what `.gitignore` misses.
    pub(super) fn init_body(
        &self,
        body: Div,
        d: &Dialog,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = self
            .folder
            .as_ref()
            .and_then(|f| f.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let heading = title(t_with("hub.init.title", &[("name", &name)]));
        match (&d.phase, &d.plan) {
            (Phase::Preview, Load::Ready(plan)) => body
                .child(heading)
                .child(muted(t("hub.init.lede"), c))
                .child(files(plan, c))
                .children(plan.unignored.iter().map(|path| {
                    div()
                        .text_color(c.warn)
                        .child(t_with("hub.init.unignored", &[("path", path)]))
                }))
                .child(muted(t("hub.init.note"), c))
                .child(buttons(counted("hub.init.confirm", plan.creates()), c, cx)),
            (Phase::Preview, Load::Failed(why)) => body
                .child(div().text_color(c.fail).child(title(t("hub.run.failed"))))
                .child(details(why, d.details, c, cx))
                .child(close_row(None, c, cx)),
            (Phase::Done(_), _) => body
                .child(heading)
                .child(muted(t("hub.init.done"), c))
                .child(close_row(None, c, cx)),
            _ => body.child(heading),
        }
    }

    /// Aplicar ajustes, inline in Resumen: its three steps and one button row.
    pub(in crate::features::hub) fn sync_card(
        &self,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let d = self.dialog.as_ref().filter(|d| d.kind == Kind::Sync)?;
        let heading = match &d.phase {
            Phase::Preview => t("hub.sync.title"),
            Phase::Running => t("hub.sync.running"),
            Phase::Done(_) => t("hub.sync.done"),
            Phase::Failed(_) => t("hub.run.failed"),
        };
        let steps = [
            "hub.sync.step.copy",
            "hub.sync.step.write",
            "hub.sync.step.check",
        ];
        let steps = div()
            .flex()
            .gap(px(12.))
            .children(steps.map(|k| div().child(t(k))))
            .when(d.phase != Phase::Running, |s| {
                s.child(div().text_color(c.muted).child(t("hub.sync.undo")))
            });
        let body = div()
            .id("hub-sync")
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(title(heading))
            .child(muted(t("hub.sync.lede"), c))
            .child(steps);
        let body = div().child(body);
        Some(match &d.phase {
            Phase::Preview => body.child(buttons(t("hub.sync.open"), c, cx)),
            Phase::Running => body,
            Phase::Done(_) => body.child(close_row(None, c, cx)),
            Phase::Failed(out) => body
                .child(details(&out.output(), d.details, c, cx))
                .child(close_row(None, c, cx)),
        })
    }
}

/// One row per file: Nuevo or Ya existe, and its path.
fn files(plan: &InitPlan, c: &'static Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .children(plan.files.iter().map(|f| {
            let (tone, chip) = match f.exists {
                false => (c.ok, t("hub.init.new")),
                true => (c.muted, t("hub.init.exists")),
            };
            div()
                .flex()
                .gap(px(10.))
                .child(div().w(px(72.)).flex_none().text_color(tone).child(chip))
                .child(f.path.clone())
        }))
}
