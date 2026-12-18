//! The answer of an agent ask (`ui.answer`), on its own connection.

use std::path::Path;

use aval_desktop_core::dialogs::ask::Outcome;
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::types::{Kill, Run, UiAnswer, Wait};
use serde_json::Value;

/// Sends `answer` to revision `rev` of panel `id`; what core said, never a panic.
pub fn answer(socket: &Path, id: &str, rev: u64, answer: &Value) -> Outcome {
    let call = UiAnswer {
        id: id.into(),
        rev,
        answer: answer.clone(),
    };
    match Connection::open(socket).and_then(|mut conn| conn.call(&call)) {
        Ok(_) => Outcome::Done,
        Err(ClientError::Core(e)) => match e.code {
            // A second answer to one revision: someone answered first.
            ErrorCode::BadRequest => Outcome::Taken,
            ErrorCode::Stale => Outcome::Stale,
            ErrorCode::NotFound => Outcome::Gone,
            _ => Outcome::Offline,
        },
        Err(_) => Outcome::Offline,
    }
}

/// Runs `argv` in a new core terminal at `cwd`; its id, or none when core refused.
pub fn run(socket: &Path, argv: &[String], cwd: &str) -> Option<String> {
    let call = Run {
        command: argv.to_vec(),
        cwd: cwd.into(),
        ..Run::default()
    };
    let mut conn = Connection::open(socket).ok()?;
    conn.call(&call).ok().map(|r| r.id)
}

/// Waits for terminal `id` to end, then removes it; its exit code. The tail it
/// printed is dropped unread.
pub fn wait(socket: &Path, id: &str) -> Option<i32> {
    let mut conn = Connection::open(socket).ok()?;
    let call = Wait {
        id: id.into(),
        timeout_ms: None,
    };
    let done = conn.call(&call).ok()?;
    let _ = conn.call(&Kill {
        id: id.into(),
        children: true,
    });
    Some(done.terminal.exit_code)
}
