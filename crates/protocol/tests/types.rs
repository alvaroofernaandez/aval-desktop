use aval_desktop_protocol::errors::{CoreError, ErrorCode};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::*;
use serde_json::{Value, json};

fn decode<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}

#[test]
fn the_22_methods_of_the_contract() {
    let methods = [
        Hello::METHOD,
        Ls::METHOD,
        Run::METHOD,
        SendData::METHOD,
        Wait::METHOD,
        Kill::METHOD,
        Subscribe::METHOD,
        Agents::METHOD,
        Usage::METHOD,
        Focus::METHOD,
        UiShow::METHOD,
        UiAnswer::METHOD,
        UiWait::METHOD,
        TaskNew::METHOD,
        TaskLs::METHOD,
        TaskRm::METHOD,
        ReviewDiff::METHOD,
        ReviewLs::METHOD,
        ReviewAdd::METHOD,
        ReviewEdit::METHOD,
        ReviewRm::METHOD,
        ReviewSend::METHOD,
    ];
    assert_eq!(
        methods.join(" "),
        "hello ls run send wait kill subscribe agents usage focus ui.show ui.answer \
         ui.wait task.new task.ls task.rm review.diff review.ls review.add review.edit \
         review.rm review.send"
    );
}

#[test]
fn every_error_code_round_trips_and_an_unknown_one_is_kept() {
    let codes = [
        "version",
        "handshake",
        "peer",
        "bad_request",
        "not_found",
        "agent_busy",
        "ambiguous",
        "dirty",
        "has_children",
        "not_running",
        "timeout",
        "stale",
        "spawn",
        "internal",
    ];
    for code in codes {
        let parsed = ErrorCode::from(code.to_string());
        assert!(!matches!(parsed, ErrorCode::Unknown(_)), "{code}");
        assert_eq!(parsed.as_str(), code);
    }
    assert_eq!(
        ErrorCode::from("nope".to_string()),
        ErrorCode::Unknown("nope".into())
    );
}

#[test]
fn a_response_line_carries_its_result() {
    let got = Incoming::parse(br#"{"id":3,"result":{"version":1}}"#).unwrap();
    assert_eq!(
        got,
        Incoming::Response {
            id: 3,
            outcome: Ok(json!({"version": 1}))
        }
    );
}

#[test]
fn an_error_line_carries_its_code_and_id_zero_is_kept() {
    let got = Incoming::parse(br#"{"id":0,"error":{"code":"peer","message":"m"}}"#).unwrap();
    assert_eq!(
        got,
        Incoming::Response {
            id: 0,
            outcome: Err(CoreError {
                code: ErrorCode::Peer,
                message: "m".into()
            })
        }
    );
}

#[test]
fn an_event_line_is_an_event() {
    let line = br#"{"event":"terminal.resync","terminal":"t1","seq":9}"#;
    let Incoming::Event(raw) = Incoming::parse(line).unwrap() else {
        panic!("not an event");
    };
    assert_eq!(
        serde_json::from_value::<Event>(raw).unwrap(),
        Event::TerminalResync {
            terminal: "t1".into(),
            seq: 9
        }
    );
}

#[test]
fn params_leave_out_what_core_omits() {
    let kill = Kill {
        id: "t1".into(),
        children: false,
    };
    assert_eq!(serde_json::to_value(kill).unwrap(), json!({"id": "t1"}));
    assert_eq!(serde_json::to_value(Ls {}).unwrap(), json!({}));
    let sub = Subscribe {
        terminals: vec![],
        replay: true,
    };
    assert_eq!(serde_json::to_value(sub).unwrap(), json!({"replay": true}));
    let send = SendData {
        id: "t1".into(),
        data: b"ls\r".to_vec(),
    };
    assert_eq!(
        serde_json::to_value(send).unwrap(),
        json!({"id": "t1", "data": "bHMN"})
    );
}

#[test]
fn terminal_info_has_exit_code_and_optional_parent() {
    let info: TerminalInfo = decode(json!({
        "id": "t1", "command": ["zsh"], "cwd": "/w", "state": "alive", "exit_code": 0
    }));
    assert_eq!(info.state, TerminalState::Alive);
    assert_eq!(info.parent, None);
}

#[test]
fn wait_result_flattens_the_terminal_and_a_null_tail_is_empty() {
    let got: WaitResult = decode(json!({
        "id": "t1", "command": ["true"], "cwd": "/", "state": "exited", "exit_code": 137,
        "tail": null
    }));
    assert_eq!(got.terminal.exit_code, 137);
    assert!(got.tail.is_empty());
}

#[test]
fn review_ls_null_is_empty() {
    let got: Comments = decode(Value::Null);
    assert!(got.0.is_empty());
}

#[test]
fn terminal_output_omits_seq_zero() {
    let got: Event = decode(json!({"event": "terminal.output", "terminal": "t1", "data": "aGk="}));
    assert_eq!(
        got,
        Event::TerminalOutput {
            terminal: "t1".into(),
            data: b"hi".to_vec(),
            seq: 0
        }
    );
}

#[test]
fn model_changed_state_op_on_exit() {
    let got: Event = decode(json!({"event": "model.changed", "change":
        {"op": "state", "pane": "t3.pane", "state": "exited", "code": 137, "tail": "aGk="}}));
    let Event::ModelChanged { change } = got else {
        panic!("{got:?}")
    };
    assert_eq!(change.pane.as_deref(), Some("t3.pane"));
    assert_eq!(change.state, Some(TerminalState::Exited));
    assert_eq!(change.code, Some(137));
    assert_eq!(change.tail, b"hi");
}

#[test]
fn agent_state_ui_shown_and_unknown_events() {
    let agent: Event = decode(json!({"event": "agent.state", "terminal": "t1",
        "state": "blocked", "from": "working", "at": "2026-12-10T10:00:00Z"}));
    assert!(matches!(
        agent,
        Event::AgentState {
            state: AgentState::Blocked,
            ..
        }
    ));
    let ui: Event = decode(json!({"event": "ui.shown",
        "ui": {"id": "u1", "kind": "confirm", "rev": 2, "payload": {"q": "?"}}}));
    assert!(matches!(ui, Event::UiShown { ui } if ui.rev == 2));
    let future: Event = decode(json!({"event": "terminal.size", "terminal": "t1"}));
    assert_eq!(future, Event::Unknown);
}
