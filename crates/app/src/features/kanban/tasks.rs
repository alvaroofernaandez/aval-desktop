//! The agent tasks of a repository: `task.ls` from core, and the terminal of
//! each task from core's `runs.ls`, or from the run files when core does not
//! serve it (docs/core-contract.md section 11).

use std::path::Path;

use aval_desktop_core::hub::serves;
use aval_desktop_core::kanban::{RunRef, Task, parse_run};
use aval_desktop_core::plan::Tests;
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::runs::RunsLs;
use aval_desktop_protocol::types::TaskLs;

/// The run files in `dir`, oldest first; a missing folder or a file that does
/// not read is skipped.
pub fn runs(dir: &Path) -> Vec<RunRef> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut runs: Vec<RunRef> = files
        .filter_map(Result::ok)
        .filter_map(|f| std::fs::read_to_string(f.path()).ok())
        .filter_map(|json| parse_run(&json))
        .collect();
    runs.sort_by(|a, b| a.started.cmp(&b.started));
    runs
}

/// The runs of core, oldest first; `None` when it does not serve `runs.ls` or
/// the call fails, and the run files are read instead.
fn core_runs(conn: &mut Connection) -> Option<Vec<RunRef>> {
    if !serves(&conn.hello().methods, "runs.ls") {
        return None;
    }
    let runs = conn
        .call(&RunsLs {})
        .inspect_err(|err| tracing::warn!("runs not listed: {err}"))
        .ok()?;
    Some(
        runs.into_iter()
            .map(|r| RunRef {
                branch: r.branch,
                terminal: r.terminal,
                tests: r.tests.map(|t| Tests {
                    passed: t.passed,
                    total: t.total,
                }),
                started: r.started.to_string(),
            })
            .collect(),
    )
}

/// The tasks of `cwd`, each with the terminal and tests of its newest run. `None` when core
/// cannot be reached.
pub fn load(socket: &Path, cwd: &str, runs_dir: Option<&Path>) -> Option<Vec<Task>> {
    let mut conn = Connection::open(socket).ok()?;
    let infos = conn.call(&TaskLs { cwd: cwd.into() }).ok()?;
    let runs = core_runs(&mut conn).unwrap_or_else(|| runs_dir.map(runs).unwrap_or_default());
    Some(
        infos
            .into_iter()
            .map(|info| {
                let run = runs.iter().rev().find(|r| r.branch == info.branch);
                Task {
                    terminal: run.map(|r| r.terminal.clone()),
                    tests: run.and_then(|r| r.tests),
                    name: info.name,
                    branch: info.branch,
                    issue: None,
                    closed: false,
                }
            })
            .collect(),
    )
}
