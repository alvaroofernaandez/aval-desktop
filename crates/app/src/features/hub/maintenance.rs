//! The maintenance dialogs of ModalsMaintenance (#46), drawn over the sheet. Each
//! goes preview, in progress, result: the confirm runs its command in the runner,
//! exit 0 reads the page's cards again, any other exit shows Falló and the output.

use aval_desktop_core::hub::{Load, Status, fixable};
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::hub_guard;
use aval_desktop_core::hub_run::{self, InitPlan, Phase, UpdateOp, UpdateResult, parse_update};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};

use super::overview::Card;
use super::reads::Update;
use super::runner::Job;
use super::shell::HubView;
use crate::theme::colors::Colors;

mod ask;
mod destroy;
mod guard;
mod project;
mod restore;
mod secrets;
mod task;

const MONO: &str = "JetBrains Mono";

/// Which dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Reparar: `aval doctor --fix`.
    Repair,
    /// Actualizar: `aval update --channel …`.
    Update,
    /// «Volver a …»: `aval update --rollback`.
    Rollback,
    /// Preparar: `aval init --dry-run`, then `aval init` with the yes.
    Init,
    /// Aplicar ajustes: `aval sync`, inline in Resumen.
    Sync,
    /// Pasar un .env al Llavero: `aval secrets import FILE`.
    ImportEnv,
    /// Aplicar lecciones: `aval insights --apply` with the yes.
    Lessons,
    /// Enviar secretos a Dokploy: `aval secrets push dokploy`.
    Dokploy,
    /// A Guard level change: the CLI write `hub_guard::level_args`.
    Guard,
    /// Generar: `aval secrets gen NAME`, run at once.
    Secret,
    /// A no-undo action of `hub_destroy`: Cancelar has the focus.
    Destroy,
    /// Eliminar la copia de una tarea: `task.rm` over the socket.
    TaskRm,
    /// Rehacer / Crear el deck: `aval deck build`, rereads the decks on exit 0.
    DeckBuild,
    /// Revisar: `aval deck check`; its output is shown as it is.
    DeckCheck,
}

impl Kind {
    /// The cards read again after exit 0.
    fn rereads(self) -> &'static [Card] {
        match self {
            Kind::Repair => &[Card::Doctor],
            Kind::Update | Kind::Rollback => &[Card::Version, Card::Doctor],
            Kind::Init
            | Kind::ImportEnv
            | Kind::Lessons
            | Kind::Dokploy
            | Kind::Guard
            | Kind::Secret
            | Kind::Destroy
            | Kind::TaskRm
            | Kind::DeckBuild
            | Kind::DeckCheck => &[],
            Kind::Sync => &[Card::Doctor, Card::Hooks],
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
    /// Preparar's dry run.
    plan: Load<InitPlan>,
    /// What a secrets or lessons dialog was opened with.
    extra: secrets::Extra,
    /// The job it was opened with, if not its kind's own.
    pub job: Option<Job>,
    /// What Restaurar names it will overwrite.
    restore: Option<restore::Info>,
    /// The Guard level change this dialog confirms.
    guard: Option<hub_guard::Plan>,
    /// The Guard preset change this dialog confirms.
    preset: Option<hub_guard::PresetPlan>,
    /// The destruction a Destroy dialog confirms.
    destroy: Option<Destroy>,
    /// The copy a TaskRm dialog removes, and what core answered.
    task: Option<task::Copy>,
}

impl Dialog {
    /// What a Guard dialog does to how much guard watches, level or preset.
    fn change(&self) -> Option<hub_guard::Change> {
        let level = self.guard.as_ref().map(|p| p.change);
        level.or(self.preset.as_ref().map(|p| p.change))
    }
}

/// A Destroy whose result stays on screen: Restaurar and the environments say what they did;
/// the others close at exit 0.
fn keeps_result(what: &Destroy) -> bool {
    !matches!(what, Destroy::Secret(_) | Destroy::Uninstall)
}

/// `key` with `{count}`, or its `.one` form for one.
pub(super) fn counted(key: &str, n: usize) -> String {
    let n_text = n.to_string();
    match n {
        1 => t_with(&format!("{key}.one"), &[("count", &n_text)]),
        _ => t_with(key, &[("count", &n_text)]),
    }
}

/// What the Versión card knows: installed, newer and channel.
struct Versions {
    installed: String,
    latest: String,
    channel: String,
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
            plan: Load::Loading,
            extra: secrets::Extra::default(),
            job: None,
            restore: None,
            guard: None,
            preset: None,
            destroy: None,
            task: None,
        });
        if kind == Kind::Init {
            self.preview_init(cx);
        }
        cx.notify();
    }

    /// Opens `kind` with what its page knows and the job its confirm runs.
    fn open_with(&mut self, kind: Kind, extra: secrets::Extra, job: Job, cx: &mut Context<Self>) {
        self.open_dialog(kind, cx);
        if let Some(d) = &mut self.dialog {
            (d.extra, d.job) = (extra, Some(job));
        }
    }

    /// Runs `args` in the space folder at once, as a Tty job (Rehacer, Crear, Revisar).
    pub(super) fn run_deck_job(&mut self, kind: Kind, args: Vec<String>, cx: &mut Context<Self>) {
        let job = Job::tty(args);
        let job = match &self.folder {
            Some(folder) => job.cwd(folder),
            None => job,
        };
        self.open_with(kind, secrets::Extra::default(), job, cx);
        self.confirm(cx);
    }

    /// Opens `kind` and runs it at once (Volver a, Reintentar).
    fn run_now(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.open_dialog(kind, cx);
        self.confirm(cx);
    }

    /// Closes the dialog; a running one stays until its command ends.
    pub fn close_dialog(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.dialog.as_ref().map(|d| &d.phase), Some(Phase::Running)) {
            self.dialog = None;
            cx.notify();
        }
    }

    fn versions(&self) -> Versions {
        let mut v = Versions {
            installed: String::new(),
            latest: String::new(),
            channel: String::new(),
        };
        if let Load::Ready(card) = &self.overview.version {
            v.installed = card.version.clone();
            if let Update::Known {
                latest, channel, ..
            } = &card.update
            {
                v.latest = latest.clone().unwrap_or_default();
                v.channel = channel.clone();
            }
        }
        v
    }

    fn job(&self, kind: Kind) -> Job {
        let channel = self.versions().channel;
        let channel = if channel.is_empty() {
            "stable"
        } else {
            &channel
        };
        match kind {
            Kind::Repair => Job::tty(hub_run::repair()),
            Kind::Update => Job::tty(hub_run::update(UpdateOp::Install, channel)),
            Kind::Rollback => Job::tty(hub_run::update(UpdateOp::Rollback, channel)),
            Kind::Init => {
                let job = Job::tty(hub_run::init(false)).answer("y\n");
                match &self.folder {
                    Some(folder) => job.cwd(folder),
                    None => job,
                }
            }
            Kind::Sync => Job::plain(hub_run::sync()),
            // These carry the job they were opened with.
            Kind::ImportEnv
            | Kind::Lessons
            | Kind::Dokploy
            | Kind::Guard
            | Kind::Secret
            | Kind::Destroy
            | Kind::TaskRm
            | Kind::DeckBuild
            | Kind::DeckCheck => Job::plain(Vec::new()),
        }
    }

    /// The confirm button: runs the dialog's command off the UI thread.
    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(kind) = self.dialog.as_ref().map(|d| d.kind) else {
            return;
        };
        let job = match self.dialog.as_ref().and_then(|d| d.job.clone()) {
            Some(job) => job,
            None => self.job(kind),
        };
        let ready = |d: &&mut Dialog| d.kind != Kind::Init || matches!(d.plan, Load::Ready(_));
        if kind == Kind::TaskRm {
            return self.confirm_task(cx);
        }
        let preview = |d: &&mut Dialog| d.phase == Phase::Preview;
        if self.guard_blocked() {
            return;
        }
        let Some(dialog) = self.dialog.as_mut().filter(preview).filter(ready) else {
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
        if dialog.phase.rereads() && dialog.kind == Kind::Guard {
            return self.guard_done(cx);
        }
        let (kind, rereads) = (dialog.kind, dialog.phase.rereads());
        if rereads && kind == Kind::DeckBuild {
            self.read_decks(cx);
        }
        let deleted = self.deleted_secret();
        let keeps = self
            .dialog
            .as_ref()
            .and_then(|d| d.destroy.as_ref())
            .is_some_and(keeps_result);
        if rereads && (kind == Kind::Secret || (kind == Kind::Destroy && !keeps)) {
            self.dialog = None;
        }
        if rereads && (deleted || matches!(kind, Kind::Secret | Kind::ImportEnv | Kind::Dokploy)) {
            self.read_secrets(cx);
        }
        let Some(dialog) = &self.dialog else {
            return cx.notify();
        };
        if dialog.phase.rereads() {
            let reads = self.reads.clone();
            for &card in kind.rereads() {
                self.read(card, &reads, cx);
            }
            self.reread_destroyed(cx);
        }
        cx.notify();
    }

    /// The open dialog over the sheet, with its own scrim.
    pub(super) fn dialog_layer(&self, c: &'static Colors, cx: &mut Context<Self>) -> Option<Div> {
        let dialog = self.dialog.as_ref().filter(|d| d.kind != Kind::Sync)?;
        let asks = dialog.destroy.is_some() || dialog.task.is_some();
        let card = div()
            .id("hub-dialog")
            .occlude()
            .role(match (dialog.change(), &dialog.destroy, dialog.kind) {
                (Some(hub_guard::Change::Loosen), ..) | (_, Some(_), _) => Role::AlertDialog,
                // Core's answer asks nothing.
                (.., Kind::TaskRm) if dialog.phase == Phase::Preview => Role::AlertDialog,
                _ => Role::Dialog,
            })
            .w(px(match (dialog.kind, &dialog.destroy) {
                (Kind::Repair, _) | (_, Some(Destroy::Uninstall)) => 640.,
                _ => 520.,
            }))
            // ModalsDestructive draws a tighter card than ModalsMaintenance.
            .p(px(if asks { 20. } else { 24. }))
            .when(asks, |card| card.line_height(px(20.)))
            .flex()
            .flex_col()
            .gap(px(12.))
            .rounded(px(if asks { 12. } else { 14. }))
            .border_1()
            .border_color(if asks { c.border } else { c.strong })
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
            (Phase::Preview, Kind::Guard) => match (&d.guard, &d.preset) {
                (Some(plan), _) => self.guard_preview(body, plan, c, cx),
                (_, Some(plan)) => self.preset_preview(body, plan, c, cx),
                _ => body,
            },
            (_, Kind::TaskRm) if d.task.is_some() => self.task_body(body, d, c, cx),
            (Phase::Preview, Kind::Destroy) => match &d.destroy {
                Some(what) => self.destroy_preview(body, d, what, c, cx),
                None => body,
            },
            (Phase::Done(_), Kind::Destroy) if d.destroy.as_ref().is_some_and(keeps_result) => {
                self.destroy_done(body, d, c, cx)
            }
            (Phase::Running, Kind::DeckBuild | Kind::DeckCheck) => {
                body.child(title(t("hub.decks.running")))
            }
            (Phase::Done(out), Kind::DeckBuild | Kind::DeckCheck) => body
                .child(title(t(match d.kind {
                    Kind::DeckBuild => "hub.decks.built_title",
                    _ => "hub.decks.review_title",
                })))
                .child(mono(out.output(), c))
                .child(close_row(None, c, cx)),
            (Phase::Running, Kind::Secret) => body.child(title(t("hub.secrets.generating"))),
            (Phase::Running, Kind::Guard) => body.child(title(t("hub.guard.saving"))),
            (Phase::Preview | Phase::Running | Phase::Done(_), Kind::Init) => {
                self.init_body(body, d, c, cx)
            }
            (Phase::Preview, Kind::ImportEnv | Kind::Lessons | Kind::Dokploy) => {
                self.secrets_preview(body, d, c, cx)
            }
            (Phase::Done(_), Kind::ImportEnv | Kind::Lessons | Kind::Dokploy) => {
                self.secrets_done(body, c, cx)
            }
            (Phase::Preview, Kind::Repair) => {
                let (fix, total) = (d.fixes.to_string(), self.checks_len());
                let lede = t_with("hub.repair.lede", &[("fixable", &fix), ("total", &total)]);
                body.child(title(counted("hub.repair.title", d.fixes)))
                    .child(muted(lede, c))
                    .child(self.repair_rows(c))
                    .child(muted(t("hub.repair.note"), c))
                    .child(buttons(counted("hub.repair.confirm", d.fixes), c, cx))
            }
            (Phase::Preview, _) => self.update_preview(body, c, cx),
            (Phase::Running, kind) => body
                .child(title(match kind {
                    Kind::Repair => t("hub.repair.running"),
                    _ => t("hub.update.confirm"),
                }))
                .children((kind == Kind::Repair).then(|| self.repair_steps(c)))
                .child(
                    div().flex().justify_end().child(
                        button("hub-run-cancel", t("hub.run.cancel"), false, c).opacity(0.5),
                    ),
                ),
            (Phase::Done(_), Kind::Repair) => body
                .child(title(counted("hub.repair.done", d.fixes)))
                .child(close_row(None, c, cx)),
            (Phase::Done(out) | Phase::Failed(out), _) => {
                self.result(body, d, &out.output(), c, cx)
            }
        }
    }

    fn update_preview(&self, body: Div, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let v = self.versions();
        let channel = match v.channel.as_str() {
            "" | "stable" => t("hub.update.stable"),
            other => other.to_string(),
        };
        let aval = |version: &str| t_with("hub.update.aval", &[("version", version)]);
        body.child(title(t_with("hub.update.title", &[("version", &v.latest)])))
            .child(muted(t("hub.update.lede"), c))
            .child(field(t("hub.update.channel"), channel, c))
            .child(field(t("hub.update.installed"), aval(&v.installed), c))
            .child(field(t("hub.update.latest"), aval(&v.latest), c))
            .child(muted(t("hub.update.note"), c))
            .child(buttons(t("hub.update.confirm"), c, cx))
    }

    /// What a run said: the update variants by its output, else Falló.
    fn result(
        &self,
        body: Div,
        d: &Dialog,
        output: &str,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let v = self.versions();
        let failed = matches!(d.phase, Phase::Failed(_));
        let with = |key, version: &str| t_with(key, &[("version", version)]);
        match (failed, d.kind, parse_update(output)) {
            (false, Kind::Update, UpdateResult::Updated { from, to }) => {
                let back = (with("hub.update.back", &from), Kind::Rollback);
                body.child(title(with("hub.update.done", &to)))
                    .child(muted(t("hub.update.done_lede"), c))
                    .child(muted(with("hub.update.saved", &from), c))
                    .child(close_row(Some(back), c, cx))
            }
            (false, _, UpdateResult::RollbackDone { version }) => body
                .child(title(with("hub.update.done", &version)))
                .child(close_row(None, c, cx)),
            (true, Kind::Update, UpdateResult::Mismatch) => body
                .child(title(with("hub.update.mismatch", &v.latest)))
                .child(muted(t("hub.update.mismatch_lede"), c))
                .child(details(output, d.details, c, cx))
                .child(close_row(Some((t("hub.retry"), Kind::Update)), c, cx)),
            (true, Kind::Update, UpdateResult::RolledBack) => body
                .child(title(t("hub.update.rolled_back")))
                .child(muted(with("hub.update.rolled_back_lede", &v.installed), c))
                .child(muted(t("hub.update.rolled_back_why"), c))
                .child(close_row(None, c, cx)),
            (true, Kind::Update, UpdateResult::DirtyTree) => body
                .child(title(t("hub.update.dirty")))
                .child(muted(t("hub.update.dirty_lede"), c))
                .child(close_row(None, c, cx)),
            (true, ..) => body
                .child(div().text_color(c.fail).child(title(t("hub.run.failed"))))
                .child(details(output, d.details, c, cx))
                .child(close_row(None, c, cx)),
            (false, ..) => body
                .child(title(t("hub.update.confirm")))
                .child(mono(output.to_string(), c))
                .child(close_row(None, c, cx)),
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

/// A label and its value on one line (Canal, Instalada, Disponible).
fn field(label: String, value: String, c: &'static Colors) -> Div {
    div()
        .flex()
        .gap(px(10.))
        .child(
            div()
                .w(px(96.))
                .flex_none()
                .text_color(c.muted)
                .child(label),
        )
        .child(value)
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
    ringed(confirm, None, c, cx)
}

/// `buttons` with a focus ring: `Some(true)` on the confirm, `Some(false)` on Cancelar.
fn ringed(
    confirm: String,
    focus: Option<bool>,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Div {
    let esc = div()
        .text_size(px(12.))
        .text_color(c.muted)
        .child(t("hub.run.esc"));
    let ring = |b: Stateful<Div>, on: bool| b.when(on, |b| b.border_color(c.fg).border_2());
    div()
        .flex()
        .gap(px(8.))
        .items_center()
        .justify_end()
        .child(esc)
        .child(ring(
            button("hub-run-cancel", t("hub.run.cancel"), false, c)
                .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
            focus == Some(false),
        ))
        .child(ring(
            button("hub-run-confirm", confirm, true, c)
                .on_click(cx.listener(|this, _, _, cx| this.confirm(cx))),
            focus == Some(true),
        ))
}

/// Cerrar, and before it a button that runs `then` (Volver a, Reintentar).
fn close_row(then: Option<(String, Kind)>, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let then = then.map(|(label, kind)| {
        button("hub-run-then", label, false, c)
            .on_click(cx.listener(move |this, _, _, cx| this.run_now(kind, cx)))
    });
    div().flex().gap(px(8.)).justify_end().children(then).child(
        button("hub-run-close", t("hub.run.close"), true, c)
            .on_click(cx.listener(|this, _, _, cx| this.close_dialog(cx))),
    )
}
