//! Quitar una copia de trabajo (#47): `task.rm` over the socket, no undo. Core refuses a copy
//! with unsaved changes (`dirty`) or running terminals (`has_children`); the dialog says which.

use aval_desktop_core::hub_run::{Outcome, Phase};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*, px};

use super::super::reads::TaskRmError;
use super::super::shell::{HubEvent, HubView};
use super::{Dialog, Kind, button, close_row, muted, title};
use crate::theme::colors::Colors;

/// The copy of the dialog and what core answered.
pub(super) struct Copy {
    name: String,
    error: Option<TaskRmError>,
    branch_kept: bool,
}

impl HubView {
    /// Opens the dialog of the copy `name`, with Cancelar focused.
    pub fn open_task_rm(&mut self, name: &str, cx: &mut Context<Self>) {
        self.open_dialog(Kind::TaskRm, cx);
        if let Some(d) = &mut self.dialog {
            d.task = Some(Copy {
                name: name.to_string(),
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
        let Some(name) = d.task.as_ref().map(|c| c.name.clone()) else {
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

    fn task_done(&mut self, got: Result<bool, TaskRmError>, cx: &mut Context<Self>) {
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
        let name = [("name", copy.name.as_str())];
        match (&d.phase, &copy.error) {
            (Phase::Preview, _) => body
                .child(title(t_with("hub.task.title", &name)))
                .child(muted(t("hub.task.lede"), c))
                .child(self.safe_buttons(t("hub.task.ok"), true, true, c, cx)),
            (Phase::Running, _) => body.child(title(t("hub.task.removing"))),
            (_, None) => body
                .child(title(t_with("hub.task.done", &name)))
                .children(copy.branch_kept.then(|| muted(t("hub.task.kept"), c)))
                .child(close_row(None, c, cx)),
            (_, Some(TaskRmError::Dirty)) => body
                .child(title(t("hub.task.dirty.title")))
                .child(muted(t("hub.task.dirty.lede"), c))
                .child(close_row(None, c, cx)),
            (_, Some(TaskRmError::HasChildren)) => {
                let terminals = button("hub-task-terminals", t("hub.task.terminals"), true, c)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.close_dialog(cx);
                        cx.emit(HubEvent::Close);
                    }));
                let close = button("hub-run-close", t("hub.run.close"), false, c)
                    .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx)));
                body.child(title(t("hub.task.children.title")))
                    .child(muted(t("hub.task.children.lede"), c))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .justify_end()
                            .child(close)
                            .child(terminals),
                    )
            }
            (_, Some(TaskRmError::Other(why))) => body
                .child(title(t("hub.run.failed")))
                .child(muted(why.clone(), c))
                .child(close_row(None, c, cx)),
        }
    }
}
