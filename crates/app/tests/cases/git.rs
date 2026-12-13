//! Host cases for the git panel (#19); they share the helpers of `host.rs`.

use super::*;
use aval_desktop::features::git::view::Load;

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
