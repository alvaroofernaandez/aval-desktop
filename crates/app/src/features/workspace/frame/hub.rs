//! The hub sheet (`hub.open`, `hub.open_<page>`): opens over the window, Esc closes
//! it and the focus goes back to the pane.

use crate::features::hub::skills::{Probe, Receipt};
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_backups::{Backup, Sandbox};
use aval_desktop_core::hub_decks::{Preview, Row};
use aval_desktop_core::hub_memory::{Chip, Hit};
use aval_desktop_core::hub_skills::{Skills, Target, Tools};
use std::sync::Arc;

use gpui::{AppContext, Context, Entity, Focusable, Window};

use super::FrameView;
use crate::features::hub::backups::{self, BackupReads};
use crate::features::hub::decks::{self, DeckReads};
use crate::features::hub::maintenance::Kind;
use crate::features::hub::memory::{self, MemoryReads};
use crate::features::hub::notes::{self, NotesReads};
use crate::features::hub::overview::{Card, Overview};
use crate::features::hub::reads::{self, Reads};
use crate::features::hub::runner::{self, Runner};
use crate::features::hub::shell::{HubEvent, HubView};
use aval_desktop_core::hub_notes::{Kind as NoteKind, Lesson, Verdict};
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

    /// What Relay shows now; none while the sheet is closed.
    pub fn hub_relay(
        &self,
        cx: &gpui::App,
    ) -> Option<aval_desktop_core::hub::Load<aval_desktop_core::hub_relay::Relay>> {
        self.hub.as_ref().map(|v| v.read(cx).relay.clone())
    }

    /// Why the last Relay write failed.
    pub fn hub_relay_error(&self, cx: &gpui::App) -> Option<String> {
        self.hub
            .as_ref()
            .and_then(|v| v.read(cx).relay_error.clone())
    }

    /// The Estado button of Relay.
    pub fn hub_relay_write(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.relay_write(cx));
        }
    }

    /// The handoff note's switch of Relay.
    pub fn hub_relay_note(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.relay_note_toggle(cx));
        }
    }

    /// Reintentar on Relay.
    pub fn hub_read_relay(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.read_relay(cx));
        }
    }

    /// Replaces the reads the sheet reads with (tests fake it).
    pub fn set_hub_reads(&mut self, reads: Reads) {
        self.hub_reads = Some(reads);
    }

    /// Replaces the reads of Copias de seguridad (tests fake it).
    pub fn set_hub_backup_reads(&mut self, reads: BackupReads) {
        self.hub_backup_reads = Some(reads);
    }

    /// Replaces the reads of Notes y lecciones (tests fake it).
    pub fn set_hub_notes_reads(&mut self, reads: NotesReads) {
        self.hub_notes_reads = Some(reads);
    }

    /// What Notes y lecciones shows now: the notes.
    pub fn hub_notes(&self, cx: &gpui::App) -> Option<Load<aval_desktop_core::hub_notes::Notes>> {
        Some(self.hub.as_ref()?.read(cx).notes.list.clone())
    }

    /// The lessons Notes y lecciones shows now.
    pub fn hub_notes_lessons(&self, cx: &gpui::App) -> Option<Load<Vec<Lesson>>> {
        Some(self.hub.as_ref()?.read(cx).notes.lessons.clone())
    }

    /// The lesson opened, by name.
    pub fn hub_open_lesson(&self, cx: &gpui::App) -> Option<String> {
        self.hub.as_ref()?.read(cx).notes.open.clone()
    }

    /// Clicks the lesson `name`.
    pub fn hub_toggle_lesson(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.toggle_lesson(name, cx));
        }
    }

    /// Types `command` in the test of lesson `name` and presses Probar.
    pub fn hub_test_lesson(&mut self, name: &str, command: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| {
                (v.notes.open, v.notes.test_text) = (Some(name.to_string()), command.to_string());
                v.test_lesson(cx);
            });
        }
    }

    /// What the last test said.
    pub fn hub_lesson_verdict(&self, cx: &gpui::App) -> Option<Verdict> {
        self.hub.as_ref()?.read(cx).notes.verdict.clone()
    }

    /// How many lessons Insights proposed; none until it answered.
    pub fn hub_proposed(&self, cx: &gpui::App) -> Option<usize> {
        self.hub.as_ref()?.read(cx).notes.proposed
    }

    /// The folder the space's CLI jobs run in.
    pub fn hub_folder(&self, cx: &gpui::App) -> Option<std::path::PathBuf> {
        self.hub.as_ref()?.read(cx).folder.clone()
    }

    /// Where the open dialog's job runs.
    pub fn hub_dialog_cwd(&self, cx: &gpui::App) -> Option<std::path::PathBuf> {
        self.hub
            .as_ref()?
            .read(cx)
            .dialog
            .as_ref()?
            .job
            .as_ref()?
            .cwd
            .clone()
    }

    /// Revisar on the Insights banner.
    pub fn hub_review_lessons(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.review_lessons(cx));
        }
    }

    /// Types `text` in the form as `kind` and presses Añadir.
    pub fn hub_notes_add(&mut self, kind: NoteKind, text: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| {
                (v.notes.kind, v.notes.text) = (kind, text.to_string());
                v.notes_submit(cx);
            });
        }
    }

    /// Why the last Añadir saved nothing.
    pub fn hub_notes_error(&self, cx: &gpui::App) -> Option<String> {
        self.hub.as_ref()?.read(cx).notes.error.clone()
    }

    /// Reintentar on the notes.
    pub fn hub_retry_notes(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.read_notes(cx));
        }
    }

    /// What Skills y herramientas shows now: the two lists.
    #[allow(clippy::type_complexity)]
    pub fn hub_skills(&self, cx: &gpui::App) -> Option<(Load<Skills>, Load<Tools>)> {
        let view = self.hub.as_ref()?.read(cx);
        Some((view.skills.skills.clone(), view.skills.tools.clone()))
    }

    /// The switch of a skill or tool.
    pub fn hub_skill_toggle(&mut self, target: Target, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.toggle_skill(target, cx));
        }
    }

    /// The confirm button of the "¿Desactivar X?" preview.
    pub fn hub_skill_confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.confirm_skill(cx));
        }
    }

    /// The Cancelar button of the preview.
    pub fn hub_skill_cancel(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.cancel_skill(cx));
        }
    }

    /// Comprobar costes.
    pub fn hub_probe_costs(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.probe_costs(cx));
        }
    }

    /// The preview open on Skills y herramientas, the line under the table and the probe.
    pub fn hub_skill_state(
        &self,
        cx: &gpui::App,
    ) -> Option<(Option<Target>, Option<Receipt>, Probe)> {
        let page = &self.hub.as_ref()?.read(cx).skills;
        Some((page.pending.clone(), page.receipt.clone(), page.probe))
    }

    /// Reintentar on Skills y herramientas.
    pub fn hub_retry_skills(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.read_skills(cx));
        }
    }

    /// Replaces the reads of Decks (tests fake it).
    pub fn set_hub_deck_reads(&mut self, reads: DeckReads) {
        self.hub_deck_reads = Some(reads);
    }

    /// Replaces the search of Memoria (tests fake it).
    pub fn set_hub_memory_reads(&mut self, reads: MemoryReads) {
        self.hub_memory_reads = Some(reads);
    }

    /// What Memoria shows now: the query, the chip, the answer and the open result.
    pub fn hub_memory(&self, cx: &gpui::App) -> Option<(String, Chip, Load<Vec<Hit>>, usize)> {
        let m = &self.hub.as_ref()?.read(cx).memory;
        Some((m.query.clone(), m.chip, m.results.clone(), m.open))
    }

    /// What core said about its memory store when Memoria opened.
    pub fn hub_memory_backend(&self, cx: &gpui::App) -> Option<memory::Backend> {
        Some(self.hub.as_ref()?.read(cx).memory.backend.clone())
    }

    /// Types `text` into the Memoria field.
    pub fn hub_memory_type(&mut self, text: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.memory_type(text, cx));
        }
    }

    pub fn hub_memory_chip(&mut self, chip: Chip, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.memory_pick_chip(chip, cx));
        }
    }

    pub fn hub_memory_open(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.memory_open(index, cx));
        }
    }

    /// Copiar on the open result.
    pub fn hub_memory_copy(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.memory_copy(cx));
        }
    }

    /// Reintentar on the Memoria search.
    pub fn hub_memory_retry(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.memory_search(cx));
        }
    }

    /// What Decks shows now: the plans and the one picked.
    pub fn hub_decks(&self, cx: &gpui::App) -> Option<(Load<Vec<Row>>, usize)> {
        let view = self.hub.as_ref()?.read(cx);
        Some((view.decks.rows.clone(), view.decks.picked))
    }

    /// Picks the plan at `index` of the Decks list.
    pub fn hub_pick_plan(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.pick_plan(index, cx));
        }
    }

    /// The slides Decks read for the picked plan, and the slide shown; none without a built deck.
    pub fn hub_preview(&self, cx: &gpui::App) -> Option<(Load<Preview>, usize)> {
        let decks = &self.hub.as_ref()?.read(cx).decks;
        Some((decks.slides.as_ref()?.1.clone(), decks.slide))
    }

    /// Picks a thumbnail of the Decks preview.
    pub fn hub_pick_slide(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.pick_slide(index, cx));
        }
    }

    /// Shows the Deck, Revisar or Crear tab of Decks.
    pub fn hub_pick_deck_tab(
        &mut self,
        tab: crate::features::hub::decks::DeckTab,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.pick_deck_tab(tab, cx));
        }
    }

    /// The problems Revisar read for the picked plan.
    pub fn hub_check(
        &self,
        cx: &gpui::App,
    ) -> Option<Load<Vec<aval_desktop_core::hub_decks::Problem>>> {
        Some(self.hub.as_ref()?.read(cx).decks.check.as_ref()?.1.clone())
    }

    /// The build Crear started, and how far it got.
    pub fn hub_build(&self, cx: &gpui::App) -> Option<aval_desktop_core::hub_decks::Build> {
        self.hub.as_ref()?.read(cx).decks.build.clone()
    }

    /// "Ir a la N" of a problem in Revisar.
    pub fn hub_jump_to_slide(&mut self, slide: u32, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.jump_to_slide(slide, cx));
        }
    }

    /// The tab Decks shows.
    pub fn hub_deck_tab(&self, cx: &gpui::App) -> Option<crate::features::hub::decks::DeckTab> {
        Some(self.hub.as_ref()?.read(cx).decks.tab)
    }

    /// Abrir PDF of the picked plan.
    pub fn hub_open_pdf(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_pdf(cx));
        }
    }

    /// Rehacer / Crear el deck of the picked plan.
    pub fn hub_build_deck(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.build_deck(cx));
        }
    }

    /// Revisar the spec of the picked plan.
    pub fn hub_check_deck(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.check_deck(cx));
        }
    }

    /// Reintentar on the Decks read.
    pub fn hub_retry_decks(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.read_decks(cx));
        }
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

    /// A level button of Guard (tests press it; the page does too).
    pub fn hub_pick_level(
        &mut self,
        rule: &str,
        to: aval_desktop_core::hub_guard::Level,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.pick_level(rule, to, cx));
        }
    }

    /// A button of Nivel de cuidado (tests press it; the page does too).
    pub fn hub_pick_preset(
        &mut self,
        to: aval_desktop_core::hub_guard::Preset,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.pick_preset(to, cx));
        }
    }

    pub fn hub_focus_probe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            window.focus(&view.read(cx).probe.focus.clone(), cx);
        }
    }

    /// The command typed in Probar un comando and what guard would do with it.
    pub fn hub_probe(
        &self,
        cx: &gpui::App,
    ) -> Option<(
        String,
        Option<aval_desktop_core::hub::Load<aval_desktop_core::hub_guard::Verdict>>,
    )> {
        let probe = &self.hub.as_ref()?.read(cx).probe;
        Some((probe.command.clone(), probe.result.clone()))
    }

    /// What Guard shows now and the receipt of its last write.
    pub fn hub_guard(
        &self,
        cx: &gpui::App,
    ) -> Option<(
        aval_desktop_core::hub::Load<aval_desktop_core::hub_guard::Policy>,
        Option<aval_desktop_core::hub_guard::Level>,
    )> {
        let v = self.hub.as_ref()?.read(cx);
        Some((v.guard.clone(), v.guard_receipt))
    }

    /// What Secretos shows now.
    pub fn hub_secrets(
        &self,
        cx: &gpui::App,
    ) -> Option<aval_desktop_core::hub::Load<aval_desktop_core::hub_secrets::Secrets>> {
        Some(self.hub.as_ref()?.read(cx).secrets.clone())
    }

    /// Generar on `name` (the button of its row).
    pub fn hub_gen(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_gen(name, cx));
        }
    }

    /// A no-undo dialog (delete a secret, reset or remove a sandbox, uninstall, restore).
    pub fn hub_destroy(
        &mut self,
        what: aval_desktop_core::hub_destroy::Destroy,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_destroy(what, cx));
        }
    }

    /// What the dialog of `what` lists about it, label and value.
    pub fn hub_destroy_rows(
        &self,
        what: &aval_desktop_core::hub_destroy::Destroy,
        cx: &gpui::App,
    ) -> Vec<(String, String)> {
        let view = self.hub.as_ref().map(|v| v.read(cx));
        view.map(|v| v.destroy_rows(what)).unwrap_or_default()
    }

    /// Eliminar the copy of `task` (the copies page opens it).
    pub fn hub_task_rm(
        &mut self,
        task: aval_desktop_protocol::types::TaskInfo,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.hub {
            view.update(cx, |v, cx| v.open_task_rm(task, cx));
        }
    }

    /// What `task.rm` answered to the open dialog, and whether the branch was kept.
    pub fn hub_task_result(
        &self,
        cx: &gpui::App,
    ) -> Option<(Option<crate::features::hub::reads::TaskRmError>, bool)> {
        self.hub.as_ref()?.read(cx).task_result()
    }

    /// Whether the safe button of the open dialog holds the focus.
    pub fn hub_cancel_focused(&self, window: &Window, cx: &gpui::App) -> bool {
        let view = self.hub.as_ref().map(|v| v.read(cx));
        view.is_some_and(|v| v.cancel.is_focused(window))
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
            view.update(cx, |v, cx| v.show(page, cx));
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
        let notes_reads = (self.hub_notes_reads.clone())
            .unwrap_or_else(|| notes::real(self.review_socket.clone(), folder.clone()));
        let deck_reads = (self.hub_deck_reads.clone())
            .unwrap_or_else(|| decks::real(self.review_socket.clone(), folder.clone()));
        let memory_reads = (self.hub_memory_reads.clone())
            .unwrap_or_else(|| memory::real(self.review_socket.clone()));
        let view = cx.new(|cx| {
            let mut view = HubView::new(page, theme, reads, runner, cx);
            view.memory.reads = memory_reads;
            view.folder = folder.map(Into::into);
            view.backups.reads = backup_reads;
            view.notes.reads = notes_reads;
            view.decks.reads = deck_reads;
            view.show(page, cx);
            view
        });
        window.focus(&view.read(cx).focus_handle(cx), cx);
        cx.subscribe_in(&view, window, |this, _, ev: &HubEvent, _, cx| {
            this.hub = None;
            this.focus_pending = true;
            if let HubEvent::Terminal(id) = ev {
                this.show_terminal(id, cx);
            }
            // Relay may have been paused there.
            this.read_relay(cx);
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
