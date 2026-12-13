//! The answer to a permission: one `send` of the choice's key, and no other
//! call. The agent's own menu takes the key (`Choice::key`).

use std::path::{Path, PathBuf};

use aval_desktop_core::decisions::Choice;
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::types::SendData;

use crate::features::app_life::guard::Answerer;

/// Sends `choice` to `terminal`; `Err` is core's error code, or `peer` when
/// core could not be reached.
pub fn answer(socket: &Path, terminal: &str, choice: Choice) -> Result<(), String> {
    let mut conn = Connection::open(socket).map_err(|_| "peer".to_string())?;
    conn.call(&SendData {
        id: terminal.into(),
        data: choice.key().to_vec(),
    })
    .map(|_| ())
    .map_err(|err| match err {
        ClientError::Core(e) => e.code.as_str().to_string(),
        _ => "peer".to_string(),
    })
}

/// An answerer that talks to core over `socket`, on the background executor.
pub fn over(socket: PathBuf) -> Answerer {
    Box::new(move |executor, terminal, choice| {
        let (socket, terminal) = (socket.clone(), terminal.to_string());
        executor.spawn(async move { answer(&socket, &terminal, choice) })
    })
}
