//! The dialogs of ModalsDestructive (#47): delete a secret, reset or remove a test
//! environment, uninstall, restore a copy. Each asks first with Cancelar focused; the CLI
//! runs only after the confirm. The pages that open the last three are #48 and Ajustes.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_backups::Sandbox;
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::hub_guard::tilde;
use aval_desktop_core::hub_run::{Env, Phase};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*, px};

use super::super::runner::Job;
use super::super::secrets::env_label;
use super::super::shell::HubView;
use super::ask::row;
use super::{Dialog, Kind, close_row, details, muted, title};
use crate::assets::Icon;
use crate::features::dialogs::view::{Look, Safety, heading, safety, tile};
use crate::theme::colors::Colors;

/// Where this system keeps the secrets.
fn store() -> String {
    t(match cfg!(target_os = "macos") {
        true => "hub.destroy.store.macos",
        false => "hub.destroy.store.other",
    })
}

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

    /// What the dialog says about its target, label and value; a fact aval does not know is
    /// not listed.
    pub fn destroy_rows(&self, what: &Destroy) -> Vec<(String, String)> {
        let fact = |label: &str, value: &str| (t(&format!("hub.destroy.{label}")), value.into());
        match what {
            Destroy::Secret(name) => vec![
                fact("name", name),
                fact("stored_in", &store()),
                fact("env", &env_label(self.secret_env(name))),
            ],
            Destroy::SandboxReset(name) | Destroy::SandboxRemove(name) => {
                let found = match &self.backups.sandboxes {
                    Load::Ready(all) => all.iter().find(|s| s.name == *name),
                    _ => None,
                };
                let home = std::env::var("HOME").unwrap_or_default();
                let folder = found.map(|s| fact("folder", &tilde(&s.root, &home)));
                [fact("env", name)].into_iter().chain(folder).collect()
            }
            Destroy::Uninstall | Destroy::Restore(_) => vec![],
        }
    }

    pub(super) fn destroy_preview(
        &self,
        body: Div,
        d: &Dialog,
        what: &Destroy,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let icon = match what {
            Destroy::Restore(id) => {
                return self.restore_preview(body, id, d.restore.as_ref(), c, cx);
            }
            Destroy::Secret(_) => Icon::KeyRound,
            Destroy::SandboxReset(_) => Icon::Box,
            Destroy::SandboxRemove(_) | Destroy::Uninstall => Icon::Trash2,
        };
        let secret = matches!(what, Destroy::Secret(_));
        let key = |part: &str| format!("hub.destroy.{}.{part}", what.stem());
        let title = t_with(&key("title"), &[("name", what.target())]);
        let lede = match what {
            Destroy::Secret(name) => match self.secret_env(name) {
                Some(env) => {
                    let env = env_label(Some(env));
                    t_with(&key("lede"), &[("store", &store()), ("env", &env)])
                }
                None => t_with(&key("lede.all"), &[("store", &store())]),
            },
            _ => t(&key("lede")),
        };
        let mut rows = div().flex().flex_col().gap(px(4.));
        for (label, value) in self.destroy_rows(what) {
            rows = rows.child(row(&label, &value, c));
        }
        if secret {
            let hidden = row(&t("hub.destroy.value"), &t("hub.destroy.hidden"), c);
            rows = rows.child(hidden.text_color(c.muted));
        }
        let safe = t(&key("safe"));
        let safe = match what.undoable() {
            true => Safety::Undoable(safe),
            false => Safety::Irreversible(safe),
        };
        let uninstall = *what == Destroy::Uninstall;
        // The board's icon makes a one-line safety note 19 px high.
        let safe = safety(&safe, c).text_color(c.fg).gap(px(6.)).min_h(px(19.));
        body.child(heading(tile(icon, c.fail, c.fail_bg), &title, &lede, c))
            .when(!uninstall, |b| b.child(rows))
            .child(t(&key("text")))
            .when(uninstall, |b| b.child(muted(t(&key("kept")), c)))
            .child(safe)
            .child(self.ask_footer(&t(&key("ok")), Look::Danger, c, cx))
    }

    /// The only environment `name` is for; none is every one.
    fn secret_env(&self, name: &str) -> Option<Env> {
        match &self.secrets {
            Load::Ready(s) => s.only_env(name),
            _ => None,
        }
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
