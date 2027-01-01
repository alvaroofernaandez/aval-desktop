use aval_desktop_protocol::errors::{CoreError, ErrorCode};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::*;
use serde_json::{Value, json};

fn decode<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}

#[test]
fn the_25_methods_of_the_contract() {
    let methods = [
        Hello::METHOD,
        Ls::METHOD,
        Run::METHOD,
        SendData::METHOD,
        Resize::METHOD,
        Wait::METHOD,
        Kill::METHOD,
        Subscribe::METHOD,
        Agents::METHOD,
        Usage::METHOD,
        Focus::METHOD,
        UiShow::METHOD,
        UiAnswer::METHOD,
        UiLs::METHOD,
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
        ReviewWatch::METHOD,
        ReviewUnwatch::METHOD,
    ];
    assert_eq!(
        methods.join(" "),
        "hello ls run send resize wait kill subscribe agents usage focus ui.show ui.answer \
         ui.ls ui.wait task.new task.ls task.rm review.diff review.ls review.add review.edit \
         review.rm review.send review.watch review.unwatch"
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
                message: "m".into(),
                data: None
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

#[test]
fn run_carries_restart_and_a_whole_size_and_resize_its_cells() {
    let bare = Run {
        command: vec!["zsh".into()],
        cwd: "/w".into(),
        ..Run::default()
    };
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        json!({"command": ["zsh"], "cwd": "/w"}),
        "older cores see the old request"
    );
    let run = Run {
        restart: true,
        size: CellSize::new(100, 30),
        ..bare
    };
    assert_eq!(
        serde_json::to_value(&run).unwrap(),
        json!({"command": ["zsh"], "cwd": "/w", "restart": true, "cols": 100, "rows": 30})
    );
    let resize = Resize {
        id: "t1".into(),
        size: CellSize::new(90, 25).unwrap(),
    };
    assert_eq!(
        serde_json::to_value(&resize).unwrap(),
        json!({"id": "t1", "cols": 90, "rows": 25})
    );
}

#[test]
fn a_size_of_zero_is_not_a_size() {
    assert!(CellSize::new(0, 24).is_none());
    assert!(CellSize::new(80, 0).is_none());
    assert!(CellSize::new(65535, 1).is_some());
}

#[test]
fn a_blocked_agent_carries_kind_msg_and_tool_and_a_later_state_none() {
    let blocked: Event = decode(json!({"event": "agent.state", "terminal": "t1",
        "state": "blocked", "from": "working", "at": "2026-12-10T10:00:00Z",
        "kind": "permission", "msg": "approve Bash: ls", "tool": "Bash"}));
    let Event::AgentState {
        kind, msg, tool, ..
    } = blocked
    else {
        panic!("{blocked:?}")
    };
    assert_eq!(kind, Some(BlockKind::Permission));
    assert_eq!(msg.as_deref(), Some("approve Bash: ls"));
    assert_eq!(tool.as_deref(), Some("Bash"));
    let later: Event = decode(json!({"event": "agent.state", "terminal": "t1",
        "state": "working", "from": "blocked", "at": "2026-12-10T10:01:00Z"}));
    let Event::AgentState {
        kind, msg, tool, ..
    } = later
    else {
        panic!("{later:?}")
    };
    assert_eq!((kind, msg, tool), (None, None, None));
}

#[test]
fn the_agents_result_carries_the_prompt_and_a_new_kind_is_kept_as_unknown() {
    let got: Vec<AgentInfo> = decode(json!([
        {"terminal": "t1", "state": "blocked", "since": "2026-12-10T10:00:00Z",
         "kind": "auth", "msg": "log in"},
        {"terminal": "t2", "state": "blocked", "since": "2026-12-10T10:00:00Z",
         "kind": "telepathy"},
        {"terminal": "t3", "state": "working", "since": "2026-12-10T10:00:00Z"}
    ]));
    assert_eq!(got[0].kind, Some(BlockKind::Auth));
    assert_eq!(got[0].msg.as_deref(), Some("log in"));
    assert_eq!(got[1].kind, Some(BlockKind::Unknown));
    assert_eq!((got[2].kind, got[2].msg.as_deref()), (None, None));
}

#[test]
fn terminal_exit_carries_the_exit_code_and_zero_is_sent() {
    let got: Event = decode(json!({"event": "terminal.exit", "terminal": "t3", "exit_code": 0}));
    assert_eq!(
        got,
        Event::TerminalExit {
            terminal: "t3".into(),
            exit_code: 0
        }
    );
}

#[test]
fn diff_changed_names_the_root_as_git_prints_it() {
    let got: Event = decode(json!({"event": "diff.changed", "root": "/private/var/w"}));
    assert_eq!(
        got,
        Event::DiffChanged {
            root: "/private/var/w".into()
        }
    );
}

#[test]
fn a_refused_task_rm_names_the_terminals_that_run() {
    let error = |data: Value| -> CoreError {
        let mut e = json!({"code": "has_children", "message": "fix has running terminals: t1 t2"});
        if !data.is_null() {
            e["data"] = data;
        }
        serde_json::from_value(e).unwrap()
    };
    let refused = error(json!({"terminals": ["t1", "t2"]}));
    assert_eq!(running_terminals(&refused), ["t1", "t2"]);
    for other in [Value::Null, json!({"problems": []})] {
        assert!(running_terminals(&error(other)).is_empty());
    }
}
