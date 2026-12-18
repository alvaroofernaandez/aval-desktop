use aval_desktop_protocol::acp::terminals::Terminals;
use aval_desktop_protocol::fake::acp::RecordingCore;
use serde_json::{Value, json};

fn created(cap: usize) -> Terminals<RecordingCore> {
    let mut t = Terminals::new(RecordingCore::default(), cap);
    let made = t
        .handle(
            "terminal/create",
            &json!({"sessionId": "s", "command": "cargo", "args": ["test", "-q"], "cwd": "/work"}),
        )
        .unwrap()
        .unwrap();
    assert_eq!(made, json!({"terminalId": "core-1"}));
    t
}

fn ask(t: &mut Terminals<RecordingCore>, method: &str) -> Result<Value, String> {
    t.handle(method, &json!({"sessionId": "s", "terminalId": "core-1"}))
        .unwrap()
}

#[test]
fn create_runs_through_core_and_returns_its_id() {
    let t = created(1024);
    assert_eq!(t.core().calls, ["run cargo test -q @ /work"]);
}

#[test]
fn output_returns_what_core_printed_and_marks_truncation_over_the_cap() {
    let mut t = created(8);
    t.feed("core-1", b"hello ");
    let first = ask(&mut t, "terminal/output").unwrap();
    assert_eq!(first["output"], "hello ");
    assert_eq!(first["truncated"], false);
    t.feed("core-1", b"world!!");
    let second = ask(&mut t, "terminal/output").unwrap();
    assert_eq!(
        (&second["output"], &second["truncated"]),
        (&json!(" world!!"), &json!(true))
    );
}

#[test]
fn wait_for_exit_calls_wait_and_the_exit_is_remembered() {
    let mut t = created(1024);
    t.core_mut().exit_code = 101;
    assert_eq!(
        ask(&mut t, "terminal/wait_for_exit").unwrap(),
        json!({"exitCode": 101})
    );
    assert_eq!(
        ask(&mut t, "terminal/output").unwrap()["exitStatus"],
        json!({"exitCode": 101})
    );
}

#[test]
fn release_kills_a_live_terminal_and_forgets_it() {
    let mut t = created(1024);
    ask(&mut t, "terminal/release").unwrap();
    assert_eq!(
        t.core().calls.last().map(String::as_str),
        Some("kill core-1")
    );
    assert!(ask(&mut t, "terminal/output").is_err());
}

#[test]
fn release_does_not_kill_a_terminal_that_already_ended() {
    let mut t = created(1024);
    ask(&mut t, "terminal/wait_for_exit").unwrap();
    ask(&mut t, "terminal/release").unwrap();
    assert!(!t.core().calls.iter().any(|c| c.starts_with("kill")));
}

#[test]
fn kill_asks_core_and_other_methods_are_not_ours() {
    let mut t = created(1024);
    ask(&mut t, "terminal/kill").unwrap();
    assert_eq!(
        t.core().calls.last().map(String::as_str),
        Some("kill core-1")
    );
    assert!(t.handle("fs/read_text_file", &json!({})).is_none());
}
