//! Client methods the profile marks hypothesis (aval `docs/acp-conversation.md`):
//! `session/prompt`, `session/cancel`, `session/load`. Nothing here has run
//! against a real agent. A capture that disagrees changes this file and
//! `aval-desktop-core::conversation::wire`, nowhere else.

use std::io::{self, Write};

use serde_json::{Value, json};

use super::client::{AcpClient, AcpError};

impl<W: Write> AcpClient<W> {
    /// Sends a prompt without waiting: updates stream in `recv`, and the line
    /// `Response { id, .. }` with the returned id carries the `stopReason`.
    pub fn send_prompt(&mut self, session: &str, text: &str) -> io::Result<u64> {
        self.send(
            "session/prompt",
            json!({"sessionId": session, "prompt": [{"type": "text", "text": text}]}),
        )
    }

    /// A notification: it has no id and gets no answer; the turn then ends with
    /// `stopReason: cancelled` on the prompt's own response.
    pub fn cancel(&mut self, session: &str) -> io::Result<()> {
        self.notify("session/cancel", json!({"sessionId": session}))
    }

    /// Only for an agent whose `initialize` said `loadSession: true`.
    pub fn load_session(&mut self, session: &str, cwd: &str) -> Result<Value, AcpError> {
        self.call(
            "session/load",
            json!({"sessionId": session, "cwd": cwd, "mcpServers": []}),
        )
    }
}
