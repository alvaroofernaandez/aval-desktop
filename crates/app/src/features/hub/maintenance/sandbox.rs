//! Reiniciar… and Eliminar… of a test environment: `aval dev reset|rm --name=N`,
//! run in the space's folder (dev reset needs the repo). Both are destructive, so
//! Cancelar has the focus, as in Restaurar.

use aval_desktop_core::hub_backups::{Sandbox, dev_reset, dev_rm};
use aval_desktop_core::hub_run::Phase;
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, prelude::*};

use super::super::runner::Job;
use super::super::shell::HubView;
use super::{Dialog, Kind, close_row, details, muted, ringed, title};
use crate::theme::colors::Colors;

impl HubView {
    /// Reiniciar… (`reset`) or Eliminar… the environment `s`.
    pub fn open_sandbox(&mut self, s: &Sandbox, reset: bool, cx: &mut Context<Self>) {
        let (kind, args) = match reset {
            true => (Kind::ResetSandbox, dev_reset(&s.name)),
            false => (Kind::RemoveSandbox, dev_rm(&s.name)),
        };
        let job = Job::tty(args);
        let job = match &self.folder {
            Some(folder) => job.cwd(folder),
            None => job,
        };
        self.open_with(kind, Default::default(), job, cx);
        if let Some(d) = &mut self.dialog {
            d.sandbox = Some(s.clone());
        }
    }

    pub(super) fn sandbox_preview(
        &self,
        body: Div,
        d: &Dialog,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(s) = &d.sandbox else { return body };
        let key = |tail: &str| match d.kind {
            Kind::ResetSandbox => format!("hub.sandbox.reset.{tail}"),
            _ => format!("hub.sandbox.remove.{tail}"),
        };
        let vars = [("name", s.name.as_str()), ("root", s.root.as_str())];
        body.child(title(t_with(&key("title"), &vars)))
            .child(muted(t_with(&key("lede"), &vars), c))
            .child(ringed(t(&key("confirm")), Some(d.confirm_focused), c, cx))
    }

    pub(super) fn sandbox_done(
        &self,
        body: Div,
        d: &Dialog,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let name = d.sandbox.as_ref().map(|s| s.name.as_str()).unwrap_or("");
        let key = match d.kind {
            Kind::ResetSandbox => "hub.sandbox.reset.done",
            _ => "hub.sandbox.remove.done",
        };
        let output = match &d.phase {
            Phase::Done(out) => out.output(),
            _ => String::new(),
        };
        body.child(title(t_with(key, &[("name", name)])))
            .child(details(&output, d.details, c, cx))
            .child(close_row(None, c, cx))
    }
}
