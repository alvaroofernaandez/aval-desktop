//! Starting the agent of an issue: `task.new` for its worktree, then `run`
//! with the agent command inside it.

use std::path::Path;

use aval_desktop_core::kanban::task_name;
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::types::{Run, TaskNew};

/// Creates the task of issue `number` in the repository at `cwd` and runs
/// `command` in its worktree. Returns the terminal id. A refused `task.new`
/// runs nothing.
pub fn start(
    socket: &Path,
    cwd: &str,
    number: u32,
    command: &[String],
) -> Result<String, ClientError> {
    let mut conn = Connection::open(socket)?;
    let task = conn.call(&TaskNew {
        cwd: cwd.into(),
        name: task_name(number),
        base: None,
    })?;
    let run = conn.call(&Run {
        command: command.to_vec(),
        cwd: task.path,
        workspace: Some(task.workspace),
        ..Run::default()
    })?;
    Ok(run.id)
}
