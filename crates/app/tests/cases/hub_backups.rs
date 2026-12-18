//! Host cases for Copias de seguridad (#48): the lists it reads when it opens, its
//! empty, error and "needs a newer core" states, and Reintentar.

use super::hub::reads;
use super::*;
use aval_desktop::features::hub::backups::BackupReads;
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_backups::{Backup, Sandbox};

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
