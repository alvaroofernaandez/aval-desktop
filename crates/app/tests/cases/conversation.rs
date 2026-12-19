//! The conversation in the window: it opens from its action over the pane area,
//! talks to the driver through the channels, and closing drops the driver's sender.

use super::*;
use aval_desktop::features::conversation::driver::{Command, Event};
use aval_desktop_core::conversation::StopReason;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

type Pair = (Sender<Command>, UnboundedReceiver<Event>);

type Opened = (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Receiver<Command>,
    UnboundedSender<Event>,
    Arc<Mutex<usize>>,
);

fn opened() -> Opened {
    let (mut cx, window, frame) = open();
    let (tx, commands) = mpsc::channel();
    let (events, rx) = unbounded();
    let mut pair: Option<Pair> = Some((tx, rx));
    let spawns = Arc::new(Mutex::new(0));
    let counted = spawns.clone();
    frame.update(&mut cx, |v, _| {
        v.set_conversation_spawn(Box::new(move |_: &Path, _: Option<&Path>| {
            *counted.lock().unwrap() += 1;
            pair.take().expect("one conversation")
        }));
    });
    (cx, window, frame, commands, events, spawns)
}

/// `conversation.open` mounts the conversation and starts the driver once; typing and
/// Enter reach it; Esc closes it and drops the sender, which ends `aval acp`.
pub fn the_conversation_opens_talks_and_closing_drops_the_driver() {
    let (mut cx, window, frame, commands, events, spawns) = opened();
    assert!(!frame.read_with(&cx, |v, _| v.conversation_open()));
    act(&mut cx, window, "conversation.open");
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
    assert_eq!(*spawns.lock().unwrap(), 1);
    cx.simulate_keystrokes(window.into(), "h o l a enter");
    cx.run_until_parked();
    assert!(matches!(commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "hola"));
    // Esc twice while the turn runs cancels it; once it ends, Esc closes.
    cx.simulate_keystrokes(window.into(), "escape escape");
    cx.run_until_parked();
    assert!(matches!(commands.try_recv(), Ok(Command::Cancel)));
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
    events
        .unbounded_send(Event::Finished(StopReason::EndTurn))
        .unwrap();
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert!(!frame.read_with(&cx, |v, _| v.conversation_open()));
    assert_eq!(commands.try_recv().err(), Some(TryRecvError::Disconnected));
}

/// The action again closes it, like the board.
pub fn the_action_again_closes_the_conversation() {
    let (mut cx, window, frame, commands, _events, _) = opened();
    act(&mut cx, window, "conversation.open");
    act(&mut cx, window, "conversation.open");
    assert!(!frame.read_with(&cx, |v, _| v.conversation_open()));
    assert_eq!(commands.try_recv().err(), Some(TryRecvError::Disconnected));
}

/// "Abrir en la terminal" shows the terminal and hides the conversation, but the
/// driver and the agent keep running: dropping the sender would kill that terminal.
pub fn opening_a_terminal_from_a_card_hides_the_conversation_and_keeps_the_agent() {
    let (mut cx, window, frame, commands, _events, spawns) = opened();
    act(&mut cx, window, "conversation.open");
    let session = frame
        .read_with(&cx, |v, _| v.conversation_session())
        .expect("open");
    session.update(&mut cx, |s, cx| {
        s.set_openable(["t9".to_string()].into(), cx);
        s.open_terminal("t9", cx);
    });
    // This handle would keep the session, and its sender, alive by itself.
    drop(session);
    cx.run_until_parked();
    assert!(
        !frame.read_with(&cx, |v, _| v.conversation_open()),
        "hidden"
    );
    assert_eq!(commands.try_recv().err(), Some(TryRecvError::Empty));
    // The action brings the same conversation back: no second agent.
    act(&mut cx, window, "conversation.open");
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
    assert_eq!(*spawns.lock().unwrap(), 1);
}
