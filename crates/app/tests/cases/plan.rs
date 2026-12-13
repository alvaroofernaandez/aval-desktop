//! Host cases for the plan view (#11): it opens on the focused pane's folder
//! and follows the plan file and the run files without a reload.

use std::fs;
use std::time::Duration;

use super::*;
use aval_desktop::features::plan::load::{Loaded, Shown};
use aval_desktop_core::plan::{RunState, Status};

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
