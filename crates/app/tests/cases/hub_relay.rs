//! Host cases for Relay (#49): what it reads as it opens, its disabled, error and
//! "needs a newer core" states, and Reintentar.

use super::hub::{reads, runner};
use super::*;
use aval_desktop::features::hub::reads::Reads;
use aval_desktop_core::hub::{Load, Page};
use aval_desktop_core::hub_relay::{Entry, Last, Relay, Status};

pub(super) fn relay(enabled: bool) -> Relay {
    Relay {
        status: Status {
            enabled,
            window: 200_000,
            runtime: "claude-code".into(),
            tier: "T1".into(),
            source: "exact".into(),
            err_pct: 0.8,
            repo: Some("/work/repo".into()),
            relays: 7,
            last: Some(Last {
                at: "2026-12-18T14:02:00+01:00".into(),
                trigger: "boundary-commit".into(),
                action: "steer".into(),
                tokens_before: 182_000,
                tokens_after: 10_000,
            }),
            ..Status::default()
        },
        log: vec![Entry {
            at: "2026-12-18T14:02:00+01:00".into(),
            trigger: "boundary-commit".into(),
            action: "steer".into(),
            tokens_before: 182_000,
            tokens_after: 10_000,
            relay_ms: Some(800),
            quality: Some((1, 0)),
        }],
    }
}

type Read = Arc<dyn Fn() -> Result<Option<Relay>, String> + Send + Sync>;

/// Fake relay reads that count each call; the first `fail` of them fail.
pub(super) fn fake(answer: Option<Relay>, fail: usize) -> (Read, Arc<Mutex<usize>>) {
    let calls = Arc::new(Mutex::new(0));
    let (c, left) = (calls.clone(), Arc::new(Mutex::new(fail)));
    let read = Arc::new(move || {
        *c.lock().unwrap() += 1;
        let mut left = left.lock().unwrap();
        if *left > 0 {
            *left -= 1;
            return Err("boom".into());
        }
        Ok(answer.clone())
    });
    (read, calls)
}

pub(super) fn open_page(
    read: Read,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        let mut r: Reads = reads(0).0;
        r.relay = read;
        v.set_hub_reads(r);
    });
    act(&mut cx, window, "hub.open_relay");
    cx.run_until_parked();
    (cx, window, frame)
}

pub(super) fn shown(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<Load<Relay>> {
    frame.read_with(cx, |v, cx| v.hub_relay(cx))
}

/// The page reads `relay.status` and the history as it opens, and again each time it is shown.
pub fn relay_reads_the_status_each_time_it_opens() {
    let (read, calls) = fake(Some(relay(true)), 0);
    let (mut cx, window, frame) = open_page(read);
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.hub_page(cx)),
        Some(Page::Relay)
    );
    assert_eq!(shown(&frame, &cx), Some(Load::Ready(relay(true))));
    assert_eq!(*calls.lock().unwrap(), 1);
    act(&mut cx, window, "hub.open_overview");
    act(&mut cx, window, "hub.open_relay");
    cx.run_until_parked();
    assert_eq!(*calls.lock().unwrap(), 2, "read again when shown again");
}

/// A relay that is off still loads: the page says so and offers to turn it on.
pub fn a_disabled_relay_still_loads() {
    let (read, _) = fake(Some(relay(false)), 0);
    let (cx, _, frame) = open_page(read);
    assert_eq!(shown(&frame, &cx), Some(Load::Ready(relay(false))));
}

/// A failed read says so and Reintentar reads again.
pub fn a_failed_relay_read_says_so_and_retry_reads_again() {
    let (read, calls) = fake(Some(relay(true)), 1);
    let (mut cx, _, frame) = open_page(read);
    assert_eq!(shown(&frame, &cx), Some(Load::Failed("boom".into())));
    frame.update(&mut cx, |v, cx| v.hub_read_relay(cx));
    cx.run_until_parked();
    assert_eq!(shown(&frame, &cx), Some(Load::Ready(relay(true))));
    assert_eq!(*calls.lock().unwrap(), 2);
}

/// A core without `relay.status` says it needs a newer one.
pub fn a_core_without_relay_status_needs_a_newer_one() {
    let (read, _) = fake(None, 0);
    let (cx, _, frame) = open_page(read);
    assert_eq!(shown(&frame, &cx), Some(Load::Unsupported));
}

/// Opens Relay on `answer` with a runner that exits `code`; returns the jobs it ran and the
/// read counter.
type Writing = (
    VisualTestAppContext,
    Entity<FrameView>,
    Arc<Mutex<Vec<aval_desktop::features::hub::runner::Job>>>,
    Arc<Mutex<usize>>,
);

fn writing(answer: Relay, code: i32) -> Writing {
    let (read, calls) = fake(Some(answer), 0);
    let (run, jobs) = runner(code, "");
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        let mut r: Reads = reads(0).0;
        r.relay = read;
        v.set_hub_reads(r);
        v.set_hub_runner(run);
    });
    act(&mut cx, window, "hub.open_relay");
    cx.run_until_parked();
    frame.update(&mut cx, |v, cx| {
        v.hub_set_folder(std::path::Path::new("/work/repo"), cx)
    });
    (cx, frame, jobs, calls)
}

/// Pausar runs `aval relay pause` in the space folder; on exit 0 the status is read again.
pub fn pausing_runs_the_cli_in_the_folder_and_reads_the_status_again() {
    let (mut cx, frame, jobs, calls) = writing(relay(true), 0);
    assert_eq!(*calls.lock().unwrap(), 1);
    frame.update(&mut cx, |v, cx| v.hub_relay_write(cx));
    cx.run_until_parked();
    let jobs = jobs.lock().unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].args, ["relay", "pause"]);
    assert_eq!(
        jobs[0].cwd.as_deref(),
        Some(std::path::Path::new("/work/repo"))
    );
    assert_eq!(*calls.lock().unwrap(), 2);
    assert_eq!(frame.read_with(&cx, |v, cx| v.hub_relay_error(cx)), None);
}

/// A non-zero exit shows why and does not read the status again.
pub fn a_failed_write_says_so_and_reads_nothing_again() {
    let (mut cx, frame, jobs, calls) = writing(relay(true), 1);
    frame.update(&mut cx, |v, cx| v.hub_relay_write(cx));
    cx.run_until_parked();
    assert_eq!(jobs.lock().unwrap().len(), 1);
    assert_eq!(*calls.lock().unwrap(), 1);
    assert!(
        frame
            .read_with(&cx, |v, cx| v.hub_relay_error(cx))
            .is_some()
    );
}

/// A disabled relay offers Activar, which runs `aval relay enable`.
pub fn enabling_a_disabled_relay_runs_relay_enable() {
    let (mut cx, frame, jobs, _calls) = writing(relay(false), 0);
    frame.update(&mut cx, |v, cx| v.hub_relay_write(cx));
    cx.run_until_parked();
    assert_eq!(jobs.lock().unwrap()[0].args, ["relay", "enable"]);
}
