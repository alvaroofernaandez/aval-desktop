//! The no-undo dialogs of ModalsDestructive (#47): delete a secret, reset or remove a test
//! environment, uninstall, restore a copy. Each asks first with Cancelar focused; the CLI
//! runs only after the confirm. The pages that open the last three are #48 and Ajustes.

use aval_desktop_core::hub_backups::Sandbox;
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::hub_run::Phase;
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*};

use super::super::runner::Job;
use super::super::shell::HubView;
use super::{Dialog, Kind, close_row, details, mono, muted, title};
use crate::theme::colors::Colors;

impl HubView {
    /// Opens the dialog of `what`, with Cancelar focused.
    pub fn open_destroy(&mut self, what: Destroy, cx: &mut Context<Self>) {
        let job = Job::tty(what.args());
        // `aval dev reset` needs the repo: the environments run in the space's folder.
        let job = match (&what, &self.folder) {
            (Destroy::SandboxReset(_) | Destroy::SandboxRemove(_), Some(folder)) => job.cwd(folder),
            _ => job,
        };
        self.open_with(Kind::Destroy, Default::default(), job, cx);
        if let Some(d) = &mut self.dialog {
            d.destroy = Some(what);
        }
        self.focus_cancel = true;
    }

    /// Reiniciar… (`reset`) or Eliminar… the environment `s`.
    pub fn open_sandbox(&mut self, s: &Sandbox, reset: bool, cx: &mut Context<Self>) {
        let name = s.name.clone();
        self.open_destroy(
            match reset {
                true => Destroy::SandboxReset(name),
                false => Destroy::SandboxRemove(name),
            },
            cx,
        );
    }

    /// After exit 0: the page lists that the destruction changed are read again.
    pub(super) fn reread_destroyed(&mut self, cx: &mut Context<Self>) {
        match self.dialog.as_ref().and_then(|d| d.destroy.as_ref()) {
            Some(Destroy::Restore(_)) => self.read_backups(cx),
            Some(Destroy::SandboxReset(_) | Destroy::SandboxRemove(_)) => self.read_sandboxes(cx),
            _ => {}
        }
    }

    /// The secret that was deleted, when the open dialog is that one.
    pub(super) fn deleted_secret(&self) -> bool {
        let what = self.dialog.as_ref().and_then(|d| d.destroy.as_ref());
        matches!(what, Some(Destroy::Secret(_)))
    }

    pub(super) fn destroy_preview(
        &self,
        body: Div,
        d: &Dialog,
        what: &Destroy,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let stem = what.stem();
        let key = |part: &str| format!("hub.destroy.{stem}.{part}");
        let target = [("name", what.target())];
        let body = body
            .child(title(t_with(&key("title"), &target)))
            .child(muted(t_with(&key("lede"), &target), c));
        let body = match &d.restore {
            Some(info) => self.restore_contents(body, info, c),
            None => body,
        };
        body.child(div().text_color(c.fail).child(t("hub.destroy.undo")))
            .child(mono(format!("aval {}", what.args().join(" ")), c))
            .child(self.safe_buttons(t(&key("ok")), true, true, c, cx))
    }

    /// What a kept Destroy says when it worked: Copia restaurada, Entorno reiniciado…
    pub(super) fn destroy_done(
        &self,
        body: Div,
        d: &Dialog,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let output = match &d.phase {
            Phase::Done(out) => out.output(),
            _ => String::new(),
        };
        let body = match &d.destroy {
            Some(Destroy::Restore(_)) => body
                .child(title(t("hub.restore.done")))
                .child(muted(t("hub.restore.done_note"), c)),
            Some(what) => {
                let key = match what {
                    Destroy::SandboxReset(_) => "hub.sandbox.reset.done",
                    _ => "hub.sandbox.remove.done",
                };
                body.child(title(t_with(key, &[("name", what.target())])))
            }
            None => body,
        };
        body.child(details(&output, d.details, c, cx))
            .child(close_row(None, c, cx))
    }
}
