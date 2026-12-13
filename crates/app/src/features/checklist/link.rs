//! The calls of the checklist panel, each on its own connection.

use std::path::Path;

use aval_desktop_core::checklist::{Answer, Outcome, Panels};
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::types::{UiAnswer, UiLs};

/// Sends `answer`; what core said, never a panic.
pub fn answer(socket: &Path, answer: &Answer) -> Outcome {
    let call = UiAnswer {
        id: answer.id.clone(),
        rev: answer.rev,
        answer: answer.answer.clone(),
    };
    match Connection::open(socket).and_then(|mut conn| conn.call(&call)) {
        Ok(_) => Outcome::Done,
        Err(ClientError::Core(e)) => match e.code {
            ErrorCode::Stale => Outcome::Stale,
            ErrorCode::NotFound => Outcome::Gone,
            _ => Outcome::Offline,
        },
        Err(_) => Outcome::Offline,
    }
}

/// Fills `panels` from `ui.ls` (`ui.shown` is not replayed); false when core
/// could not be reached.
pub fn list(socket: &Path, panels: &mut Panels, now: u64) -> bool {
    let Ok(listed) = Connection::open(socket).and_then(|mut conn| conn.call(&UiLs {})) else {
        return false;
    };
    for ui in listed {
        panels.listed(&ui.id, ui.rev, &ui.kind, &ui.payload, ui.answered, now);
    }
    true
}
