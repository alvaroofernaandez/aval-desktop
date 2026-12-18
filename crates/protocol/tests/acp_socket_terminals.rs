//! The terminal mapping over a fake core: `run`, a per-terminal `subscribe`, `wait`, `kill`.

use std::time::{Duration, Instant};

use aval_desktop_protocol::acp::socket_terminals::SocketTerminals;
use aval_desktop_protocol::acp::terminals::{CoreTerminals, Seen};
use aval_desktop_protocol::fake::{FakeCore, Script};

const HELLO: &str = r#"{"recv": {"id": "@h", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@h", "result": {"version": 1}}}
"#;

fn script(name: &str, rest: &str) -> Script {
    Script::parse(name, &format!("{HELLO}{rest}")).unwrap()
}

#[test]
fn run_subscribes_wait_and_kill_go_to_core() {
    let dir = tempfile::tempdir().unwrap();
    let scripts = vec![
        script(
            "run",
            r#"{"recv": {"id": "@r", "method": "run", "params": {"command": ["cargo", "test"], "cwd": "/w"}}}
{"send": {"id": "@r", "result": {"id": "t9"}}}"#,
        ),
        script(
            "subscribe",
            r#"{"recv": {"id": "@s", "method": "subscribe", "params": {"terminals": ["t9"], "replay": true}}}
{"send": {"id": "@s", "result": {}}}
{"send": {"event": "terminal.output", "terminal": "t9", "data": "aGk=", "seq": 0}}
{"send": {"event": "terminal.exit", "terminal": "t9", "exit_code": 2}}"#,
        ),
        script(
            "wait",
            r#"{"recv": {"id": "@w", "method": "wait", "params": {"id": "t9"}}}
{"send": {"id": "@w", "result": {"id": "t9", "command": ["cargo"], "cwd": "/w", "state": "exited", "exit_code": 2, "tail": ""}}}"#,
        ),
        script(
            "kill",
            r#"{"recv": {"id": "@k", "method": "kill", "params": {"id": "t9"}}}
{"send": {"id": "@k", "result": {}}}"#,
        ),
    ];
    let core = FakeCore::serve(dir.path(), scripts).unwrap();
    let mut t = SocketTerminals::new(Some(core.socket().to_path_buf()));
    assert_eq!(
        t.run(vec!["cargo".into(), "test".into()], "/w"),
        Ok("t9".into())
    );
    let mut seen = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while seen.len() < 2 && Instant::now() < deadline {
        seen.extend(t.drain());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        seen,
        vec![
            ("t9".to_string(), Seen::Output(b"hi".to_vec())),
            ("t9".to_string(), Seen::Exit(2)),
        ]
    );
    assert_eq!(t.wait("t9"), Ok(2));
    assert_eq!(t.kill("t9"), Ok(()));
    core.finish().unwrap();
}

#[test]
fn without_a_core_every_call_says_so() {
    let mut t = SocketTerminals::new(None);
    assert!(t.run(vec!["ls".into()], "/w").is_err());
    assert!(t.wait("t1").is_err());
    assert!(t.kill("t1").is_err());
}
