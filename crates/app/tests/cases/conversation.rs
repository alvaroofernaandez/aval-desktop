//! The conversation in the window: it opens from its action over the pane area,
//! talks to the driver through the channels, and closing drops the driver's sender.

use super::*;
use aval_desktop::features::conversation::driver::{Command, Event};
use aval_desktop::features::conversation::session::SessionEvent;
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
    Arc<Mutex<Vec<String>>>,
);

fn opened() -> Opened {
    let (mut cx, window, frame) = open();
    feed(&mut cx, window, ready(&[]));
    let (tx, commands) = mpsc::channel();
    let (events, rx) = unbounded();
    let mut pair: Option<Pair> = Some((tx, rx));
    let spawns = Arc::new(Mutex::new(Vec::new()));
    let counted = spawns.clone();
    frame.update(&mut cx, |v, _| {
        v.set_conversation_spawn(Box::new(
            move |_: &Path, _: Option<&Path>, agent: &str, _: Option<&str>| {
                counted.lock().unwrap().push(agent.to_string());
                pair.take().expect("one conversation")
            },
        ));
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
    assert_eq!(*spawns.lock().unwrap(), ["claude"]);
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
    assert_eq!(*spawns.lock().unwrap(), ["claude"]);
}

/// Relay is read as the conversation opens and again as it moves, so the ring warns from
/// the thresholds relay has now; paused, it does not.
pub fn the_conversation_follows_relay() {
    use aval_desktop_core::conversation::{Update, chips::Level};
    let (mut cx, window, frame, _commands, events, _) = opened();
    let status = Arc::new(Mutex::new(super::hub_relay::relay(true)));
    let now = status.clone();
    let mut reads = super::hub::reads(0).0;
    reads.relay = Arc::new(move || Ok(Some(now.lock().unwrap().clone())));
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    act(&mut cx, window, "conversation.open");
    let usage = Update::Usage {
        used: 61,
        size: 100,
        cost_cents: None,
    };
    events.unbounded_send(Event::Update(usage)).unwrap();
    cx.run_until_parked();
    let context = |cx: &VisualTestAppContext| {
        let session = frame.read_with(cx, |v, _| v.conversation_session());
        session
            .unwrap()
            .read_with(cx, |s, _| s.chips(false).context)
    };
    assert_eq!(context(&cx), Some((61, Level::Full)));
    status.lock().unwrap().status.paused = true;
    events
        .unbounded_send(Event::Finished(StopReason::EndTurn))
        .unwrap();
    cx.run_until_parked();
    assert_eq!(context(&cx), Some((61, Level::Normal)));
}

/// "Ajustes" of the ring's card shows relay in the hub; what changed there is read
/// again when the sheet closes, without waiting for the agent.
pub fn the_ring_card_opens_relay_and_follows_what_changed_there() {
    use aval_desktop_core::conversation::{Update, chips::Level};
    use aval_desktop_core::hub::Page;
    let (mut cx, window, frame, _commands, events, _) = opened();
    let status = Arc::new(Mutex::new(super::hub_relay::relay(true)));
    let now = status.clone();
    let mut reads = super::hub::reads(0).0;
    reads.relay = Arc::new(move || Ok(Some(now.lock().unwrap().clone())));
    frame.update(&mut cx, |v, _| v.set_hub_reads(reads));
    act(&mut cx, window, "conversation.open");
    let usage = Update::Usage {
        used: 61,
        size: 100,
        cost_cents: None,
    };
    events.unbounded_send(Event::Update(usage)).unwrap();
    cx.run_until_parked();
    let session = frame.read_with(&cx, |v, _| v.conversation_session());
    let session = session.expect("open");
    session.update(&mut cx, |_, cx| cx.emit(SessionEvent::OpenRelay));
    cx.run_until_parked();
    let page = |cx: &VisualTestAppContext| frame.read_with(cx, |v, cx| v.hub_page(cx));
    assert_eq!(page(&cx), Some(Page::Relay));
    status.lock().unwrap().status.paused = true;
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(page(&cx), None);
    let context = session.read_with(&cx, |s, _| s.chips(false).context);
    assert_eq!(context, Some((61, Level::Normal)));
}

fn ask_review(cx: &mut VisualTestAppContext, frame: &Entity<FrameView>, file: &str) {
    let session = frame.read_with(cx, |v, _| v.conversation_session());
    let event = SessionEvent::OpenReview(Some(file.into()));
    session.expect("open").update(cx, |_, cx| cx.emit(event));
    cx.run_until_parked();
}

/// A file of the Cambios card shows the review in the place of the conversation; Esc
/// brings it back with the keys, and the agent never stopped.
pub fn a_changed_file_opens_the_review_and_esc_comes_back_to_the_conversation() {
    let dir = tempfile::tempdir().unwrap();
    let scripts = [REVIEW_OPEN, WATCH_OK, WRITER]
        .map(|s| Script::parse("review", s).unwrap())
        .into();
    let core = FakeCore::serve(dir.path(), scripts).unwrap();
    let (mut cx, window, frame, commands, _events, spawns) = opened();
    frame.update(&mut cx, |v, _| {
        v.set_review_socket(core.socket().to_path_buf());
        // Relay is read on its own connection, which the scripts do not have.
        v.set_hub_reads(super::hub::reads(0).0);
    });
    act(&mut cx, window, "conversation.open");
    ask_review(&mut cx, &frame, "/a.rs");
    assert_eq!(review_state(&cx, &frame), Some((ReviewState::Ready, 1)));
    assert!(!frame.read_with(&cx, |v, _| v.conversation_open()));
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(review_state(&cx, &frame), None);
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
    cx.simulate_keystrokes(window.into(), "h o l a enter");
    cx.run_until_parked();
    assert!(matches!(commands.try_recv(), Ok(Command::Prompt(t, _)) if t == "hola"));
    assert_eq!(*spawns.lock().unwrap(), ["claude"]);
    assert_eq!(core.finish(), Ok(()));
}

/// With core gone there is no review to show: the conversation stays.
pub fn a_review_that_does_not_open_leaves_the_conversation() {
    let dir = tempfile::tempdir().unwrap();
    let (mut cx, window, frame, _commands, _events, _) = opened();
    frame.update(&mut cx, |v, _| v.set_review_socket(dir.path().join("gone")));
    act(&mut cx, window, "conversation.open");
    ask_review(&mut cx, &frame, "/a.rs");
    assert_eq!(review_state(&cx, &frame), None);
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
}

/// Picking another agent in the box ends the conversation and starts a new one with it.
pub fn picking_another_agent_starts_a_new_conversation_with_it() {
    let (mut cx, window, frame) = open();
    feed(&mut cx, window, ready(&[]));
    let spawns = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::new(Mutex::new(Vec::new()));
    let (counted, held) = (spawns.clone(), kept.clone());
    frame.update(&mut cx, |v, _| {
        v.set_conversation_spawn(Box::new(
            move |_: &Path, _: Option<&Path>, agent: &str, _: Option<&str>| {
                counted.lock().unwrap().push(agent.to_string());
                let (tx, commands) = mpsc::channel();
                let (events, rx) = unbounded();
                held.lock().unwrap().push((commands, events));
                (tx, rx)
            },
        ));
    });
    act(&mut cx, window, "conversation.open");
    cx.simulate_keystrokes(window.into(), "ctrl-k down enter");
    cx.run_until_parked();
    assert_eq!(*spawns.lock().unwrap(), ["claude", "codex"]);
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
    let held = kept.lock().unwrap();
    assert_eq!(
        held[0].0.try_recv().err(),
        Some(TryRecvError::Disconnected),
        "the first agent ends"
    );
}

/// The window tells the box when the core link drops, and when it is back.
pub fn the_core_link_sets_the_box_offline() {
    let (mut cx, window, frame, _commands, _events, _) = opened();
    act(&mut cx, window, "conversation.open");
    let offline = |cx: &VisualTestAppContext| {
        let session = frame.read_with(cx, |v, _| v.conversation_session());
        session
            .expect("open")
            .read_with(cx, |s, _| s.composer().offline())
    };
    assert!(!offline(&cx));
    frame.update(&mut cx, |v, cx| v.set_core_connected(false, cx));
    assert!(offline(&cx));
    frame.update(&mut cx, |v, cx| v.set_core_connected(true, cx));
    assert!(!offline(&cx));
}

/// The picker's footer opens Settings.
pub fn the_picker_footer_opens_settings() {
    let (mut cx, window, frame, _commands, _events, _) = opened();
    act(&mut cx, window, "conversation.open");
    assert!(!frame.read_with(&cx, |v, _| v.dialog_open()));
    cx.simulate_keystrokes(window.into(), "ctrl-k up enter");
    cx.run_until_parked();
    assert!(frame.read_with(&cx, |v, _| v.dialog_open()));
}
