//! Host cases for the past conversations (#41): the picker lists what core finds, and a
//! rename or a delete of such a row is kept in the desktop's own file.

use super::*;
use aval_desktop::features::conversation::driver::{Command, Event};
use aval_desktop::features::history::picker::PickerEvent;
use aval_desktop::features::history::read::Found;
use aval_desktop::features::history::store::Held;
use aval_desktop_core::conversation::{StopReason, Update};
use aval_desktop_core::history::Record;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use std::path::Path;
use std::sync::mpsc;

pub fn a_found_session_can_be_renamed_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    let row = |id: &str, last| Record {
        id: id.into(),
        agent: "claude".into(),
        title: format!("prompt {id}"),
        last,
        ..Record::default()
    };
    let rows = vec![row("x", 2), row("y", 1)];
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_history(
            Held::open(Some(path.clone())),
            Arc::new(move |_, _| {
                Ok(Some(Found {
                    rows: rows.clone(),
                    ..Found::default()
                }))
            }),
        )
    });
    act(&mut cx, window, "history.open");
    let view = frame.read_with(&cx, |v, _| v.history_view()).unwrap();
    let titles = |cx: &VisualTestAppContext| view.read_with(cx, |v, _| v.titles());
    assert_eq!(titles(&cx), ["prompt x", "prompt y"]);
    for ev in [
        PickerEvent::Rename {
            record: row("x", 2),
            title: "Mi nombre".into(),
        },
        PickerEvent::Delete("y".into()),
    ] {
        view.update(&mut cx, |_, cx| cx.emit(ev));
        cx.run_until_parked();
    }
    assert_eq!(titles(&cx), ["Mi nombre"]);
    let kept = Held::open(Some(path)).store;
    assert_eq!(kept.records[0].title, "Mi nombre");
    assert_eq!(kept.deleted, ["y"]);
}

/// The folder, agent and loaded session of each start.
type Starts = Arc<Mutex<Vec<(String, String, Option<String>)>>>;
/// The window's end of each driver: dropping one would close its channel.
type Ends = Arc<Mutex<Vec<(mpsc::Receiver<Command>, UnboundedSender<Event>)>>>;

/// A window whose picker lists `x`, of another folder, and whose conversations are fake.
fn with_past() -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Starts,
    Ends,
) {
    let (mut cx, window, frame) = open();
    feed(&mut cx, window, ready(&[]));
    let (starts, ends) = (Starts::default(), Ends::default());
    let (started, kept) = (starts.clone(), ends.clone());
    frame.update(&mut cx, |v, _| {
        v.set_history(
            Held::open(None),
            Arc::new(|_, _| {
                Ok(Some(Found {
                    rows: vec![Record {
                        id: "x".into(),
                        agent: "codex".into(),
                        project: "/w/otro".into(),
                        title: "arregla el login".into(),
                        last: 1,
                        ..Record::default()
                    }],
                    ..Found::default()
                }))
            }),
        );
        v.set_conversation_spawn(Box::new(
            move |cwd: &Path, _: Option<&Path>, agent: &str, load: Option<&str>| {
                started.lock().unwrap().push((
                    cwd.to_string_lossy().into(),
                    agent.into(),
                    load.map(Into::into),
                ));
                let (tx, commands) = mpsc::channel();
                let (events, rx) = unbounded();
                kept.lock().unwrap().push((commands, events));
                (tx, rx)
            },
        ));
    });
    (cx, window, frame, starts, ends)
}

/// Enter on a row loads that session in its own folder; picking it again shows the
/// same conversation instead of starting a second agent.
pub fn resuming_opens_the_session_in_its_folder_once() {
    let (mut cx, window, frame, starts, _ends) = with_past();
    for _ in 0..2 {
        act(&mut cx, window, "history.open");
        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert!(frame.read_with(&cx, |v, _| v.history_view().is_none()));
        assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
        assert_eq!(
            *starts.lock().unwrap(),
            [("/w/otro".into(), "codex".into(), Some("x".into()))]
        );
    }
    // The keyboard is in the conversation: Esc closes it.
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert!(!frame.read_with(&cx, |v, _| v.conversation_open()));
}

/// A search that finds nothing starts a new conversation with its text.
pub fn a_new_conversation_from_the_picker_sends_the_text() {
    let (mut cx, window, frame, starts, ends) = with_past();
    act(&mut cx, window, "history.open");
    let view = frame.read_with(&cx, |v, _| v.history_view()).unwrap();
    view.update(&mut cx, |_, cx| {
        cx.emit(PickerEvent::NewWith("arregla el CI".into()))
    });
    cx.run_until_parked();
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
    let starts = starts.lock().unwrap();
    assert_eq!((starts.len(), &starts[0].2), (1, &None));
    let ends = ends.lock().unwrap();
    assert!(matches!(ends[0].0.try_recv(), Ok(Command::Prompt(t, _)) if t == "arregla el CI"));
}

/// A conversation started here is in the file from its first message, follows its turns,
/// and the picker shows it instead of loading it a second time.
pub fn a_conversation_started_here_is_kept_as_it_goes() {
    let (mut cx, window, frame, starts, ends) = with_past();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("history.json");
    frame.update(&mut cx, |v, _| {
        v.set_history(
            Held::open(Some(path.clone())),
            Arc::new(|_, _| Ok(Some(Found::default()))),
        )
    });
    act(&mut cx, window, "conversation.open");
    let session = frame
        .read_with(&cx, |v, _| v.conversation_session())
        .unwrap();
    session.update(&mut cx, |s, cx| s.suggest("arregla el CI", cx));
    let send = |cx: &mut VisualTestAppContext, event| {
        ends.lock().unwrap()[0].1.unbounded_send(event).unwrap();
        cx.run_until_parked();
    };
    let kept = || Held::open(Some(path.clone())).store.records;
    // The message may leave before the agent has given the session an id.
    send(&mut cx, Event::Started("s1".into()));
    assert_eq!(kept().len(), 1, "kept from its first message");
    send(
        &mut cx,
        Event::Update(Update::Answer("Hecho.\nYa pasa.".into())),
    );
    send(&mut cx, Event::Finished(StopReason::EndTurn));
    let rec = kept().remove(0);
    assert_eq!(
        (rec.id.as_str(), rec.agent.as_str(), rec.title.as_str()),
        ("s1", "claude", "arregla el CI")
    );
    assert_eq!((rec.answer.as_str(), rec.turns), ("Hecho.", Some(1)));
    assert!(rec.last > 0 && rec.project == starts.lock().unwrap()[0].0);
    act(&mut cx, window, "history.open");
    cx.simulate_keystrokes(window.into(), "enter");
    cx.run_until_parked();
    assert!(frame.read_with(&cx, |v, _| v.conversation_open()));
    assert_eq!(starts.lock().unwrap().len(), 1, "shown, not loaded again");
}
