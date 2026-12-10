//! The review session's calls over the real client, against a scripted core (#6).

use aval_desktop::features::review::link::{Link, agents, convert_row};
use aval_desktop::features::review::session::ReviewCore;
use aval_desktop_core::app_life::AgentState;
use aval_desktop_core::review::{Kind, Side, Status, Target};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::types::ReviewRow;

const CALLS: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@d", "method": "review.diff", "params": {"cwd": "/w"}}}
{"send": {"id": "@d", "result": {"root": "/private/w", "branch": "main", "files": [{"path": "a.rs", "status": "M", "add": 2, "del": 1}, {"path": "n.md", "status": "A", "untracked": true, "add": 3, "del": 0}]}}}
{"recv": {"id": "@r", "method": "review.diff", "params": {"cwd": "/w", "path": "a.rs"}}}
{"send": {"id": "@r", "result": {"root": "/private/w", "branch": "main", "files": [{"path": "a.rs", "status": "M", "add": 1, "del": 1, "rows": [{"kind": "@", "text": "@@ -1,2 +1,2 @@"}, {"kind": "-", "old": 1, "text": "a"}, {"kind": "+", "new": 1, "text": "b"}, {"kind": " ", "old": 2, "new": 2, "text": "c"}, {"kind": "\\", "text": "No newline"}]}]}}}
{"recv": {"id": "@ls", "method": "review.ls", "params": {"cwd": "/w"}}}
{"send": {"id": "@ls", "result": [{"id": "c1", "key": "a.rs:old:1", "path": "a.rs", "side": "old", "line": 1, "code": "a", "text": "why?"}]}}
{"recv": {"id": "@add", "method": "review.add", "params": {"cwd": "/w", "path": "a.rs", "side": "new", "line": 1, "code": "b", "text": "ok"}}}
{"send": {"id": "@add", "result": {"id": "c2", "key": "a.rs:new:1", "path": "a.rs", "side": "new", "line": 1, "code": "b", "text": "ok"}}}
{"recv": {"id": "@edit", "method": "review.edit", "params": {"cwd": "/w", "id": "c2", "text": "ok!"}}}
{"send": {"id": "@edit", "result": {"id": "c2", "key": "a.rs:new:1", "path": "a.rs", "side": "new", "line": 1, "code": "b", "text": "ok!"}}}
{"recv": {"id": "@rm", "method": "review.rm", "params": {"cwd": "/w", "id": "c2"}}}
{"send": {"id": "@rm", "result": {}}}
{"recv": {"id": "@send", "method": "review.send", "params": {"cwd": "/w", "terminal": "t1"}}}
{"send": {"id": "@send", "error": {"code": "agent_busy", "message": "busy"}}}
{"recv": {"id": "@ag", "method": "agents"}}
{"send": {"id": "@ag", "result": [{"terminal": "t1", "state": "working", "since": "2026-01-01T00:00:00Z"}, {"terminal": "t2", "state": "idle", "since": "2026-01-01T00:00:00Z"}]}}
"#;

#[test]
fn every_call_of_the_session_reaches_core_with_its_parameters() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![Script::parse("review", CALLS).unwrap()]).unwrap();
    let mut link = Link::new(Connection::open(core.socket()).unwrap());

    let diff = link.diff("/w").unwrap();
    assert_eq!(diff.root, "/private/w");
    assert_eq!(diff.files.len(), 2);
    assert_eq!(diff.files[0].status, Status::Modified);
    assert_eq!(diff.files[1].status, Status::Added);
    assert!(diff.files[1].untracked);

    let rows = link.rows("/w", "a.rs").unwrap();
    let kinds: Vec<_> = rows.iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        [
            Kind::Hunk,
            Kind::Del,
            Kind::Add,
            Kind::Context,
            Kind::NoNewline
        ]
    );
    assert_eq!((rows[1].old, rows[2].new), (1, 1));

    let kept = link.comments("/w").unwrap();
    assert_eq!(kept[0].side, Side::Old);
    assert_eq!(kept[0].text, "why?");

    let target = Target {
        path: "a.rs".into(),
        side: Side::New,
        line: 1,
        code: "b".into(),
    };
    assert_eq!(link.add("/w", &target, "ok").unwrap().id, "c2");
    assert_eq!(link.edit("/w", "c2", "ok!").unwrap().text, "ok!");
    link.remove("/w", "c2").unwrap();

    let refused = link.send("/w", "t1").unwrap_err();
    assert_eq!(refused.code, "agent_busy");

    let found = agents(&mut link).unwrap();
    assert_eq!(found[0].terminal, "t1");
    assert_eq!(found[0].state, AgentState::Working);
    assert_eq!(found[1].state, AgentState::Idle);
    core.finish().unwrap();
}

#[test]
fn a_row_kind_core_never_sends_is_dropped() {
    let row = |kind: &str| ReviewRow {
        kind: kind.into(),
        old: 0,
        new: 0,
        text: String::new(),
    };
    assert!(convert_row(&row("?")).is_none());
    assert_eq!(convert_row(&row("+")).unwrap().kind, Kind::Add);
}
