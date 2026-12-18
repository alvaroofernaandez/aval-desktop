//! The link side of the plan's runs: `runs.ls` after subscribe, gated on
//! `hello.methods`, and `run.changed` forwarded (#229).

use aval_desktop::features::workspace::link::{follow_with, runs_snapshot};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::link::startup;

fn core(dir: &std::path::Path, scripts: &[&str]) -> FakeCore {
    let scripts = scripts
        .iter()
        .map(|s| Script::parse("runs", s).unwrap())
        .collect();
    FakeCore::serve(dir, scripts).unwrap()
}

const RUN: &str = r#"{"id": "r1", "file": "odd/tasks/a.md", "item": "T1", "path": "/p", "branch": "b", "terminal": "t1", "state": "running", "started": "2026-12-18T10:00:00Z", "tests": {"passed": 6, "total": 9}}"#;

#[test]
fn runs_ls_is_called_when_hello_lists_it() {
    let script = format!(
        r#"{{"recv": {{"id": "@h", "method": "hello"}}}}
{{"send": {{"id": "@h", "result": {{"version": 1, "methods": ["hello", "runs.ls"]}}}}}}
{{"recv": {{"id": "@r", "method": "runs.ls", "params": {{}}}}}}
{{"send": {{"id": "@r", "result": [{RUN}]}}}}
"#
    );
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path(), &[&script]);
    let mut conn = Connection::open(core.socket()).unwrap();
    let runs = runs_snapshot(&mut conn).expect("core serves runs.ls");
    core.finish().unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].tests.map(|t| (t.passed, t.total)), Some((6, 9)));
}

#[test]
fn a_core_without_runs_ls_in_hello_is_not_asked() {
    // The script has no runs.ls step: a request for it would fail `finish`.
    let script = r#"{"recv": {"id": "@h", "method": "hello"}}
{"send": {"id": "@h", "result": {"version": 1, "methods": ["hello", "notify.get"]}}}
"#;
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path(), &[script]);
    let mut conn = Connection::open(core.socket()).unwrap();
    assert!(runs_snapshot(&mut conn).is_none());
    drop(conn);
    core.finish().unwrap();
}

#[test]
fn run_changed_reaches_the_ui_with_removed() {
    let subscribed = format!(
        r#"{{"recv": {{"id": "@hello", "method": "hello"}}}}
{{"send": {{"id": "@hello", "result": {{"version": 1}}}}}}
{{"recv": {{"id": "@sub", "method": "subscribe", "params": {{"replay": true}}}}}}
{{"send": {{"id": "@sub", "result": {{}}}}}}
{{"send": {{"event": "run.changed", "removed": false, "run": {RUN}}}}}
{{"send": {{"event": "run.changed", "removed": true, "run": {RUN}}}}}
"#
    );
    let requests = r#"{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@ls", "method": "ls"}}
{"send": {"id": "@ls", "result": []}}
{"recv": {"id": "@m", "method": "model"}}
{"send": {"id": "@m", "error": {"code": "bad_request", "message": "no"}}}
{"recv": {"id": "@a", "method": "agents"}}
{"send": {"id": "@a", "result": []}}
{"recv": {"id": "@f", "method": "focus", "params": {"focused": true}}}
{"send": {"id": "@f", "result": {}}}
"#;
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path(), &[&subscribed, requests]);
    let session = startup(core.socket(), &[], true).unwrap();
    let mut got = Vec::new();
    follow_with(
        session,
        None,
        |_| {},
        |_| {},
        |_| {},
        |run, removed| got.push((run.id, run.tests.map(|t| t.total), removed)),
    );
    core.finish().unwrap();
    assert_eq!(
        got,
        [("r1".into(), Some(9), false), ("r1".into(), Some(9), true)]
    );
}
