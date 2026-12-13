//! Starting the agent of a dragged card, over the fake core.

use aval_desktop::features::kanban::start::start;
use aval_desktop_protocol::fake::{FakeCore, Script};

const STARTED: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@new", "method": "task.new", "params": {"cwd": "/repo", "name": "issue-13"}}}
{"send": {"id": "@new", "result": {"name": "issue-13", "path": "/repo-wt/issue-13", "branch": "issue-13", "port": 3100, "workspace": "w1"}}}
{"recv": {"id": "@run", "method": "run", "params": {"command": ["claude"], "cwd": "/repo-wt/issue-13", "workspace": "w1"}}}
{"send": {"id": "@run", "result": {"id": "t9"}}}
"#;

const NO_TASK: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@new", "method": "task.new"}}
{"send": {"id": "@new", "error": {"code": "bad_request", "message": "not a repository"}}}
"#;

fn serve(script: &str) -> (tempfile::TempDir, FakeCore) {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![Script::parse("start", script).unwrap()]).unwrap();
    (dir, core)
}

#[test]
fn the_task_is_made_and_the_agent_runs_in_its_worktree() {
    let (_dir, core) = serve(STARTED);
    let command = vec!["claude".to_string()];
    let terminal = start(core.socket(), "/repo", 13, &command).unwrap();
    assert_eq!(terminal, "t9");
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn a_refused_task_runs_nothing() {
    let (_dir, core) = serve(NO_TASK);
    let command = vec!["claude".to_string()];
    let err = start(core.socket(), "/repo", 13, &command).unwrap_err();
    assert!(err.to_string().contains("not a repository"), "{err}");
    assert_eq!(core.finish(), Ok(()), "no `run` after a refused `task.new`");
}
