//! The agent tasks of a repository: `task.ls` from core, and the terminal of
//! each task from the run files (docs/core-contract.md section 11, the one
//! reader of them; core has no method for it yet).

use std::path::Path;

use aval_desktop_core::kanban::{RunRef, Task, parse_run};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::TaskLs;

/// The run files in `dir`; a missing folder or a file that does not read is
/// skipped.
pub fn runs(dir: &Path) -> Vec<RunRef> {
    let Ok(files) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    files
        .filter_map(Result::ok)
        .filter_map(|f| std::fs::read_to_string(f.path()).ok())
        .filter_map(|json| parse_run(&json))
        .collect()
}

/// The tasks of `cwd`, each with the terminal of its run. `None` when core
/// cannot be reached.
pub fn load(socket: &Path, cwd: &str, runs_dir: Option<&Path>) -> Option<Vec<Task>> {
    let mut conn = Connection::open(socket).ok()?;
    let infos = conn.call(&TaskLs { cwd: cwd.into() }).ok()?;
    let runs = runs_dir.map(runs).unwrap_or_default();
    Some(
        infos
            .into_iter()
            .map(|info| Task {
                terminal: runs
                    .iter()
                    .find(|r| r.branch == info.branch)
                    .map(|r| r.terminal.clone()),
                name: info.name,
                branch: info.branch,
                issue: None,
                closed: false,
            })
            .collect(),
    )
}
