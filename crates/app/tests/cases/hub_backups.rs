//! Host cases for Copias de seguridad (#48): the lists it reads when it opens, its
//! empty, error and "needs a newer core" states, and Reintentar.

use super::hub::{reads, runner};
use super::*;
use aval_desktop::features::hub::backups::BackupReads;
use aval_desktop::features::hub::maintenance::Kind;
use aval_desktop::features::hub::runner::Job;
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_backups::{Backup, Sandbox};
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::hub_run::Phase;

pub(super) fn backup(id: &str) -> Backup {
    Backup {
        id: id.into(),
        time: "2026-12-18T10:00:00Z".into(),
        entries: 3,
        origin: Some("sync".into()),
        size: Some(42),
        paths: vec!["/h/.zshrc".into()],
        ..Backup::default()
    }
}

pub(super) fn sandbox(name: &str) -> Sandbox {
    Sandbox {
        name: name.into(),
        root: format!("/dev/{name}"),
        ready: true,
    }
}

type Shown = Option<(Load<Vec<Backup>>, Load<Vec<Sandbox>>)>;

pub(super) fn shown(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Shown {
    frame.read_with(cx, |v, cx| v.hub_backups(cx))
}

/// Fake reads that count each call; the backups read fails `backups_fail` times first.
pub(super) fn fake(
    backups: Vec<Backup>,
    sandboxes: Vec<Sandbox>,
    backups_fail: usize,
) -> (BackupReads, Arc<Mutex<usize>>) {
    let calls = Arc::new(Mutex::new(0));
    let (c1, left) = (calls.clone(), Arc::new(Mutex::new(backups_fail)));
    let reads = BackupReads {
        backups: Arc::new(move || {
            *c1.lock().unwrap() += 1;
            let mut left = left.lock().unwrap();
            if *left > 0 {
                *left -= 1;
                return Err("boom".into());
            }
            Ok(Some(backups.clone()))
        }),
        sandboxes: Arc::new(move || Ok(sandboxes.clone())),
    };
    (reads, calls)
}

pub(super) fn open_page(
    backup_reads: BackupReads,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_backup_reads(backup_reads);
    });
    act(&mut cx, window, "hub.open_backups");
    cx.run_until_parked();
    (cx, window, frame)
}

/// The page reads `backups.ls` and the sandboxes as it opens, and again each time it is shown.
pub fn copias_reads_the_backups_and_the_sandboxes_each_time_it_opens() {
    let (backup_reads, calls) = fake(vec![backup("b2"), backup("b1")], vec![sandbox("try")], 0);
    let (mut cx, window, frame) = open_page(backup_reads);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_page(cx)),
        Some(Page::Backups)
    );
    assert_eq!(
        shown(&frame, &cx),
        Some((
            Load::Ready(vec![backup("b2"), backup("b1")]),
            Load::Ready(vec![sandbox("try")])
        ))
    );
    act(&mut cx, window, "hub.open_overview");
    act(&mut cx, window, "hub.open_backups");
    assert_eq!(*calls.lock().unwrap(), 2, "read again on the second visit");
}

/// A failed read says so, keeps the other section, and Reintentar reads it again.
pub fn a_failed_backups_read_keeps_the_sandboxes_and_retry_reads_it_again() {
    let (backup_reads, calls) = fake(vec![backup("b1")], vec![], 1);
    let (mut cx, _, frame) = open_page(backup_reads);
    let (list, sandboxes) = shown(&frame, &cx).unwrap();
    assert_eq!(list, Load::Failed("boom".into()));
    assert_eq!(
        sandboxes,
        Load::Ready(vec![]),
        "no sandboxes is not a failure"
    );
    frame.update(&mut cx, |v, cx| v.hub_retry_backups(false, cx));
    cx.run_until_parked();
    assert_eq!(
        shown(&frame, &cx).unwrap().0,
        Load::Ready(vec![backup("b1")])
    );
    assert_eq!(*calls.lock().unwrap(), 2);
}

/// A core without `backups.ls` says it needs a newer one.
pub fn a_core_without_backups_ls_says_it_needs_a_newer_one() {
    let (mut backup_reads, _) = fake(vec![], vec![], 0);
    backup_reads.backups = Arc::new(|| Ok(None));
    let (cx, _, frame) = open_page(backup_reads);
    assert_eq!(shown(&frame, &cx).unwrap().0, Load::Unsupported);
}

type RestorePage = (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Arc<Mutex<Vec<Job>>>,
    Arc<Mutex<usize>>,
);

fn restore_page(code: i32) -> RestorePage {
    let (backup_reads, calls) = fake(vec![backup("b2"), backup("b1")], vec![], 0);
    let (run, jobs) = runner(code, "restored /h/.zshrc\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_backup_reads(backup_reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_backups");
    cx.run_until_parked();
    (cx, window, frame, jobs, calls)
}

fn dialog(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<(Kind, Phase)> {
    frame.read_with(cx, |v, cx| v.hub_dialog(cx))
}

/// Restaurar… opens the Destroy dialog, which names what it overwrites; Cancelar has the
/// focus, so Enter closes it and nothing runs. Only the confirm runs `aval restore`.
pub fn restaurar_asks_first_with_cancelar_focused_and_enter_cancels() {
    let (mut cx, window, frame, jobs, _) = restore_page(0);
    frame.update(&mut cx, |v, cx| v.hub_restore("b1", cx));
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), Some((Kind::Destroy, Phase::Preview)));
    let focused = window
        .update(&mut cx, |v, window, cx| v.hub_cancel_focused(window, cx))
        .unwrap();
    assert!(focused, "Cancelar holds the focus");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), None, "Enter on Cancelar closes");
    assert!(jobs.lock().unwrap().is_empty(), "nothing ran");
    frame.update(&mut cx, |v, cx| v.hub_restore("b1", cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(
        *jobs.lock().unwrap(),
        [Job::tty(Destroy::Restore("b1".into()).args())]
    );
}

/// Exit 0 reads the list again and shows the result; a failure says Falló and leaves it.
pub fn restaurar_reads_the_list_again_on_success_and_says_fallo_on_failure() {
    let (mut cx, _, frame, jobs, calls) = restore_page(0);
    frame.update(&mut cx, |v, cx| v.hub_restore("b2", cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::Destroy, Phase::Done(_)))
    ));
    assert_eq!(*calls.lock().unwrap(), 2, "backups.ls read again");
    assert_eq!(
        *jobs.lock().unwrap(),
        [Job::tty(Destroy::Restore("b2".into()).args())]
    );

    let (mut cx, _, frame, _, calls) = restore_page(2);
    frame.update(&mut cx, |v, cx| v.hub_restore("b2", cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::Destroy, Phase::Failed(_)))
    ));
    assert_eq!(
        *calls.lock().unwrap(),
        1,
        "a failed restore changes nothing to read"
    );
}

/// A page with one environment `try`, a runner that exits `code`, and a counter of the
/// `dev.ls` reads.
type SandboxPage = (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Arc<Mutex<Vec<Job>>>,
);

fn sandbox_page(code: i32) -> SandboxPage {
    let (backup_reads, _) = fake(vec![backup("b1")], vec![sandbox("try")], 0);
    let (run, jobs) = runner(code, "done\n");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_hub_reads(reads(0).0);
        v.set_hub_backup_reads(backup_reads);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_backups");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| {
        v.hub_set_folder(std::path::Path::new("/space"), cx)
    });
    (cx, window, frame, jobs)
}

/// Reiniciar and Eliminar ask first with Cancelar focused, and run in the space folder.
pub fn reiniciar_and_eliminar_ask_first_and_run_in_the_space_folder() {
    let (mut cx, window, frame, jobs) = sandbox_page(0);
    frame.update(&mut cx, |v, cx| v.hub_sandbox(0, true, cx));
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), Some((Kind::Destroy, Phase::Preview)));
    let focused = window
        .update(&mut cx, |v, window, cx| v.hub_cancel_focused(window, cx))
        .unwrap();
    assert!(focused, "Cancelar holds the focus");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.run_until_parked();
    assert_eq!(dialog(&frame, &cx), None);
    assert!(
        jobs.lock().unwrap().is_empty(),
        "Enter on Cancelar runs nothing"
    );

    frame.update(&mut cx, |v, cx| v.hub_sandbox(0, true, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| v.hub_sandbox(0, false, cx));
    assert_eq!(dialog(&frame, &cx), Some((Kind::Destroy, Phase::Preview)));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert_eq!(
        *jobs.lock().unwrap(),
        [
            Job::tty(Destroy::SandboxReset("try".into()).args()).cwd("/space"),
            Job::tty(Destroy::SandboxRemove("try".into()).args()).cwd("/space"),
        ]
    );
}

/// Exit 0 reads the environments again; a failure says Falló and reads nothing.
pub fn a_sandbox_write_reads_dev_ls_again_only_when_it_worked() {
    let (mut cx, _, frame, _) = sandbox_page(0);
    frame.update(&mut cx, |v, cx| v.hub_sandbox(0, false, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::Destroy, Phase::Done(_)))
    ));
    assert_eq!(
        shown(&frame, &cx).unwrap().1,
        Load::Ready(vec![sandbox("try")]),
        "read again"
    );
    let (mut cx, _, frame, _) = sandbox_page(1);
    frame.update(&mut cx, |v, cx| v.hub_sandbox(0, true, cx));
    frame.update(&mut cx, |v, cx| v.hub_confirm(cx));
    cx.run_until_parked();
    assert!(matches!(
        dialog(&frame, &cx),
        Some((Kind::Destroy, Phase::Failed(_)))
    ));
}
