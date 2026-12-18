//! Error codes core sends (docs/core-contract.md section 5).

use serde::{Deserialize, Serialize};

/// A code from core. The UI owns the copy for each one (#32).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ErrorCode {
    Version,
    Handshake,
    Peer,
    BadRequest,
    NotFound,
    AgentBusy,
    Ambiguous,
    Dirty,
    HasChildren,
    NotRunning,
    Timeout,
    Stale,
    Spawn,
    Internal,
    /// A code this client does not know; the UI treats it as `internal`.
    Unknown(String),
}

const CODES: [(&str, ErrorCode); 14] = [
    ("version", ErrorCode::Version),
    ("handshake", ErrorCode::Handshake),
    ("peer", ErrorCode::Peer),
    ("bad_request", ErrorCode::BadRequest),
    ("not_found", ErrorCode::NotFound),
    ("agent_busy", ErrorCode::AgentBusy),
    ("ambiguous", ErrorCode::Ambiguous),
    ("dirty", ErrorCode::Dirty),
    ("has_children", ErrorCode::HasChildren),
    ("not_running", ErrorCode::NotRunning),
    ("timeout", ErrorCode::Timeout),
    ("stale", ErrorCode::Stale),
    ("spawn", ErrorCode::Spawn),
    ("internal", ErrorCode::Internal),
];

impl ErrorCode {
    /// The code as core writes it.
    pub fn as_str(&self) -> &str {
        match self {
            ErrorCode::Unknown(code) => code,
            known => CODES
                .iter()
                .find(|(_, c)| c == known)
                .map_or("", |(s, _)| s),
        }
    }
}

impl From<String> for ErrorCode {
    fn from(code: String) -> Self {
        CODES
            .iter()
            .find(|(s, _)| *s == code)
            .map_or(ErrorCode::Unknown(code), |(_, c)| c.clone())
    }
}

impl From<ErrorCode> for String {
    fn from(code: ErrorCode) -> Self {
        code.as_str().to_string()
    }
}

/// An error response. `message` is for the log, never for UI copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreError {
    pub code: ErrorCode,
    pub message: String,
    /// What a method documents for one failure (`decks.build`); absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}
