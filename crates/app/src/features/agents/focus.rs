//! Tells core whether the window has the focus. Core raises the OS
//! notification and the sound itself and stays quiet while any client says it
//! is focused, so this is all the desktop does for them. `focus` is per
//! connection and the hold ends when the connection closes, so one connection
//! lives as long as the window.

use std::path::PathBuf;

use aval_desktop_core::agents::FocusGate;
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::Focus;

pub struct FocusReporter {
    socket: PathBuf,
    conn: Option<Connection>,
    gate: FocusGate,
}

impl FocusReporter {
    pub fn new(socket: PathBuf) -> Self {
        FocusReporter {
            socket,
            conn: None,
            gate: FocusGate::default(),
        }
    }

    /// Sends `focused` when core does not know it yet. A failed send forgets
    /// the connection, and the next call tries again.
    pub fn report(&mut self, focused: bool) {
        if !self.gate.report(focused) {
            return;
        }
        if let Err(err) = self.send(focused) {
            tracing::debug!("focus not reported: {err}");
            self.conn = None;
            self.gate.lost();
        }
    }

    /// Core restarted: its hold went with the old connection.
    pub fn lost(&mut self) {
        self.conn = None;
        self.gate.lost();
    }

    fn send(&mut self, focused: bool) -> Result<(), aval_desktop_protocol::client::ClientError> {
        if self.conn.is_none() {
            self.conn = Some(Connection::open(&self.socket)?);
        }
        match &mut self.conn {
            Some(conn) => conn.call(&Focus { focused }).map(|_| ()),
            None => Ok(()),
        }
    }
}
