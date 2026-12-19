//! Client methods the profile marks hypothesis (aval `docs/acp-conversation.md`):
//! `session/prompt`, `session/cancel`, `session/load`. Nothing here has run
//! against a real agent. A capture that disagrees changes this file and
//! `aval-desktop-core::conversation::wire`, nowhere else.

use std::io::{self, Write};
use std::path::Path;

use serde_json::{Value, json};

use super::client::{AcpClient, AcpError};

/// A file the prompt points at: ACP `resource_link` content.
#[derive(Debug, Clone, PartialEq)]
pub struct ResourceLink {
    pub name: String,
    pub uri: String,
}

impl ResourceLink {
    /// `path` is absolute; the uri is `file://` with the bytes outside `[A-Za-z0-9-._~/]` escaped.
    pub fn file(path: &Path) -> Self {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let escaped: String = path
            .to_string_lossy()
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                    (b as char).to_string()
                }
                _ => format!("%{b:02X}"),
            })
            .collect();
        ResourceLink {
            name: name.into_owned(),
            uri: format!("file://{escaped}"),
        }
    }
}

impl<W: Write> AcpClient<W> {
    /// Sends a prompt without waiting: updates stream in `recv`, and the line
    /// `Response { id, .. }` with the returned id carries the `stopReason`.
    pub fn send_prompt(&mut self, session: &str, text: &str) -> io::Result<u64> {
        self.send_prompt_with(session, text, &[])
    }

    /// As `send_prompt`, with the files the text mentions as resource links.
    pub fn send_prompt_with(
        &mut self,
        session: &str,
        text: &str,
        links: &[ResourceLink],
    ) -> io::Result<u64> {
        let mut prompt = vec![json!({"type": "text", "text": text})];
        prompt.extend(
            links
                .iter()
                .map(|l| json!({"type": "resource_link", "uri": l.uri, "name": l.name})),
        );
        self.send(
            "session/prompt",
            json!({"sessionId": session, "prompt": prompt}),
        )
    }

    /// Asks the agent to switch to the mode `mode` of `session/new`; the answer is the `Response` with the returned id.
    pub fn set_mode(&mut self, session: &str, mode: &str) -> io::Result<u64> {
        self.send(
            "session/set_mode",
            json!({"sessionId": session, "modeId": mode}),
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
