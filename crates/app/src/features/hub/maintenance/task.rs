//! Eliminar la copia de una tarea (#47): `task.rm` over the socket, no undo. Core refuses a copy
//! with uncommitted changes (`dirty`) or running terminals (`has_children`); the dialog says which.

use aval_desktop_core::hub_guard::tilde;
use aval_desktop_core::hub_run::{Outcome, Phase};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_protocol::types::TaskInfo;
use gpui::{Context, Div, div, prelude::*, px};

use super::super::reads::TaskRmError;
use super::super::shell::{HubEvent, HubView};
use super::ask::{note, row};
use super::{Dialog, Kind, counted, muted, title};
use crate::assets::Icon;
use crate::features::dialogs::view::{Look, action, heading, tile};
use crate::theme::colors::Colors;

/// The copy of the dialog and what core answered.
pub(super) struct Copy {
    task: TaskInfo,
    error: Option<TaskRmError>,
    branch_kept: bool,
}

impl HubView {
    /// Opens the dialog of the copy of `task`, with Cancelar focused.
    pub fn open_task_rm(&mut self, task: TaskInfo, cx: &mut Context<Self>) {
        self.open_dialog(Kind::TaskRm, cx);
        if let Some(d) = &mut self.dialog {
            d.task = Some(Copy {
                task,
                error: None,
                branch_kept: false,
            });
        }
        self.focus_cancel = true;
    }

    /// The confirm: `task.rm` off the UI thread.
    pub(super) fn confirm_task(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.dialog.as_mut().filter(|d| d.phase == Phase::Preview) else {
            return;
        };
        let Some(name) = d.task.as_ref().map(|c| c.task.name.clone()) else {
            return;
        };
        d.phase = Phase::Running;
        let reads = self.reads.clone();
        let task = cx.background_spawn(async move { (reads.task_rm)(&name) });
        cx.spawn(async move |this, cx| {
            let got = task.await;
            let _ = this.update(cx, |view, cx| view.task_done(got, cx));
        })
        .detach();
        cx.notify();
    }

    /// What core answered to the running dialog.
    pub fn task_done(&mut self, got: Result<bool, TaskRmError>, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.dialog
            && let Some(copy) = &mut d.task
        {
            let code = if got.is_ok() { 0 } else { 1 };
            copy.branch_kept = *got.as_ref().unwrap_or(&false);
            copy.error = got.err();
            let out = Outcome {
                code: Some(code),
                stdout: String::new(),
                stderr: String::new(),
            };
            d.phase = std::mem::replace(&mut d.phase, Phase::Preview).finish(out);
        }
        cx.notify();
    }

    /// What `task.rm` answered, and whether the branch was kept.
    pub fn task_result(&self) -> Option<(Option<TaskRmError>, bool)> {
        let copy = self.dialog.as_ref()?.task.as_ref()?;
        Some((copy.error.clone(), copy.branch_kept))
    }

    pub(super) fn task_body(
        &self,
        body: Div,
        d: &Dialog,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(copy) = &d.task else { return body };
        let name = [("name", copy.task.name.as_str())];
        match (&d.phase, &copy.error) {
            (Phase::Preview, _) => {
                let home = std::env::var("HOME").unwrap_or_default();
                let fact =
                    |label: &str, value: &str| row(&t(&format!("hub.task.{label}")), value, c);
                let rows = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(fact("folder", &tilde(&copy.task.path, &home)))
                    .child(fact("branch", &copy.task.branch))
                    .child(fact("port", &copy.task.port.to_string()));
                let icon = tile(Icon::GitBranch, c.fail, c.fail_bg);
                let title = t_with("hub.task.title", &name);
                body.child(heading(icon, &title, &t("hub.task.lede"), c))
                    .child(rows)
                    .child(note(t("hub.task.safe"), c))
                    .child(self.ask_footer(&t("hub.task.ok"), Look::Danger, c, cx))
            }
            (Phase::Running, _) => body.child(title(t("hub.task.removing"))),
            (_, None) => body
                .child(title(t_with("hub.task.done", &name)))
                .children(copy.branch_kept.then(|| muted(t("hub.task.kept"), c)))
                .child(self.close_footer(None, c, cx)),
            (_, Some(TaskRmError::Dirty)) => body
                .child(refused(&t_with("hub.task.dirty.lede", &name), c))
                .child(t("hub.task.dirty.text"))
                .child(note(t("hub.task.dirty.safe"), c))
                .child(self.close_footer(None, c, cx)),
            (_, Some(TaskRmError::HasChildren(ids))) => {
                let say = |part: &str| counted(&format!("hub.task.{part}"), ids.len());
                let first = ids.first().cloned().unwrap_or_default();
                let show = action(&say("terminals"), Look::Outline, c).on_click(
                    cx.listener(move |_, _, _, cx| cx.emit(HubEvent::Terminal(first.clone()))),
                );
                body.child(refused(&say("running.lede"), c))
                    .child(say("running.text"))
                    .child(note(say("running.safe"), c))
                    .child(self.close_footer(Some(show), c, cx))
            }
            (_, Some(TaskRmError::Other(why))) => body
                .child(title(t("hub.run.failed")))
                .child(muted(why.clone(), c))
                .child(self.close_footer(None, c, cx)),
        }
    }
}

/// The heading of a refusal: what stops it, in `lede`.
fn refused(lede: &str, c: &'static Colors) -> Div {
    let icon = tile(Icon::TriangleAlert, c.warn, c.warn_bg);
    heading(icon, &t("hub.task.refused"), lede, c)
}
