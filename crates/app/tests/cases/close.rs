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
