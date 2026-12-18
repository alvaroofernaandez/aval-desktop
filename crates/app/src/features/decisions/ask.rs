//! The answer of an agent ask (`ui.answer`), on its own connection.

use std::path::Path;

use aval_desktop_core::dialogs::ask::Outcome;
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::types::UiAnswer;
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
