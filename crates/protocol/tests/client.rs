use std::path::PathBuf;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::framing::MAX_LINE;
use aval_desktop_protocol::types::*;
use serde_json::json;

fn fixture(name: &str) -> Script {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    Script::load(&path).unwrap()
}

fn serve(names: &[&str]) -> (tempfile::TempDir, FakeCore) {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), names.iter().map(|n| fixture(n)).collect()).unwrap();
    (dir, core)
}

fn code(err: ClientError) -> ErrorCode {
    match err {
        ClientError::Core(e) => e.code,
        other => panic!("not a core error: {other:?}"),
    }
}

#[test]
fn ids_start_at_one_after_hello() {
    let script = Script::parse(
        "ids.jsonl",
        r#"{"recv": {"id": 1, "method": "hello", "params": {"version": 1}}}
{"send": {"id": 1, "result": {"version": 1}}}
{"recv": {"id": 2, "method": "ls"}}
{"send": {"id": 2, "result": []}}"#,
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![script]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.call(&Ls {}).unwrap(), vec![]);
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn a_version_refused_hello_is_the_version_error() {
    let script = Script::parse(
        "version.jsonl",
        r#"{"recv": {"id": "@h", "method": "hello"}}
{"send": {"id": "@h", "error": {"code": "version", "message": "the client speaks version 1, this core 2"}}}"#,
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![script]).unwrap();
    let err = Connection::open(core.socket()).unwrap_err();
    assert_eq!(code(err), ErrorCode::Version);
}

#[test]
fn every_short_method_reaches_core_and_decodes() {
    let (_dir, core) = serve(&["methods"]);
    let mut c = Connection::open(core.socket()).unwrap();
    let s = |v: &str| v.to_string();

    assert_eq!(c.call(&Ls {}).unwrap()[0].id, "t1");
    let run = Run {
        command: vec![s("claude")],
        cwd: s("/w"),
        workspace: Some(s("w1")),
        restart: true,
        size: CellSize::new(100, 30),
        ..Run::default()
    };
    assert_eq!(c.call(&run).unwrap().id, "t2");
    c.call(&SendData {
        id: s("t2"),
        data: b"hi\r".to_vec(),
    })
    .unwrap();
    c.call(&Resize {
        id: s("t2"),
        size: CellSize::new(90, 25).unwrap(),
    })
    .unwrap();
    c.call(&Kill {
        id: s("t2"),
        children: true,
    })
    .unwrap();
    assert_eq!(c.call(&Agents {}).unwrap()[0].state, AgentState::Working);
    assert_eq!(c.call(&Usage {}).unwrap()[0].spend_usd, None);
    c.call(&Focus { focused: true }).unwrap();
    let show = UiShow {
        id: None,
        kind: s("confirm"),
        payload: json!({"q": "ok?"}),
    };
    assert_eq!(
        c.call(&show).unwrap(),
        UiShowResult {
            id: s("u1"),
            rev: 1
        }
    );
    c.call(&UiAnswer {
        id: s("u1"),
        rev: 1,
        answer: json!(true),
    })
    .unwrap();
    let panels = c.call(&UiLs {}).unwrap();
    assert_eq!(panels.len(), 1);
    assert_eq!(
        (panels[0].id.as_str(), panels[0].rev, panels[0].answered),
        ("u1", 2, false)
    );
    assert_eq!(panels[0].payload, json!({"q": "ok?"}));
    let task = c
        .call(&TaskNew {
            cwd: s("/w"),
            name: s("fix"),
            base: None,
        })
        .unwrap();
    assert_eq!(task.workspace, "task-fix");
    assert!(c.call(&TaskLs { cwd: s("/w") }).unwrap().is_empty());
    assert!(
        c.call(&TaskRm {
            cwd: s("/w"),
            name: s("fix")
        })
        .unwrap()
        .branch_kept
    );
    let diff = c
        .call(&ReviewDiff {
            cwd: s("/w"),
            path: Some(s("a.rs")),
        })
        .unwrap();
    assert_eq!(diff.files[0].rows[0].new, 3);
    assert!(
        c.call(&ReviewLs {
            cwd: s("/w"),
            machine: None
        })
        .unwrap()
        .0
        .is_empty()
    );
    let add = ReviewAdd {
        cwd: s("/w"),
        machine: None,
        path: s("a.rs"),
        side: s("new"),
        line: 3,
        code: s("x"),
        text: s("why?"),
    };
    assert_eq!(c.call(&add).unwrap().id, "c1");
    let edit = ReviewEdit {
        cwd: s("/w"),
        machine: None,
        id: s("c1"),
        text: s("why not?"),
    };
    assert_eq!(c.call(&edit).unwrap().text, "why not?");
    c.call(&ReviewRm {
        cwd: s("/w"),
        machine: None,
        id: s("c1"),
    })
    .unwrap();
    let send = ReviewSend {
        cwd: s("/w"),
        terminal: Some(s("t2")),
        ..ReviewSend::default()
    };
    assert_eq!(c.call(&send).unwrap().sent, 1);
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn every_error_code_reaches_the_caller_and_the_connection_stays_usable() {
    let (_dir, core) = serve(&["errors"]);
    let mut c = Connection::open(core.socket()).unwrap();
    let want = [
        ErrorCode::Version,
        ErrorCode::Handshake,
        ErrorCode::Peer,
        ErrorCode::BadRequest,
        ErrorCode::NotFound,
        ErrorCode::AgentBusy,
        ErrorCode::Ambiguous,
        ErrorCode::Dirty,
        ErrorCode::HasChildren,
        ErrorCode::NotRunning,
        ErrorCode::Timeout,
        ErrorCode::Stale,
        ErrorCode::Spawn,
        ErrorCode::Internal,
        // An error with id 0 is the error of the current call.
        ErrorCode::BadRequest,
    ];
    for code_want in want {
        assert_eq!(code(c.call(&Ls {}).unwrap_err()), code_want);
    }
    assert_eq!(c.call(&Ls {}).unwrap(), vec![]);
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn a_request_over_max_line_is_refused_and_the_connection_stays_usable() {
    let (_dir, core) = serve(&["errors"]);
    let mut c = Connection::open(core.socket()).unwrap();
    let big = SendData {
        id: "t1".into(),
        data: vec![0; MAX_LINE],
    };
    assert!(matches!(c.call(&big), Err(ClientError::Io(_))));
    assert_eq!(code(c.call(&Ls {}).unwrap_err()), ErrorCode::Version);
}

#[test]
fn subscribe_streams_the_six_events_in_order_then_ends() {
    let (_dir, core) = serve(&["events"]);
    let events = Connection::open(core.socket())
        .unwrap()
        .subscribe(&Subscribe {
            terminals: vec![],
            replay: true,
        })
        .unwrap();
    let got: Vec<Event> = events.iter().collect();
    let names: Vec<&str> = got
        .iter()
        .map(|e| match e {
            Event::TerminalOutput { .. } => "terminal.output",
            Event::AgentState { .. } => "agent.state",
            Event::TerminalExit { .. } => "terminal.exit",
            Event::TerminalGap { .. } => "terminal.gap",
            Event::TerminalResync { .. } => "terminal.resync",
            Event::ModelChanged { .. } => "model.changed",
            Event::UiShown { .. } => "ui.shown",
            Event::DiffChanged { .. } => "diff.changed",
            Event::NotifyChanged { .. } => "notify.changed",
            Event::RunChanged { .. } => "run.changed",
            Event::DeckProgress { .. } => "deck.progress",
            Event::Unknown => "unknown",
        })
        .collect();
    assert_eq!(
        names,
        [
            "terminal.output",
            "agent.state",
            "terminal.gap",
            "terminal.resync",
            "model.changed",
            "ui.shown"
        ]
    );
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn wait_and_ui_wait_answer_on_their_connection() {
    let (_dir, core) = serve(&["waits"]);
    let mut c = Connection::open(core.socket()).unwrap();
    let done = c
        .call(&Wait {
            id: "t2".into(),
            timeout_ms: Some(5000),
        })
        .unwrap();
    assert_eq!(done.tail, b"done");
    let answer = c
        .call(&UiWait {
            id: "u1".into(),
            rev: 1,
            timeout_ms: Some(5000),
        })
        .unwrap();
    assert_eq!(answer.answer, json!({"ok": true}));
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn closing_a_waiting_connection_cancels_the_wait() {
    let (_dir, core) = serve(&["wait-cancelled"]);
    let mut c = Connection::open(core.socket()).unwrap();
    let closer = c.closer().unwrap();
    let waiting = std::thread::spawn(move || {
        c.call(&Wait {
            id: "t2".into(),
            timeout_ms: None,
        })
    });
    // The fake reads the wait, then blocks on a line that never comes.
    std::thread::sleep(std::time::Duration::from_millis(50));
    closer.close();
    assert!(waiting.join().unwrap().is_err());
    let err = core.finish().unwrap_err();
    assert!(err.contains("connection closed"), "{err}");
}

#[test]
fn a_call_by_method_name_sends_the_params_as_given() {
    let script = Script::parse(
        "by-name.jsonl",
        r#"{"recv": {"id": "@a", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@a", "result": {"version": 1}}}
{"recv": {"id": "@b", "method": "send", "params": {"id": "t1"}}}
{"send": {"id": "@b", "error": {"code": "bad_request", "message": "data is missing"}}}
{"recv": {"id": "@c", "method": "usage"}}
{"send": {"id": "@c", "result": [{"provider": "pi", "share_percent": null}]}}"#,
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![script]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let err = conn.call_value("send", &json!({"id": "t1"})).unwrap_err();
    assert_eq!(code(err), ErrorCode::BadRequest);
    let usage = conn.call_value("usage", &json!({})).unwrap();
    assert_eq!(usage, json!([{"provider": "pi", "share_percent": null}]));
    drop(conn);
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn raw_events_arrive_unchanged_and_in_order() {
    let (_dir, core) = serve(&["events"]);
    let mut conn = Connection::open(core.socket()).unwrap();
    let subscribed = conn.call_value("subscribe", &json!({"replay": true}));
    assert_eq!(subscribed.unwrap(), json!({}));
    let events: Vec<serde_json::Value> = conn.events().iter().collect();
    assert_eq!(events.len(), 6);
    assert_eq!(
        events[1],
        json!({"event": "agent.state", "terminal": "t1", "state": "blocked", "from": "working", "at": "2026-12-10T10:00:00Z"})
    );
    assert_eq!(events[4]["change"]["pane"], "t1.pane");
    assert_eq!(core.finish(), Ok(()));
}
