//! Host cases for the hub sheet (#46): the action and the palette actions
//! open it, a page that ships no view stays shut, Esc closes it, and the keys
//! reach the window again afterwards.

use super::*;
use aval_desktop::features::hub::maintenance::Kind;
use aval_desktop::features::hub::overview::{Card, Overview};
use aval_desktop::features::hub::reads::{Installed, Reads, Update, VersionCard};
use aval_desktop::features::hub::runner::{Job, Runner};
use aval_desktop_core::hub::{Check, HookCounts, Load, Page, Status};
use aval_desktop_core::hub_run::{Outcome, Phase, repair};
use gpui::{Modifiers, point, px};

fn page(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<Page> {
    frame.read_with(cx, |v, cx| v.hub_page(cx))
}

/// `hub.open` shows Resumen and takes the keys; Esc closes it, and the action
/// opens it again. (The chord itself is checked on the registry: a window with
/// no terminal has no focus for a chord to travel through.)
pub fn the_hub_opens_on_its_action_and_esc_closes_it() {
    let (mut cx, window, frame) = open();
    assert_eq!(page(&frame, &cx), None);
    act(&mut cx, window, "hub.open");
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(page(&frame, &cx), None);
    act(&mut cx, window, "hub.open");
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
}

/// A palette entry of a page that is not built does nothing; Resumen's opens.
pub fn only_the_resumen_entry_opens_a_page() {
    let (mut cx, window, frame) = open();
    act(&mut cx, window, "hub.open_release");
    assert_eq!(page(&frame, &cx), None);
    act(&mut cx, window, "hub.open_overview");
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
}

/// The aval chip of the sidebar footer opens the hub.
pub fn the_aval_chip_opens_the_hub() {
    use aval_desktop::features::workspace::sidebar::Pick;
    let (mut cx, _window, frame) = open();
    let side = frame.read_with(&cx, |v, _| v.sidebar_entity().unwrap());
    cx.update(|cx| side.update(cx, |_, cx| cx.emit(Pick::Hub)));
    cx.run_until_parked();
    assert_eq!(page(&frame, &cx), Some(Page::Overview));
}

fn on_frame(cx: &mut VisualTestAppContext, window: WindowHandle<FrameView>) -> bool {
    window
        .update(cx, |view, window, cx| {
            view.opener_focus(cx).is_focused(window)
        })
        .unwrap()
}

/// The sheet takes the focus and Esc gives it back to where it was.
pub fn esc_gives_the_focus_back_after_the_hub_closes() {
    let (mut cx, window, _) = open();
    window
        .update(&mut cx, |view, window, cx| {
            let focus = view.opener_focus(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    assert!(on_frame(&mut cx, window));
    act(&mut cx, window, "hub.open");
    assert!(!on_frame(&mut cx, window), "the sheet holds the focus");
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert!(on_frame(&mut cx, window), "the focus is back");
}

/// A click on the scrim, outside the sheet, must not take the keys from it: Esc still closes.
pub fn esc_closes_the_hub_after_a_click_on_the_scrim() {
    let (mut cx, window, frame) = open();
    act(&mut cx, window, "hub.open");
    cx.simulate_click(window.into(), point(px(10.), px(300.)), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(page(&frame, &cx), None);
}

/// Fake reads: the doctor fails `doctor_fails` times first. Counts each read.
pub(super) fn reads(doctor_fails: usize) -> (Reads, Arc<Mutex<Vec<&'static str>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let left = Arc::new(Mutex::new(doctor_fails));
    let (c1, c2, c3, c4, c5) = (
        calls.clone(),
        calls.clone(),
        calls.clone(),
        calls.clone(),
        calls.clone(),
    );
    let reads = Reads {
        version: Arc::new(move || {
            c1.lock().unwrap().push("version");
            Ok(Installed {
                version: "0.4.2".into(),
                build: Some("main-8f7b3c5".into()),
            })
        }),
        doctor: Arc::new(move || {
            c2.lock().unwrap().push("doctor");
            let mut left = left.lock().unwrap();
            if *left > 0 {
                *left -= 1;
                return Err("boom".into());
            }
            let check = |status, fixable| Check {
                id: "x".into(),
                status,
                message: "a check".into(),
                fixable,
            };
            Ok(vec![check(Status::Ok, false), check(Status::Warn, true)])
        }),
        update: Arc::new(move || {
            c3.lock().unwrap().push("update");
            Update::Known {
                latest: Some("0.4.3".into()),
                channel: "stable".into(),
                checked: Some("2026-12-15T08:00:00Z".into()),
            }
        }),
        hooks: Arc::new(move || {
            c4.lock().unwrap().push("hooks");
            Ok(Some(HookCounts {
                user: 2,
                project: 1,
                local: 0,
            }))
        }),
        started: Arc::new(move || {
            c5.lock().unwrap().push("started");
            Ok(Some("2026-12-18T08:00:00Z".into()))
        }),
        relay: Arc::new(|| Ok(None)),
        guard: Arc::new(|| Ok(None)),
        probe: Arc::new(|_| Ok(None)),
        secrets: Arc::new(|| Ok(None)),
        relay_note: Arc::new(|_| Ok(())),
        task_rm: Arc::new(|_| Ok(false)),
    };
    (reads, calls)
}

fn overview(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<Overview> {
    frame.read_with(cx, |v, cx| v.hub_overview(cx))
}

/// Resumen reads the version, the update and the doctor when it opens, and shows them.
pub fn resumen_shows_what_aval_says() {
    let (reads, calls) = reads(0);
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    assert_eq!(overview(&frame, &cx), None);
    act(&mut cx, window, "hub.open");
    let shown = overview(&frame, &cx).unwrap();
    assert_eq!(
        shown.version,
        Load::Ready(VersionCard {
            version: "0.4.2".into(),
            build: Some("main-8f7b3c5".into()),
            update: Update::Known {
                latest: Some("0.4.3".into()),
                channel: "stable".into(),
                checked: Some("2026-12-15T08:00:00Z".into()),
            },
        })
    );
    let Load::Ready(checks) = shown.doctor else {
        panic!("the doctor did not load");
    };
    assert_eq!(aval_desktop_core::hub::tally(&checks), (1, 1));
    assert_eq!(
        shown.hooks,
        Load::Ready(HookCounts {
            user: 2,
            project: 1,
            local: 0
        })
    );
    assert_eq!(shown.conn, Load::Ready(Some("2026-12-18T08:00:00Z".into())));
    assert_eq!(
        calls.lock().unwrap().len(),
        5,
        "version, update, doctor, hooks, started"
    );
}

/// A failed read says so on its own card and leaves the other; Reintentar reads it again.
pub fn a_failed_card_says_so_and_retry_reads_it_again() {
    let (reads, calls) = reads(1);
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    let shown = overview(&frame, &cx).unwrap();
    assert_eq!(shown.doctor, Load::Failed("boom".into()));
    assert!(
        matches!(shown.version, Load::Ready(_)),
        "the other card is fine"
    );
    frame.update(&mut cx, |v, cx| v.hub_retry(Card::Doctor, cx));
    cx.run_until_parked();
    assert!(matches!(
        overview(&frame, &cx).unwrap().doctor,
        Load::Ready(_)
    ));
    let doctors = calls
        .lock()
        .unwrap()
        .iter()
        .filter(|c| **c == "doctor")
        .count();
    assert_eq!(doctors, 2);
}

/// A core that refuses `hooks.ls` fails that card alone; Reintentar reads it again.
pub fn a_core_without_hooks_fails_its_card_and_retry_reads_it_again() {
    let (mut reads, calls) = reads(0);
    let tries = Arc::new(Mutex::new(0));
    let t = tries.clone();
    reads.hooks = Arc::new(move || {
        let mut n = t.lock().unwrap();
        *n += 1;
        if *n == 1 {
            return Err("core error bad_request: unknown method hooks.ls".into());
        }
        Ok(Some(HookCounts::default()))
    });
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    let shown = overview(&frame, &cx).unwrap();
    assert_eq!(
        shown.hooks,
        Load::Failed("core error bad_request: unknown method hooks.ls".into())
    );
    assert!(matches!(shown.conn, Load::Ready(_)), "the others are fine");
    frame.update(&mut cx, |v, cx| v.hub_retry(Card::Hooks, cx));
    cx.run_until_parked();
    assert_eq!(
        overview(&frame, &cx).unwrap().hooks,
        Load::Ready(HookCounts::default())
    );
    assert_eq!(*tries.lock().unwrap(), 2);
    assert!(calls.lock().unwrap().contains(&"started"));
}

/// A core that does not say when it started has no uptime to show.
pub fn a_missing_started_is_ready_with_no_uptime() {
    let (mut reads, _) = reads(0);
    reads.started = Arc::new(|| Ok(None));
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    assert_eq!(overview(&frame, &cx).unwrap().conn, Load::Ready(None));
}

/// A core that does not serve `hooks.ls` or `update.check` says it needs a newer one.
pub fn a_core_without_the_methods_says_it_needs_a_newer_one() {
    let (mut reads, _) = reads(0);
    reads.hooks = Arc::new(|| Ok(None));
    reads.update = Arc::new(|| Update::NeedsNewerCore);
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    let shown = overview(&frame, &cx).unwrap();
    assert_eq!(shown.hooks, Load::Unsupported);
    let Load::Ready(card) = shown.version else {
        panic!("the version did not load");
    };
    assert_eq!(card.update, Update::NeedsNewerCore);
}

/// A fake runner: records each job and ends it with `code` and `out`.
pub(super) fn runner(code: i32, out: &'static str) -> (Runner, Arc<Mutex<Vec<Job>>>) {
    let jobs = Arc::new(Mutex::new(Vec::new()));
    let seen = jobs.clone();
    let run: Runner = Arc::new(move |job| {
        seen.lock().unwrap().push(job.clone());
        Outcome {
            code: Some(code),
            stdout: out.into(),
            stderr: String::new(),
        }
    });
    (run, jobs)
}

fn doctors(calls: &Arc<Mutex<Vec<&'static str>>>) -> usize {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|c| **c == "doctor")
        .count()
}

fn dialog(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<(Kind, Phase)> {
    frame.read_with(cx, |v, cx| v.hub_dialog(cx))
}

/// Reparar runs `aval doctor --fix` in the Tty runner; exit 0 reads the doctor again.
pub fn reparar_runs_doctor_fix_and_reads_the_doctor_again() {
    let (reads, calls) = reads(0);
    let (run, jobs) = runner(0, "removed broken link /x\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_open_dialog(Kind::Repair, cx));
    assert_eq!(dialog(&frame, &cx), Some((Kind::Repair, Phase::Preview)));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(*jobs.lock().unwrap(), [Job::tty(repair())]);
    let done = Outcome {
        code: Some(0),
        stdout: "removed broken link /x\n".into(),
        stderr: String::new(),
    };
    assert_eq!(dialog(&frame, &cx), Some((Kind::Repair, Phase::Done(done))));
    assert_eq!(doctors(&calls), 2, "exit 0 reads the doctor again");
}

/// A non-zero exit shows Falló with the output and reads nothing; Esc closes the
/// dialog and leaves the sheet open.
pub fn a_failed_run_shows_its_output_and_reads_nothing_again() {
    let (reads, calls) = reads(0);
    let (run, _) = runner(1, "error: cannot fix\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_open_dialog(Kind::Repair, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    let Some((Kind::Repair, Phase::Failed(out))) = dialog(&frame, &cx) else {
        panic!("not failed: {:?}", dialog(&frame, &cx));
    };
    assert_eq!(out.output(), "error: cannot fix\n");
    assert_eq!(doctors(&calls), 1, "a failure reads nothing again");
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), None);
    assert_eq!(page(&frame, &cx), Some(Page::Overview), "the sheet stays");
}

/// Actualizar installs on the card's channel and reads Versión and Salud again;
/// «Volver a 0.4.2» then runs `aval update --rollback`.
pub fn actualizar_installs_on_the_channel_and_offers_the_way_back() {
    use aval_desktop_core::hub_run::{UpdateOp, update};
    let (reads, calls) = reads(0);
    let (run, jobs) = runner(
        0,
        "Updated 0.4.2 \u{2192} 0.4.3. Undo with: aval update --rollback\n",
    );
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_open_dialog(Kind::Update, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::Update, Phase::Done(_)))
    ));
    let count = |name| calls.lock().unwrap().iter().filter(|c| **c == name).count();
    assert_eq!(
        (count("version"), count("doctor")),
        (2, 2),
        "both read again"
    );
    frame.update(&mut cx, |v, cx| v.hub_open_dialog(Kind::Rollback, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(
        *jobs.lock().unwrap(),
        [
            Job::tty(update(UpdateOp::Install, "stable")),
            Job::tty(update(UpdateOp::Rollback, "stable")),
        ]
    );
}

/// Preparar previews with a plain `aval init --dry-run` as it opens, then writes
/// with `aval init` in a terminal that answers its `[y/N]` with the confirm.
pub fn preparar_previews_with_a_dry_run_and_writes_with_the_answer() {
    use aval_desktop::features::hub::runner::Mode;
    use aval_desktop_core::hub_run::init;
    let (reads, _) = reads(0);
    let (run, jobs) = runner(0, "--- /dev/null\n+++ b/CLAUDE.md\n@@ -0,0 +1 @@\n+# x\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_open_dialog(Kind::Init, cx));
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), Some((Kind::Init, Phase::Preview)));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::Init, Phase::Done(_)))
    ));
    let jobs = jobs.lock().unwrap();
    let seen: Vec<_> = jobs
        .iter()
        .map(|j| (j.args.clone(), j.mode, j.input.clone()))
        .collect();
    assert_eq!(
        seen,
        [
            (init(true), Mode::Plain, vec![]),
            (init(false), Mode::Tty, b"y\n".to_vec()),
        ]
    );
}

/// Aplicar ajustes runs `aval sync` and reads Salud and Hooks again.
pub fn aplicar_ajustes_runs_sync_and_reads_salud_and_hooks_again() {
    use aval_desktop_core::hub_run::sync;
    let (reads, calls) = reads(0);
    let (run, jobs) = runner(0, "ok\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_open_dialog(Kind::Sync, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(*jobs.lock().unwrap(), [Job::plain(sync())]);
    let count = |name| calls.lock().unwrap().iter().filter(|c| **c == name).count();
    assert_eq!((count("doctor"), count("hooks")), (2, 2), "both read again");
}

/// Pasar un .env previews the names only and imports the file it read.
pub fn pasar_un_env_shows_names_only_and_imports_the_file() {
    use aval_desktop_core::hub_run::import_env;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(".env");
    std::fs::write(
        &file,
        "API_KEY=supersecret-value\nexport DB_URL=postgres://u:p@h\n",
    )
    .unwrap();
    let (reads, _) = reads(0);
    let (run, jobs) = runner(0, "imported 2\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_import_env(&file, cx));
    assert_eq!(dialog(&frame, &cx), Some((Kind::ImportEnv, Phase::Preview)));
    let names = frame.read_with(&cx, |v, cx| v.hub_dialog_names(cx));
    assert_eq!(names, ["API_KEY", "DB_URL"], "names, never values");
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    let path = file.to_string_lossy().into_owned();
    assert_eq!(*jobs.lock().unwrap(), [Job::plain(import_env(Some(&path)))]);
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::ImportEnv, Phase::Done(_)))
    ));
}

/// Aplicar lecciones answers the `[y/N]` of `aval insights --apply`; Dokploy
/// pushes to the url, app and environment it was opened with.
pub fn lecciones_and_dokploy_run_what_they_were_opened_with() {
    use aval_desktop_core::hub_run::{Env, apply_lessons, dokploy};
    let (reads, _) = reads(0);
    let (run, jobs) = runner(0, "ok\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_lessons(2, cx));
    assert_eq!(dialog(&frame, &cx), Some((Kind::Lessons, Phase::Preview)));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    let names = vec!["DATABASE_URL".to_string()];
    let url = "https://dokploy.example.dev";
    frame.update(&mut cx, |v, cx| {
        v.hub_dokploy(url, "app1", Env::Prod, names, cx)
    });
    assert_eq!(dialog(&frame, &cx), Some((Kind::Dokploy, Phase::Preview)));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(
        *jobs.lock().unwrap(),
        [
            Job::tty(apply_lessons()).answer("y\n"),
            Job::plain(dokploy(url, "app1", Some(Env::Prod))),
        ]
    );
}

/// Guard with three rules: one a user changes, one the project locks, one in the floor set.
fn guard_reads(reads: &mut Reads) -> Arc<Mutex<usize>> {
    use aval_desktop_core::hub_guard::{Layer, Level, Policy, Row};
    let count = Arc::new(Mutex::new(0));
    let seen = count.clone();
    reads.guard = Arc::new(move || {
        *seen.lock().unwrap() += 1;
        let row = |id: &str, level, layer| Row {
            id: id.into(),
            level,
            layer,
        };
        let mut policy = Policy::new(vec![
            row("docker-prune", Level::Ask, Layer::Global),
            row("pipe-to-shell", Level::Deny, Layer::Project),
            row("secret-read", Level::Deny, Layer::BuiltIn),
        ]);
        policy.preset = Some("balanced".into());
        Ok(Some(policy))
    });
    count
}

type OnGuard = (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Arc<Mutex<Vec<Job>>>,
    Arc<Mutex<usize>>,
);

fn on_guard(code: i32) -> OnGuard {
    let (mut reads, _) = reads(0);
    let reads_done = guard_reads(&mut reads);
    let (run, jobs) = runner(code, "");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_guard");
    cx.run_until_parked();
    (cx, window, frame, jobs, reads_done)
}

/// Loosening opens the dialog with Cancelar focused and runs nothing; the confirm runs
/// the level write in a terminal and exit 0 reads the rules again.
pub fn loosening_a_guard_rule_asks_first_with_cancelar_focused_and_reads_again() {
    use aval_desktop_core::hub_guard::{Level, level_args};
    let (mut cx, window, frame, jobs, reads_done) = on_guard(0);
    assert_eq!(*reads_done.lock().unwrap(), 1, "the page read the rules");
    frame.update(&mut cx, |v, cx| {
        v.hub_pick_level("docker-prune", Level::Allow, cx)
    });
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), Some((Kind::Guard, Phase::Preview)));
    assert!(
        jobs.lock().unwrap().is_empty(),
        "nothing runs before the confirm"
    );
    let focused = window
        .update(&mut cx, |v, window, cx| v.hub_cancel_focused(window, cx))
        .unwrap();
    assert!(focused, "Cancelar holds the focus");
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(
        *jobs.lock().unwrap(),
        [Job::tty(level_args("docker-prune", Level::Allow))]
    );
    assert_eq!(dialog(&frame, &cx), None, "the dialog is done");
    assert_eq!(
        *reads_done.lock().unwrap(),
        2,
        "exit 0 reads the rules again"
    );
    let (_, receipt) = frame.read_with(&cx, |v, cx| v.hub_guard(cx)).unwrap();
    assert_eq!(receipt, Some(Level::Allow));
}

/// Tightening needs no confirm.
pub fn tightening_a_guard_rule_applies_at_once() {
    use aval_desktop_core::hub_guard::{Level, level_args};
    let (mut cx, _, frame, jobs, reads_done) = on_guard(0);
    frame.update(&mut cx, |v, cx| {
        v.hub_pick_level("docker-prune", Level::Deny, cx)
    });
    cx.run_until_parked();
    assert_eq!(
        *jobs.lock().unwrap(),
        [Job::tty(level_args("docker-prune", Level::Deny))]
    );
    assert_eq!(*reads_done.lock().unwrap(), 2);
}

/// Nivel de cuidado: a looser preset asks first with Cancelar focused, a stricter one applies at once.
pub fn a_looser_preset_asks_first_and_a_stricter_one_applies_at_once() {
    use aval_desktop_core::hub_guard::{Preset, preset_args};
    let (mut cx, window, frame, jobs, reads_done) = on_guard(0);
    frame.update(&mut cx, |v, cx| v.hub_pick_preset(Preset::Relaxed, cx));
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), Some((Kind::Guard, Phase::Preview)));
    assert!(
        jobs.lock().unwrap().is_empty(),
        "nothing runs before the confirm"
    );
    let focused = window
        .update(&mut cx, |v, window, cx| v.hub_cancel_focused(window, cx))
        .unwrap();
    assert!(focused, "Cancelar holds the focus");
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(
        *jobs.lock().unwrap(),
        [Job::tty(preset_args(Preset::Relaxed))]
    );
    assert_eq!(
        *reads_done.lock().unwrap(),
        2,
        "exit 0 reads the rules again"
    );
    frame.update(&mut cx, |v, cx| v.hub_pick_preset(Preset::Strict, cx));
    cx.run_until_parked();
    assert_eq!(jobs.lock().unwrap().len(), 2, "tightening ran at once");
    assert_eq!(*reads_done.lock().unwrap(), 3);
}

/// A rule the project locks shows the dialog; its primary button runs nothing.
pub fn a_project_locked_rule_opens_with_the_primary_disabled() {
    use aval_desktop_core::hub_guard::Level;
    let (mut cx, _, frame, jobs, _) = on_guard(0);
    frame.update(&mut cx, |v, cx| {
        v.hub_pick_level("pipe-to-shell", Level::Ask, cx)
    });
    assert_eq!(dialog(&frame, &cx), Some((Kind::Guard, Phase::Preview)));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert!(jobs.lock().unwrap().is_empty());
    assert_eq!(dialog(&frame, &cx), Some((Kind::Guard, Phase::Preview)));
}

/// The floor set opens no dialog for a level above its built-in one.
pub fn a_floor_rule_cannot_be_loosened() {
    use aval_desktop_core::hub_guard::Level;
    let (mut cx, _, frame, jobs, _) = on_guard(0);
    frame.update(&mut cx, |v, cx| {
        v.hub_pick_level("secret-read", Level::Allow, cx)
    });
    assert_eq!(dialog(&frame, &cx), None);
    assert!(jobs.lock().unwrap().is_empty());
}

/// Probar un comando: typing waits for a pause and asks with the whole command, a write that
/// changes the rules asks again, and a blank command asks nothing.
pub fn a_probed_command_asks_guard_after_a_pause_and_again_when_a_rule_changes() {
    use aval_desktop_core::hub::Load;
    use aval_desktop_core::hub_guard::{Level, Verdict};
    let verdict = Verdict {
        level: Level::Ask,
        rule: Some("docker-prune".into()),
        allowed: false,
    };
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let (mut reads, _) = reads(0);
    guard_reads(&mut reads);
    let (a, answer) = (asked.clone(), verdict.clone());
    reads.probe = Arc::new(move |command| {
        a.lock().unwrap().push(command.into());
        Ok(Some(answer.clone()))
    });
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(runner(0, "").0);
    });
    act(&mut cx, window, "hub.open_guard");
    cx.run_until_parked();
    let pause = |cx: &mut VisualTestAppContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
    };
    let shown = |cx: &VisualTestAppContext| frame.read_with(cx, |v, cx| v.hub_probe(cx)).unwrap();

    window
        .update(&mut cx, |v, window, cx| v.hub_focus_probe(window, cx))
        .unwrap();
    cx.simulate_input(window.into(), "docker system prune");
    cx.run_until_parked();
    assert!(asked.lock().unwrap().is_empty(), "nothing before the pause");
    pause(&mut cx);
    assert_eq!(*asked.lock().unwrap(), ["docker system prune"]);
    assert_eq!(
        shown(&cx),
        ("docker system prune".into(), Some(Load::Ready(verdict)))
    );

    frame.update(&mut cx, |v, cx| {
        v.hub_pick_level("docker-prune", Level::Deny, cx)
    });
    cx.run_until_parked();
    assert_eq!(asked.lock().unwrap().len(), 2, "the rules changed");

    window
        .update(&mut cx, |v, window, cx| v.hub_focus_probe(window, cx))
        .unwrap();
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(" -af".into()));
    cx.simulate_keystrokes(window.into(), "cmd-v enter");
    cx.run_until_parked();
    assert_eq!(asked.lock().unwrap()[2], "docker system prune -af");

    for _ in 0.."docker system prune -af".len() {
        cx.simulate_keystrokes(window.into(), "backspace");
    }
    pause(&mut cx);
    assert_eq!(
        asked.lock().unwrap().len(),
        3,
        "a blank command asks nothing"
    );
    assert_eq!(shown(&cx), (String::new(), None));
}

/// The dialog of a write takes the focus; once it closes the sheet has it back, so Esc works.
pub fn the_sheet_has_the_keyboard_back_after_a_dialog() {
    let (mut cx, window, frame, _, _) = on_guard(0);
    frame.update(&mut cx, |v, cx| {
        v.hub_pick_level(
            "docker-prune",
            aval_desktop_core::hub_guard::Level::Allow,
            cx,
        )
    });
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), None, "the first Esc closes the dialog");
    assert!(overview(&frame, &cx).is_some(), "the sheet is still open");
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert!(
        overview(&frame, &cx).is_none(),
        "the second closes the sheet"
    );
}

/// A core without `guard.why` and a failed question are told apart.
pub fn an_old_core_and_a_failed_probe_are_told_apart() {
    use aval_desktop_core::hub::Load;
    for (answer, expected) in [
        (Ok(None), Load::Unsupported),
        (Err("boom".to_string()), Load::Failed("boom".into())),
    ] {
        let (mut reads, _) = reads(0);
        guard_reads(&mut reads);
        reads.probe = Arc::new(move |_| answer.clone());
        let (mut cx, window, frame) = open();
        frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
        act(&mut cx, window, "hub.open_guard");
        window
            .update(&mut cx, |v, window, cx| v.hub_focus_probe(window, cx))
            .unwrap();
        cx.simulate_keystrokes(window.into(), "l s enter");
        cx.run_until_parked();
        let (_, result) = frame.read_with(&cx, |v, cx| v.hub_probe(cx)).unwrap();
        assert_eq!(result, Some(expected));
    }
}

/// Secretos with one asked-for and one stored name; counts each read.
fn on_secrets(code: i32) -> OnGuard {
    use aval_desktop_core::hub_secrets::{Entry, Secrets, State};
    let (mut reads, _) = reads(0);
    let count = Arc::new(Mutex::new(0));
    let seen = count.clone();
    reads.secrets = Arc::new(move || {
        *seen.lock().unwrap() += 1;
        let entry = |name: &str, state| Entry {
            name: name.into(),
            state,
            reason: None,
            env: None,
            last_used: None,
        };
        let entries = vec![
            entry("STRIPE_KEY", State::Stored),
            entry("JWT", State::Missing),
        ];
        Ok(Some(Secrets::new(vec!["STRIPE_KEY".into()], entries)))
    });
    let (run, jobs) = runner(code, "");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_secrets");
    cx.run_until_parked();
    (cx, window, frame, jobs, count)
}

/// The page lists names, asked-for first; Generar runs `secrets gen NAME` and exit 0 reads again.
pub fn secretos_lists_names_and_generar_reads_again_after_exit_zero() {
    use aval_desktop_core::hub::Load;
    use aval_desktop_core::hub_secrets::gen_args;
    let (mut cx, _, frame, jobs, reads_done) = on_secrets(0);
    let Some(Load::Ready(list)) = frame.read_with(&cx, |v, cx| v.hub_secrets(cx)) else {
        panic!("not ready");
    };
    let names: Vec<_> = list.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["JWT", "STRIPE_KEY"]);
    assert_eq!(*reads_done.lock().unwrap(), 1);
    frame.update(&mut cx, |v, cx| v.hub_gen("JWT", cx));
    cx.run_until_parked();
    assert_eq!(*jobs.lock().unwrap(), [Job::plain(gen_args("JWT"))]);
    assert_eq!(dialog(&frame, &cx), None);
    assert_eq!(
        *reads_done.lock().unwrap(),
        2,
        "exit 0 reads the names again"
    );
}

/// A failed Generar shows Falló and leaves the names as they were.
pub fn a_failed_generar_shows_falló_and_reads_nothing_again() {
    let (mut cx, _, frame, _, reads_done) = on_secrets(1);
    frame.update(&mut cx, |v, cx| v.hub_gen("JWT", cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::Secret, Phase::Failed(_)))
    ));
    assert_eq!(*reads_done.lock().unwrap(), 1);
}

/// Pasar un .env, once it exits 0, reads the names again.
pub fn a_dot_env_import_reads_the_secrets_again() {
    let (mut cx, _, frame, jobs, reads_done) = on_secrets(0);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join(".env");
    std::fs::write(&file, "A=1\n").unwrap();
    frame.update(&mut cx, |v, cx| v.hub_import_env(&file, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(jobs.lock().unwrap().len(), 1);
    assert_eq!(*reads_done.lock().unwrap(), 2);
}

/// Every no-undo dialog opens on Cancelar, runs nothing until the confirm, then runs its CLI.
pub fn each_destructive_dialog_focuses_cancelar_and_runs_only_on_confirm() {
    use aval_desktop_core::hub_destroy::Destroy;
    for what in [
        Destroy::Secret("JWT".into()),
        Destroy::SandboxReset("t1".into()),
        Destroy::SandboxRemove("t1".into()),
        Destroy::Uninstall,
        Destroy::Restore("20261218".into()),
    ] {
        let (mut cx, window, frame, jobs, _) = on_secrets(0);
        let args = what.args();
        frame.update(&mut cx, |v, cx| v.hub_destroy(what.clone(), cx));
        cx.run_until_parked();
        assert_eq!(dialog(&frame, &cx), Some((Kind::Destroy, Phase::Preview)));
        assert!(
            jobs.lock().unwrap().is_empty(),
            "{what:?}: nothing before the confirm"
        );
        let focused = window
            .update(&mut cx, |v, window, cx| v.hub_cancel_focused(window, cx))
            .unwrap();
        assert!(focused, "{what:?}: Cancelar holds the focus");
        frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
        cx.run_until_parked();
        assert_eq!(*jobs.lock().unwrap(), [Job::tty(args)], "{what:?}");
    }
}

/// Each dialog lists what aval knows about its target; the value of a secret is not a row.
pub fn a_destructive_dialog_lists_only_what_aval_knows_about_its_target() {
    use aval_desktop_core::hub::Load;
    use aval_desktop_core::hub_destroy::Destroy;
    use aval_desktop_core::i18n::t;
    let (cx, _, frame, _, _) = on_secrets(0);
    assert!(matches!(
        frame.read_with(&cx, |v, cx| v.hub_secrets(cx)),
        Some(Load::Ready(_))
    ));
    let values = |what: Destroy| -> Vec<String> {
        let rows = frame.read_with(&cx, |v, cx| v.hub_destroy_rows(&what, cx));
        rows.into_iter().map(|(_, value)| value).collect()
    };
    let store = match cfg!(target_os = "macos") {
        true => t("hub.destroy.store.macos"),
        false => t("hub.destroy.store.other"),
    };
    // It is for every environment: naming one would hide what else stops working.
    assert_eq!(
        values(Destroy::Secret("JWT".into())),
        ["JWT".to_string(), store, t("hub.secrets.env.all")]
    );
    // The page holds no environment of that name: its folder is not made up.
    assert_eq!(values(Destroy::SandboxReset("t1".into())), ["t1"]);
    assert!(values(Destroy::Uninstall).is_empty());
}

/// A deleted secret closes the dialog and the names are read again.
pub fn deleting_a_secret_reads_the_names_again() {
    use aval_desktop_core::hub_destroy::Destroy;
    let (mut cx, _, frame, _, reads_done) = on_secrets(0);
    frame.update(&mut cx, |v, cx| {
        v.hub_destroy(Destroy::Secret("STRIPE_KEY".into()), cx)
    });
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), None);
    assert_eq!(*reads_done.lock().unwrap(), 2);
}

type RmAnswer = Result<bool, aval_desktop::features::hub::reads::TaskRmError>;

/// A hub whose `task.rm` answers `answer`; the names it was asked about are collected.
type OnTaskRm = (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Arc<Mutex<Vec<String>>>,
);

fn copy(name: &str) -> aval_desktop_protocol::types::TaskInfo {
    aval_desktop_protocol::types::TaskInfo {
        name: name.into(),
        path: format!("/w/.worktrees/{name}"),
        branch: name.into(),
        port: 3100,
        workspace: format!("task-{name}"),
    }
}

fn on_task_rm(answer: RmAnswer) -> OnTaskRm {
    let (mut reads, _) = reads(0);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    reads.task_rm = Arc::new(move |name| {
        seen.lock().unwrap().push(name.to_string());
        answer.clone()
    });
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    act(&mut cx, window, "hub.open");
    cx.run_until_parked();
    (cx, window, frame, asked)
}

/// Nothing is asked of core before the confirm; the answer says if the branch stayed.
pub fn removing_a_copy_asks_first_then_calls_task_rm_and_says_if_the_branch_stayed() {
    let (mut cx, window, frame, asked) = on_task_rm(Ok(true));
    frame.update(&mut cx, |v, cx| v.hub_task_rm(copy("fix-login"), cx));
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), Some((Kind::TaskRm, Phase::Preview)));
    assert!(
        asked.lock().unwrap().is_empty(),
        "nothing before the confirm"
    );
    let focused = window
        .update(&mut cx, |v, window, cx| v.hub_cancel_focused(window, cx))
        .unwrap();
    assert!(focused, "Cancelar holds the focus");
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(*asked.lock().unwrap(), ["fix-login"]);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_task_result(cx)),
        Some((None, true))
    );
}

/// `dirty` and `has_children` each keep the copy and say why.
pub fn a_dirty_copy_and_a_copy_with_terminals_are_refused_with_their_own_dialog() {
    use aval_desktop::features::hub::reads::TaskRmError;
    for error in [
        TaskRmError::Dirty,
        TaskRmError::HasChildren(vec!["main.t2".into()]),
    ] {
        let (mut cx, window, frame, _) = on_task_rm(Err(error.clone()));
        frame.update(&mut cx, |v, cx| v.hub_task_rm(copy("fix-login"), cx));
        cx.run_until_parked();
        // "Eliminar la copia", with the mouse.
        cx.simulate_click(window.into(), point(px(830.), px(511.)), Modifiers::none());
        cx.run_until_parked();
        assert!(matches!(
            dialog(&frame, &cx),
            Some((Kind::TaskRm, Phase::Failed(_)))
        ));
        assert_eq!(
            frame.read_with(&cx, |v, cx| v.hub_task_result(cx)),
            Some((Some(error), false))
        );
        let focused = window
            .update(&mut cx, |v, window, cx| v.hub_cancel_focused(window, cx))
            .unwrap();
        assert!(focused, "Cerrar holds the focus");
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert_eq!(dialog(&frame, &cx), None, "Enter on Cerrar closes it");
    }
}

/// "Ver terminales" closes the hub and focuses the pane of the first one that runs.
pub fn a_copy_with_terminals_takes_to_the_first_one() {
    use aval_desktop::features::hub::reads::TaskRmError;
    let running = vec!["main.t2".into(), "main.t1".into()];
    let (mut cx, window, frame, _) = on_task_rm(Err(TaskRmError::HasChildren(running)));
    feed(&mut cx, window, ready(&[]));
    assert_eq!(focused_pane(&cx, &frame), "main.p0");
    frame.update(&mut cx, |v, cx| v.hub_task_rm(copy("fix-login"), cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    // The button at the left of Cerrar; the `ask::running` visual case pins where it is.
    cx.simulate_click(window.into(), point(px(740.), px(487.)), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(page(&frame, &cx), None, "the hub is closed");
    assert_eq!(focused_pane(&cx, &frame), "main.p2");
}
