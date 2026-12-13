//! Host cases for closing: what a close leaves to reopen, and the question a
//! tab close asks when an agent works in it.

use super::tabs::{bar_event, on_nav};
use super::*;
use aval_desktop::features::workspace::titlebar::TitleBarEvent;

/// A guard whose core says what `agents` do and answers each call with `replies`.
fn core(agents: Vec<(&str, AgentState)>, replies: Vec<Reply>) -> (Guard, Arc<Mutex<Vec<Cmd>>>) {
    let (mut guard, sent) = calling(replies);
    let probed = self::guard(vec![], agents, &Rc::default());
    guard.probe = probed.probe;
    (guard, sent)
}

fn close_sent(pane: &str, children: bool) -> Cmd {
    Cmd::Close {
        pane: pane.into(),
        children,
    }
}

/// An idle pane closes with no dialog, and then it can come back with a notice.
pub fn closing_an_idle_pane_makes_it_reopenable() {
    let (guard, sent) = core(vec![("t1.bottom.term", AgentState::Idle)], vec![]);
    let (mut cx, window, frame) = on_nav(guard);
    assert!(!frame.read_with(&cx, |v, _| v.can_reopen()));
    act(&mut cx, window, "pane.close");
    assert_eq!(*sent.lock().unwrap(), [close_sent("t1.bottom", false)]);
    assert!(frame.read_with(&cx, |v, _| v.can_reopen()));
    assert_eq!(
        frame.read_with(&cx, |v, _| v.notice()).as_deref(),
        Some("Se cerró zsh")
    );
}

/// Core refusing the close leaves the pane where it is: nothing to reopen.
pub fn a_refused_close_leaves_nothing_to_reopen() {
    let (guard, _) = core(vec![], vec![Reply::Failed("peer".into())]);
    let (mut cx, window, frame) = on_nav(guard);
    act(&mut cx, window, "pane.close");
    assert!(!frame.read_with(&cx, |v, _| v.can_reopen()));
    assert_eq!(frame.read_with(&cx, |v, _| v.notice()), None);
}

/// A working agent in the tab makes one dialog; "stop" closes every pane and
/// stops what they started.
pub fn closing_a_tab_with_a_working_agent_asks_first() {
    let (guard, sent) = core(vec![("t1.top.term", AgentState::Working)], vec![]);
    let (mut cx, window, frame) = on_nav(guard);
    bar_event(&mut cx, &frame, TitleBarEvent::CloseTab(0));
    assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "asks first");
    assert!(sent.lock().unwrap().is_empty(), "nothing closed yet");
    let done = window
        .update(&mut cx, |view, window, cx| {
            view.dialog_activate("stop", window, cx)
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(done, Done::Stopped);
    let mut sent: Vec<String> = sent
        .lock()
        .unwrap()
        .iter()
        .map(|c| format!("{c:?}"))
        .collect();
    sent.sort();
    let mut want: Vec<String> = ["t1.bottom", "t1.l", "t1.top"]
        .iter()
        .map(|p| format!("{:?}", close_sent(p, true)))
        .collect();
    want.sort();
    assert_eq!(sent, want);
    assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
}

/// Idle panes only: the tab closes at once.
pub fn closing_a_tab_of_idle_panes_needs_no_dialog() {
    let (guard, sent) = core(vec![("t1.top.term", AgentState::Idle)], vec![]);
    let (mut cx, _window, frame) = on_nav(guard);
    bar_event(&mut cx, &frame, TitleBarEvent::CloseTab(0));
    assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
    assert_eq!(sent.lock().unwrap().len(), 3);
}

/// A tree whose focused pane `main.p0` runs in `/gone`; the others are in `/work`.
fn gone_model() -> Tree {
    let mut tree = Tree {
        model: true,
        ..tree()
    };
    for (id, terminal) in tree.workspaces[0].tabs[0].panes.iter_mut() {
        terminal.cwd = if id == "main.p0" { "/gone" } else { "/work" }.into();
    }
    tree
}

type Gone = (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Arc<Mutex<Vec<Cmd>>>,
);

/// A window on `gone_model` where only the folders in `there` exist; with
/// `agent`, an agent runs in the focused pane.
fn on_gone(there: &[&str], agent: bool) -> Gone {
    let (mut guard, sent) = calling(vec![]);
    let folders: Vec<String> = there.iter().map(|s| s.to_string()).collect();
    guard.exists = Some(Box::new(move |path| folders.iter().any(|f| f == path)));
    let (mut cx, window, frame) = open_with(guard);
    let ws = Workspace {
        tree: gone_model(),
        agents: Roster::from_snapshot(match agent {
            true => vec![self::agent("main.t0", Live::Idle, None)],
            false => vec![],
        }),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    cx.run_until_parked();
    (cx, window, frame, sent)
}

/// A new tab or split from a pane whose folder is gone starts in the
/// workspace folder, and says so.
pub fn a_new_terminal_from_a_missing_folder_opens_in_the_workspace_folder() {
    let (mut cx, window, frame, sent) = on_gone(&["/work"], false);
    assert_eq!(frame.read_with(&cx, |v, _| v.folder_notice()), None);
    act(&mut cx, window, "tab.new");
    act(&mut cx, window, "pane.split_right");
    let sent = sent.lock().unwrap();
    assert!(
        matches!(&sent[0], Cmd::NewTab { cwd, .. } if cwd == "/work"),
        "{sent:?}"
    );
    assert!(
        matches!(&sent[1], Cmd::Split { cwd, .. } if cwd == "/work"),
        "{sent:?}"
    );
    assert_eq!(
        frame.read_with(&cx, |v, _| v.folder_notice()).as_deref(),
        Some(
            "Su carpeta no está, así que este terminal se abrió en la carpeta del espacio de trabajo."
        )
    );
}

/// A folder that is there needs no notice.
pub fn a_new_terminal_from_a_folder_that_exists_says_nothing() {
    let (mut cx, window, frame, sent) = on_gone(&["/work", "/gone"], false);
    act(&mut cx, window, "pane.split_right");
    assert!(matches!(&sent.lock().unwrap()[0], Cmd::Split { cwd, .. } if cwd == "/gone"));
    assert_eq!(frame.read_with(&cx, |v, _| v.folder_notice()), None);
}

/// An agent tab shown in a folder that is gone asks what to do; "Cerrar
/// pestaña" closes its panes.
pub fn an_agent_tab_in_a_missing_folder_shows_the_card() {
    let (mut cx, window, frame, sent) = on_gone(&["/work"], true);
    assert!(frame.read_with(&cx, |v, _| v.dialog_open()), "the card");
    assert!(sent.lock().unwrap().is_empty());
    window
        .update(&mut cx, |view, window, cx| {
            view.dialog_activate("close", window, cx)
        })
        .unwrap();
    cx.run_until_parked();
    assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
    // The calls run on the background executor: their order is not promised.
    let mut sent: Vec<String> = sent
        .lock()
        .unwrap()
        .iter()
        .map(|c| format!("{c:?}"))
        .collect();
    sent.sort();
    let want: Vec<String> = ["main.p0", "main.p1", "main.p2"]
        .iter()
        .map(|p| format!("{:?}", close_sent(p, true)))
        .collect();
    assert_eq!(sent, want);
}

/// "Nueva conversación en el espacio de trabajo" opens a tab in the workspace
/// folder and closes the old one.
pub fn the_card_opens_a_new_tab_in_the_workspace_folder() {
    let (mut cx, window, _, sent) = on_gone(&["/work"], true);
    window
        .update(&mut cx, |view, window, cx| {
            view.dialog_activate("new", window, cx)
        })
        .unwrap();
    cx.run_until_parked();
    let sent = sent.lock().unwrap();
    let new_tab = |c: &&Cmd| matches!(c, Cmd::NewTab { cwd, workspace, .. } if cwd == "/work" && workspace == "aval");
    assert_eq!(sent.iter().filter(new_tab).count(), 1, "{sent:?}");
    let closes = sent
        .iter()
        .filter(|c| matches!(c, Cmd::Close { children: true, .. }));
    assert_eq!(closes.count(), 3, "the old tab is closed: {sent:?}");
}

/// A terminal in a missing folder has no card: only an agent does.
pub fn a_terminal_tab_in_a_missing_folder_shows_no_card() {
    let (mut guard, _) = calling(vec![]);
    guard.exists = Some(Box::new(|path| path == "/work"));
    let (mut cx, window, frame) = open_with(guard);
    let ws = Workspace {
        tree: gone_model(),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    cx.run_until_parked();
    assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
}
