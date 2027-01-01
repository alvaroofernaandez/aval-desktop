//! Host cases for the plan view (#11): it opens on the focused pane's folder
//! and follows the plan file and the run files without a reload.

use std::fs;
use std::time::Duration;

use super::*;
use aval_desktop::features::plan::load::{Loaded, Shown};
use aval_desktop::features::workspace::link::Update;
use aval_desktop_core::plan::{RunState, Status, Tests};
use aval_desktop_protocol::runs::RunInfo;

fn in_folder(
    repo: &std::path::Path,
    runs: &std::path::Path,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    let mut tree = tree();
    for tab in tree.workspaces.iter_mut().flat_map(|s| &mut s.tabs) {
        for terminal in tab.panes.values_mut() {
            terminal.cwd = repo.to_string_lossy().into();
        }
    }
    frame.update(&mut cx, |view, _| {
        view.set_plan_runs_dir(runs.to_path_buf())
    });
    let ws = Workspace {
        tree,
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    (cx, window, frame)
}

fn loaded(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Option<Loaded> {
    frame.read_with(cx, |v, cx| v.plan_loaded(cx))
}

fn statuses(loaded: Option<Loaded>) -> Vec<Status> {
    match loaded.map(|l| l.shown) {
        Some(Shown::Plan(model)) => model.rows.iter().map(|r| r.status).collect(),
        _ => Vec::new(),
    }
}

/// Real time passes for the file watcher: look until `want` holds or 5 s go by.
fn until(
    cx: &mut VisualTestAppContext,
    frame: &Entity<FrameView>,
    want: impl Fn(Vec<Status>) -> bool,
) -> bool {
    for _ in 0..100 {
        cx.run_until_parked();
        if want(statuses(loaded(cx, frame))) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// `plan.open` shows the plan of the folder with its run, a ticked box is seen
/// without a reload, and the same action closes it.
pub fn the_plan_opens_on_the_pane_folder_and_follows_the_file() {
    let repo = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let tasks = repo.path().join("odd/tasks");
    fs::create_dir_all(&tasks).unwrap();
    fs::write(tasks.join("a.md"), "- [ ] **T1** one\n- [ ] **T2** two\n").unwrap();
    fs::write(
        state.path().join("r1.json"),
        r#"{"id":"r1","file":"odd/tasks/a.md","item":"T1","path":"/p","branch":"nope","terminal":"t","state":"running","started":1}"#,
    )
    .unwrap();
    let (mut cx, window, frame) = in_folder(repo.path(), state.path());
    assert!(loaded(&cx, &frame).is_none());
    act(&mut cx, window, "plan.open");
    let running = [Status::Run(RunState::Running), Status::Todo];
    assert!(until(&mut cx, &frame, |s| s == running), "shows the run");
    fs::write(tasks.join("a.md"), "- [x] **T1** one\n- [ ] **T2** two\n").unwrap();
    assert!(
        until(&mut cx, &frame, |s| s == [Status::Done, Status::Todo]),
        "a ticked box is seen without a reload"
    );
    act(&mut cx, window, "plan.open");
    assert!(loaded(&cx, &frame).is_none(), "the same action closes it");
}

fn info(state: &str, tests: Option<(u32, u32)>) -> RunInfo {
    let tests = tests.map_or(String::new(), |(p, t)| {
        format!(r#","tests":{{"passed":{p},"total":{t}}}"#)
    });
    serde_json::from_str(&format!(
        r#"{{"id":"r1","file":"odd/tasks/a.md","item":"T1","path":"/p","branch":"nope","terminal":"t","state":"{state}","started":1{tests}}}"#
    ))
    .unwrap()
}

fn rows(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Vec<(Status, Option<Tests>)> {
    match loaded(cx, frame).map(|l| l.shown) {
        Some(Shown::Plan(model)) => model.rows.iter().map(|r| (r.status, r.tests)).collect(),
        _ => Vec::new(),
    }
}

fn until_rows(
    cx: &mut VisualTestAppContext,
    frame: &Entity<FrameView>,
    want: &[(Status, Option<Tests>)],
) -> bool {
    for _ in 0..100 {
        cx.run_until_parked();
        if rows(cx, frame) == want {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// With runs from core (no run file on disk), the row shows the run and its
/// tests, and a `run.changed` moves the state with no reload.
pub fn the_plan_takes_runs_from_core_with_tests_and_follows_run_changed() {
    let repo = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let tasks = repo.path().join("odd/tasks");
    fs::create_dir_all(&tasks).unwrap();
    fs::write(tasks.join("a.md"), "- [ ] **T1** one\n- [ ] **T2** two\n").unwrap();
    let (mut cx, window, frame) = in_folder(repo.path(), state.path());
    frame.update(&mut cx, |v, cx| {
        v.on_runs(Some(vec![info("running", Some((6, 9)))]), cx)
    });
    act(&mut cx, window, "plan.open");
    let tests = Some(Tests {
        passed: 6,
        total: 9,
    });
    let want = |s| [(Status::Run(s), tests), (Status::Todo, None)];
    assert!(
        until_rows(&mut cx, &frame, &want(RunState::Running)),
        "core's run and its 6/9: {:?}",
        rows(&cx, &frame)
    );
    frame.update(&mut cx, |v, cx| {
        v.on_run_changed(info("blocked", Some((6, 9))), false, cx)
    });
    assert!(
        until_rows(&mut cx, &frame, &want(RunState::Blocked)),
        "a run.changed updates the row: {:?}",
        rows(&cx, &frame)
    );
    frame.update(&mut cx, |v, cx| {
        v.on_run_changed(info("blocked", Some((6, 9))), true, cx)
    });
    assert!(
        until_rows(
            &mut cx,
            &frame,
            &[(Status::Todo, None), (Status::Todo, None)]
        ),
        "a removed run is gone: {:?}",
        rows(&cx, &frame)
    );
}

/// A reconnect to a core without `runs.ls` hands the plan back to the run files.
pub fn a_core_without_runs_ls_gives_the_plan_back_to_the_run_files() {
    let repo = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let tasks = repo.path().join("odd/tasks");
    fs::create_dir_all(&tasks).unwrap();
    fs::write(tasks.join("a.md"), "- [ ] **T1** one\n").unwrap();
    fs::write(
        state.path().join("r1.json"),
        r#"{"id":"r1","file":"odd/tasks/a.md","item":"T1","path":"/p","branch":"nope","terminal":"t","state":"running","started":1}"#,
    )
    .unwrap();
    let (mut cx, window, frame) = in_folder(repo.path(), state.path());
    frame.update(&mut cx, |v, cx| {
        v.on_runs(Some(vec![info("blocked", None)]), cx)
    });
    act(&mut cx, window, "plan.open");
    assert!(
        until_rows(&mut cx, &frame, &[(Status::Run(RunState::Blocked), None)]),
        "core's run first: {:?}",
        rows(&cx, &frame)
    );
    frame.update(&mut cx, |v, cx| v.on_runs(None, cx));
    assert!(
        until_rows(&mut cx, &frame, &[(Status::Run(RunState::Running), None)]),
        "the disk run after a core without runs.ls: {:?}",
        rows(&cx, &frame)
    );
}

/// A `run.changed` through the window's follow loop redraws the plan, not the frame.
pub fn a_run_changed_does_not_notify_the_frame() {
    let repo = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let (mut cx, _window, frame) = in_folder(repo.path(), state.path());
    let notified = std::rc::Rc::new(std::cell::Cell::new(0));
    let seen = notified.clone();
    let _sub = cx.update(|app| app.observe(&frame, move |_, _| seen.set(seen.get() + 1)));
    let (tx, rx) = futures::channel::mpsc::unbounded();
    cx.update(|app| aval_desktop::features::workspace::window::follow(frame.downgrade(), rx, app));
    cx.run_until_parked();
    let before = notified.get();
    let run = Update::RunChanged {
        run: info("running", None),
        removed: false,
    };
    tx.unbounded_send(Update::Runs(Some(vec![]))).unwrap();
    tx.unbounded_send(run).unwrap();
    cx.run_until_parked();
    assert_eq!(notified.get(), before, "no frame redraw for run updates");
}

/// The Tareas chip shows the plan of the folder the conversation runs in, says so when
/// that folder has none, and closes it the second time.
pub fn the_tasks_chip_opens_the_plan_of_the_conversations_folder() {
    use aval_desktop::features::conversation::session::SessionEvent;
    let repo = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let (mut cx, window, frame) = in_folder(repo.path(), state.path());
    frame.update(&mut cx, |v, _| {
        v.set_conversation_spawn(Box::new(|_, _, _, _| {
            (
                std::sync::mpsc::channel().0,
                futures::channel::mpsc::unbounded().1,
            )
        }));
    });
    act(&mut cx, window, "conversation.open");
    let session = frame
        .read_with(&cx, |v, _| v.conversation_session())
        .unwrap();
    let click = |cx: &mut VisualTestAppContext| {
        session.update(cx, |_, cx| cx.emit(SessionEvent::OpenPlan));
        cx.run_until_parked();
    };
    click(&mut cx);
    let shown = loaded(&cx, &frame).map(|l| l.shown);
    assert!(
        matches!(shown, Some(Shown::None)),
        "no plan, and it says so"
    );
    click(&mut cx);
    assert!(loaded(&cx, &frame).is_none(), "the second click closes it");
    let tasks = repo.path().join("odd/tasks");
    fs::create_dir_all(&tasks).unwrap();
    fs::write(tasks.join("a.md"), "- [ ] **T1** one\n").unwrap();
    click(&mut cx);
    assert!(until(&mut cx, &frame, |s| s == [Status::Todo]));
}
