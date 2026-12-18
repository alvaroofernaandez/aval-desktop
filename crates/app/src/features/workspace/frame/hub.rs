//! The hub sheet (`hub.open`, `hub.open_<page>`): opens over the window, Esc closes
//! it and the focus goes back to the pane.

use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_backups::{Backup, Sandbox};
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, Focusable, Window};

use super::FrameView;
use crate::features::hub::backups::{self, BackupReads};
use crate::features::hub::maintenance::Kind;
use crate::features::hub::overview::{Card, Overview};
use crate::features::hub::reads::{self, Reads};
use crate::features::hub::runner::{self, Runner};
use crate::features::hub::shell::{HubEvent, HubView};
use aval_desktop_core::hub_run::Phase;

impl FrameView {
    /// The page of the open sheet; none while it is closed.
    pub fn hub_page(&self, cx: &gpui::App) -> Option<Page> {
        self.hub.as_ref().map(|v| v.read(cx).page)
    }

    /// What Resumen shows now; none while the sheet is closed.
    pub fn hub_overview(&self, cx: &gpui::App) -> Option<Overview> {
        self.hub.as_ref().map(|v| v.read(cx).overview.clone())
    }

    /// Replaces the reads the sheet reads with (tests fake it).
    pub fn set_hub_reads(&mut self, reads: Reads) {
        self.hub_reads = Some(reads);
    }

    /// Replaces the reads of Copias de seguridad (tests fake it).
    pub fn set_hub_backup_reads(&mut self, reads: BackupReads) {
        self.hub_backup_reads = Some(reads);
    }

    /// What Copias de seguridad shows now: the backups and the sandboxes.
    #[allow(clippy::type_complexity)]
    pub fn hub_backups(&self, cx: &gpui::App) -> Option<(Load<Vec<Backup>>, Load<Vec<Sandbox>>)> {
        let view = self.hub.as_ref()?.read(cx);
        Some((view.backups.list.clone(), view.backups.sandboxes.clone()))
    }

    /// Reintentar on the backups list (`sandboxes` for the other section).
    pub fn hub_retry_backups(&mut self, sandboxes: bool, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| match sandboxes {
                true => v.read_sandboxes(cx),
                false => v.read_backups(cx),
            });
        }
    }

    /// Replaces the runner the dialogs run with (tests fake it).
    pub fn set_hub_runner(&mut self, runner: Runner) {
        self.hub_runner = Some(runner);
    }

    /// The open maintenance dialog and its phase.
    pub fn hub_dialog(&self, cx: &gpui::App) -> Option<(Kind, Phase)> {
        let view = self.hub.as_ref()?.read(cx);
        view.dialog.as_ref().map(|d| (d.kind, d.phase.clone()))
    }

    pub fn hub_open_dialog(&mut self, kind: Kind, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_dialog(kind, cx));
        }
    }

    /// Pasar un .env al Llavero on `file` (the Secretos page is #47).
    pub fn hub_import_env(&mut self, file: &std::path::Path, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_import_env(file, cx));
        }
    }

    /// Aplicar `count` lecciones (the Notes y lecciones page is #51).
    pub fn hub_lessons(&mut self, count: usize, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_lessons(count, cx));
        }
    }

    /// Enviar `names` a Dokploy (the Secretos page is #47).
    pub fn hub_dokploy(
        &mut self,
        url: &str,
        app: &str,
        env: aval_desktop_core::hub_run::Env,
        names: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_dokploy(url, app, env, names, cx));
        }
    }

    /// The names the open dialog shows.
    pub fn hub_dialog_names(&self, cx: &gpui::App) -> Vec<String> {
        self.hub
            .as_ref()
            .map(|v| v.read(cx).dialog_names())
            .unwrap_or_default()
    }

    /// Reiniciar… (`reset`) or Eliminar… the environment at `index` of the open page.
    pub fn hub_sandbox(&mut self, index: usize, reset: bool, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| {
                if let Load::Ready(list) = v.backups.sandboxes.clone()
                    && let Some(s) = list.get(index)
                {
                    v.open_sandbox(s, reset, cx);
                }
            });
        }
    }

    /// The space folder the open sheet runs `dev reset` in.
    pub fn hub_set_folder(&mut self, folder: &std::path::Path, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, _| v.folder = Some(folder.into()));
        }
    }

    /// Restaurar… on backup `id` of the open Copias page.
    pub fn hub_restore(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_restore(id, cx));
        }
    }

    /// A key sent to the open dialog.
    pub fn hub_dialog_key(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.dialog_key(key, cx));
        }
    }

    /// Whether the open dialog's confirm button has the focus (not Cancelar).
    pub fn hub_confirm_focused(&self, cx: &gpui::App) -> Option<bool> {
        let view = self.hub.as_ref()?.read(cx);
        view.dialog.as_ref().map(|d| d.confirm_focused)
    }

    /// The dialog's confirm button.
    pub fn hub_confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.confirm(cx));
        }
    }

    pub fn hub_retry(&mut self, card: Card, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| {
                let reads = v.reads.clone();
                v.read(card, &reads, cx);
            });
        }
    }

    pub fn hub_open(&self) -> bool {
        self.hub.is_some()
    }

    /// Opens the sheet on `page`; a page that does not ship opens nothing.
    pub(super) fn open_hub(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if !page.built() {
            return;
        }
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| {
                v.show(page, cx);
            });
            return;
        }
        let theme = self.theme;
        // Only an absolute folder: core refuses a relative `cwd`.
        let space = self.model.space.clone().unwrap_or_default();
        let folder = Some(self.workspace_folder(&space)).filter(|f| f.starts_with('/'));
        let reads = self
            .hub_reads
            .clone()
            .unwrap_or_else(|| reads::real(self.review_socket.clone(), folder.clone()));
        let runner = self.hub_runner.clone().unwrap_or_else(runner::real);
        let backup_reads = (self.hub_backup_reads.clone()).unwrap_or_else(|| {
            backups::real(self.review_socket.clone(), Arc::new(backups::dev_ls_cli))
        });
        let view = cx.new(|cx| {
            let mut view = HubView::new(page, theme, reads, runner, cx);
            view.folder = folder.map(Into::into);
            view.backups.reads = backup_reads;
            view.show(page, cx);
            view
        });
        window.focus(&view.read(cx).focus_handle(cx), cx);
        cx.subscribe_in(&view, window, |this, _, _: &HubEvent, _, cx| {
            this.hub = None;
            this.focus_pending = true;
            cx.notify();
        })
        .detach();
        self.hub = Some(view);
        cx.notify();
    }

    pub(super) fn hub_view(&self) -> Option<Entity<HubView>> {
        self.hub.clone()
    }
}
