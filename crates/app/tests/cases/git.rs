//! Host cases for the git panel (#19); they share the helpers of `host.rs`.

use super::*;
use aval_desktop::features::git::view::Load;
use aval_desktop_core::git::{Commit, Phase};

/// One terminal whose folder is `cwd`.
fn tree_in(cwd: &str) -> Tree {
    let terminal = Terminal {
        id: "g.t".into(),
        cwd: cwd.into(),
        command: vec!["zsh".into()],
        state: State::Alive,
        exit_code: 0,
        parent_id: None,
    };
    let tab = Tab {
        id: "g".into(),
        name: "g".into(),
        layout: Node::Pane { pane: "g.p".into() },
        panes: [("g.p".to_string(), terminal)].into_iter().collect(),
    };
    Tree {
        workspaces: vec![Space {
            id: "s".into(),
            name: "s".into(),
            tabs: vec![tab],
        }],
        stale: false,
        model: true,
    }
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

/// `git.open` reads the focused pane's repository and shows its branch and
/// files; the same action closes the panel; outside a repository the panel
/// shows git's own message.
pub fn git_open_shows_the_repository_and_the_same_key_closes_it() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    git(dir.path(), &["add", "a.txt"]);
    let (mut cx, window, frame) = open_with(Guard::default());
    let ws = Workspace {
        tree: tree_in(dir.path().to_str().unwrap()),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    assert_eq!(frame.read_with(&cx, |v, cx| v.git_load(cx)), None);
    act(&mut cx, window, "git.open");
    let load = frame.read_with(&cx, |v, cx| v.git_load(cx));
    let Some(Load::Ready(snap)) = load else {
        panic!("not read: {load:?}");
    };
    assert_eq!(snap.status.branch.as_deref(), Some("main"));
    assert_eq!(snap.sections.staged.len(), 1);
    act(&mut cx, window, "git.open");
    assert_eq!(frame.read_with(&cx, |v, cx| v.git_load(cx)), None);
}

pub fn git_open_outside_a_repository_shows_gits_message() {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, window, frame) = open_with(Guard::default());
    let ws = Workspace {
        tree: tree_in(dir.path().to_str().unwrap()),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    act(&mut cx, window, "git.open");
    let load = frame.read_with(&cx, |v, cx| v.git_load(cx));
    assert!(
        matches!(&load, Some(Load::Failed(m)) if m.contains("not a git repository")),
        "{load:?}"
    );
}

/// With the panel focused, `s` stages the file under the cursor and, once it
/// is staged, unstages it.
pub fn s_stages_and_unstages_the_focused_file() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    let (mut cx, window, frame) = open_with(Guard::default());
    let ws = Workspace {
        tree: tree_in(dir.path().to_str().unwrap()),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    act(&mut cx, window, "git.open");
    let counts = |cx: &VisualTestAppContext| match frame.read_with(cx, |v, cx| v.git_load(cx)) {
        Some(Load::Ready(snap)) => (snap.sections.staged.len(), snap.sections.unstaged.len()),
        other => panic!("not read: {other:?}"),
    };
    assert_eq!(counts(&cx), (0, 1));
    cx.simulate_keystrokes(window.into(), "s");
    cx.run_until_parked();
    assert_eq!(counts(&cx), (1, 0));
    cx.simulate_keystrokes(window.into(), "s");
    cx.run_until_parked();
    assert_eq!(counts(&cx), (0, 1));
}

/// A new repository with `a.txt` staged and `b.txt` left unstaged, the panel
/// open on it and `message` typed.
fn staged_and_open(
    dir: &std::path::Path,
    message: &str,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "t"]);
    git(dir, &["config", "user.email", "t@t"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    std::fs::write(dir.join("b.txt"), "two\n").unwrap();
    git(dir, &["add", "a.txt"]);
    let (mut cx, window, frame) = open_with(Guard::default());
    let ws = Workspace {
        tree: tree_in(dir.to_str().unwrap()),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    act(&mut cx, window, "git.open");
    frame.update(&mut cx, |view, cx| view.git_type(message, cx));
    (cx, window, frame)
}

fn commit_of(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Option<Commit> {
    frame.read_with(cx, |v, cx| v.git_commit(cx))
}

fn head(dir: &std::path::Path) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Cmd+Enter opens the preview, Enter runs it and the result names the hash;
/// the unstaged file stays out and the message field is empty again.
pub fn a_commit_goes_through_preview_and_result_and_leaves_unstaged_files_out() {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, window, frame) = staged_and_open(dir.path(), "first");
    cx.simulate_keystrokes(window.into(), "cmd-enter");
    cx.run_until_parked();
    let preview = commit_of(&cx, &frame).expect("the preview is up");
    assert_eq!(preview.phase, Phase::Preview);
    assert_eq!(preview.card().title, "Commit de 1 archivo en main");
    assert_eq!(preview.left_out, 1);
    cx.simulate_keystrokes(window.into(), "enter");
    cx.run_until_parked();
    let done = commit_of(&cx, &frame).expect("the result is up");
    assert_eq!(done.phase, Phase::Done(head(dir.path())));
    match frame.read_with(&cx, |v, cx| v.git_load(cx)) {
        Some(Load::Ready(snap)) => {
            assert!(snap.sections.staged.is_empty());
            assert_eq!(snap.sections.unstaged.len(), 1, "b.txt stays out");
        }
        other => panic!("not read: {other:?}"),
    }
    cx.simulate_keystrokes(window.into(), "escape");
    assert_eq!(commit_of(&cx, &frame), None, "Esc closes the result");
}

/// Esc on the preview cancels: nothing is committed.
pub fn esc_on_the_preview_cancels_the_commit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, window, frame) = staged_and_open(dir.path(), "first");
    cx.simulate_keystrokes(window.into(), "cmd-enter");
    cx.run_until_parked();
    assert!(commit_of(&cx, &frame).is_some());
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(commit_of(&cx, &frame), None);
    assert_eq!(head(dir.path()), "", "no commit was made");
}

/// With no message the chord opens nothing.
pub fn no_message_no_preview() {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, window, frame) = staged_and_open(dir.path(), "  ");
    cx.simulate_keystrokes(window.into(), "cmd-enter");
    cx.run_until_parked();
    assert_eq!(commit_of(&cx, &frame), None);
}

/// A hook that refuses shows its output on the card and changes nothing.
#[cfg(unix)]
pub fn a_failing_hook_shows_its_output_and_keeps_the_staged_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, window, frame) = staged_and_open(dir.path(), "first");
    let hook = dir.path().join(".git/hooks/pre-commit");
    std::fs::write(&hook, "#!/bin/sh\necho hook says no\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    cx.simulate_keystrokes(window.into(), "cmd-enter");
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "enter");
    cx.run_until_parked();
    let failed = commit_of(&cx, &frame).expect("the failure is up");
    assert_eq!(failed.card().title, "El commit falló");
    assert!(failed.card().body.contains("hook says no"), "{failed:?}");
    match frame.read_with(&cx, |v, cx| v.git_load(cx)) {
        Some(Load::Ready(snap)) => assert_eq!(snap.sections.staged.len(), 1),
        other => panic!("not read: {other:?}"),
    }
}

fn two_branches(dir: &std::path::Path) {
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "t"]);
    git(dir, &["config", "user.email", "t@t"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(dir, &["add", "a.txt"]);
    git(dir, &["commit", "-q", "-m", "first"]);
    git(dir, &["switch", "-q", "-c", "other"]);
    std::fs::write(dir.join("a.txt"), "other\n").unwrap();
    git(dir, &["commit", "-q", "-am", "second"]);
    git(dir, &["switch", "-q", "main"]);
}

fn open_on(
    dir: &std::path::Path,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open_with(Guard::default());
    let ws = Workspace {
        tree: tree_in(dir.to_str().unwrap()),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    act(&mut cx, window, "git.open");
    (cx, window, frame)
}

fn branch_of(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Option<String> {
    match frame.read_with(cx, |v, cx| v.git_load(cx)) {
        Some(Load::Ready(snap)) => snap.status.branch,
        _ => None,
    }
}

/// Right opens Ramas; down and Enter switch to the other branch.
pub fn the_branches_tab_switches_with_the_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    two_branches(dir.path());
    let (mut cx, window, frame) = open_on(dir.path());
    cx.simulate_keystrokes(window.into(), "right down enter");
    cx.run_until_parked();
    assert_eq!(branch_of(&cx, &frame).as_deref(), Some("other"));
    assert_eq!(frame.read_with(&cx, |v, cx| v.git_notice(cx)), None);
}

/// A switch git refuses shows its message and the branch stays.
pub fn a_refused_switch_shows_gits_error_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    two_branches(dir.path());
    std::fs::write(dir.path().join("a.txt"), "dirty\n").unwrap();
    let (mut cx, window, frame) = open_on(dir.path());
    cx.simulate_keystrokes(window.into(), "right down enter");
    cx.run_until_parked();
    let notice = frame
        .read_with(&cx, |v, cx| v.git_notice(cx))
        .expect("a notice");
    assert!(notice.starts_with("No se pudo cambiar de rama"), "{notice}");
    assert_eq!(branch_of(&cx, &frame).as_deref(), Some("main"));
}

/// A click on the commit card's scrim must not take the keys from it: Esc still cancels (#220).
pub fn esc_cancels_the_commit_card_after_a_click_on_its_scrim() {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, window, frame) = staged_and_open(dir.path(), "first");
    cx.simulate_keystrokes(window.into(), "cmd-enter");
    cx.run_until_parked();
    assert!(commit_of(&cx, &frame).is_some());
    super::overlays::click_scrim_then_esc(&mut cx, window, (10., 300.));
    assert_eq!(commit_of(&cx, &frame), None);
}
