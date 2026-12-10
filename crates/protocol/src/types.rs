//! Requests, results and the incoming line (docs/core-contract.md sections 4
//! and 7). Shapes follow aval v0.6.0 `internal/core/api`.
//!
//! Core has no method to resize a pty (gap G2, aval#410), no model snapshot
//! or pane methods (G1, aval#409), and restores terminals as `exited` after a
//! restart (G3, aval#411); this client has no call for them.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::errors::CoreError;
use crate::events::Event;
use crate::framing::b64;

/// The protocol version this client speaks.
pub const PROTOCOL: u32 = 1;

/// A method call: its params are `Self`, its result is `Response`.
pub trait Request: Serialize {
    const METHOD: &'static str;
    type Response: DeserializeOwned;
}

/// The wire form of a request.
#[derive(Serialize)]
pub struct Envelope<'a, P> {
    pub id: u64,
    pub method: &'a str,
    pub params: &'a P,
}

/// A line from core: a response matched by `id`, or an event.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    /// An `id` of `0` was not matched to a request (contract section 4).
    Response {
        id: u64,
        outcome: Result<Value, CoreError>,
    },
    Event(Event),
}

impl Incoming {
    pub fn parse(line: &[u8]) -> serde_json::Result<Self> {
        let value: Value = serde_json::from_slice(line)?;
        if value.get("event").is_some() {
            return serde_json::from_value(value).map(Incoming::Event);
        }
        let wire: WireResponse = serde_json::from_value(value)?;
        let outcome = match wire.error {
            Some(error) => Err(error),
            None => Ok(wire.result),
        };
        Ok(Incoming::Response {
            id: wire.id,
            outcome,
        })
    }
}

#[derive(Deserialize)]
struct WireResponse {
    id: u64,
    #[serde(default)]
    result: Value,
    #[serde(default)]
    error: Option<CoreError>,
}

/// The empty result `{}`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Empty {}

fn is_false(b: &bool) -> bool {
    !b
}

macro_rules! request {
    ($name:ident, $method:literal, $response:ty) => {
        impl Request for $name {
            const METHOD: &'static str = $method;
            type Response = $response;
        }
    };
}

// Terminals.

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub version: u32,
}
request!(Hello, "hello", Hello);

#[derive(Clone, Debug, Default, Serialize)]
pub struct Ls {}
request!(Ls, "ls", Vec<TerminalInfo>);

#[derive(Clone, Debug, Default, Serialize)]
pub struct Run {
    pub command: Vec<String>,
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
}
request!(Run, "run", RunResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RunResult {
    pub id: String,
}

/// `data` is raw bytes; bracketed paste and `\r` are the caller's job.
#[derive(Clone, Debug, Serialize)]
pub struct SendData {
    pub id: String,
    #[serde(with = "b64")]
    pub data: Vec<u8>,
}
request!(SendData, "send", Empty);

/// Blocks its connection: send it on a waiting connection. `0` means no limit.
#[derive(Clone, Debug, Serialize)]
pub struct Wait {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}
request!(Wait, "wait", WaitResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct WaitResult {
    #[serde(flatten)]
    pub terminal: TerminalInfo,
    /// The last 16 KiB the terminal printed.
    #[serde(default, with = "b64")]
    pub tail: Vec<u8>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Kill {
    pub id: String,
    #[serde(skip_serializing_if = "is_false")]
    pub children: bool,
}
request!(Kill, "kill", Empty);

#[derive(Clone, Debug, Serialize)]
pub struct Subscribe {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub terminals: Vec<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub replay: bool,
}
request!(Subscribe, "subscribe", Empty);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TerminalInfo {
    pub id: String,
    pub command: Vec<String>,
    pub cwd: String,
    pub state: TerminalState,
    /// Always present; `0` for a live terminal.
    pub exit_code: i32,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub workspace: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TerminalState {
    Alive,
    Restoring,
    Exited,
    #[serde(other)]
    Unknown,
}

// Agents, usage and focus.

#[derive(Clone, Debug, Default, Serialize)]
pub struct Agents {}
request!(Agents, "agents", Vec<AgentInfo>);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct AgentInfo {
    pub terminal: String,
    pub state: AgentState,
    /// RFC 3339.
    pub since: String,
    #[serde(default)]
    pub spend_usd: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentState {
    Working,
    Blocked,
    Done,
    Idle,
    Error,
    #[serde(other)]
    Unknown,
}

/// The last 7 days only (gap G9).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Usage {}
request!(Usage, "usage", Vec<ProviderUsage>);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ProviderUsage {
    pub provider: String,
    pub spend_usd: Option<f64>,
    pub tokens: i64,
    pub window: String,
    pub share_percent: Option<f64>,
    /// `status_line`, `session_file` or `none`.
    pub limit_source: String,
}

/// Per connection: send it on the requests connection.
#[derive(Clone, Debug, Serialize)]
pub struct Focus {
    pub focused: bool,
}
request!(Focus, "focus", Empty);

// Panels.

#[derive(Clone, Debug, Serialize)]
pub struct UiShow {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub kind: String,
    pub payload: Value,
}
request!(UiShow, "ui.show", UiShowResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UiShowResult {
    pub id: String,
    pub rev: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct UiAnswer {
    pub id: String,
    pub rev: u64,
    pub answer: Value,
}
request!(UiAnswer, "ui.answer", Empty);

/// Blocks its connection: send it on a waiting connection.
#[derive(Clone, Debug, Serialize)]
pub struct UiWait {
    pub id: String,
    pub rev: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
}
request!(UiWait, "ui.wait", UiWaitResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UiWaitResult {
    pub answer: Value,
}

// Tasks.

#[derive(Clone, Debug, Serialize)]
pub struct TaskNew {
    pub cwd: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
}
request!(TaskNew, "task.new", TaskInfo);

#[derive(Clone, Debug, Serialize)]
pub struct TaskLs {
    pub cwd: String,
}
request!(TaskLs, "task.ls", Vec<TaskInfo>);

#[derive(Clone, Debug, Serialize)]
pub struct TaskRm {
    pub cwd: String,
    pub name: String,
}
request!(TaskRm, "task.rm", TaskRmResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TaskInfo {
    pub name: String,
    pub path: String,
    pub branch: String,
    pub port: u16,
    pub workspace: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TaskRmResult {
    pub branch_kept: bool,
}

// Review.

#[derive(Clone, Debug, Serialize)]
pub struct ReviewDiff {
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}
request!(ReviewDiff, "review.diff", Review);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Review {
    pub root: String,
    pub branch: String,
    pub files: Vec<ReviewFile>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ReviewFile {
    pub path: String,
    #[serde(default)]
    pub old_path: Option<String>,
    /// `M`, `A`, `D` or `R`.
    pub status: String,
    #[serde(default)]
    pub binary: bool,
    #[serde(default)]
    pub untracked: bool,
    pub add: u32,
    pub del: u32,
    /// Present only when `review.diff` names this path.
    #[serde(default)]
    pub rows: Vec<ReviewRow>,
}

/// `old` and `new` are line numbers, `0` where the row has none.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ReviewRow {
    pub kind: String,
    #[serde(default)]
    pub old: u32,
    #[serde(default)]
    pub new: u32,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReviewLs {
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
}
request!(ReviewLs, "review.ls", Comments);

/// `review.ls` may answer `null`; it reads as empty.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(from = "Option<Vec<Comment>>")]
pub struct Comments(pub Vec<Comment>);

impl From<Option<Vec<Comment>>> for Comments {
    fn from(list: Option<Vec<Comment>>) -> Self {
        Comments(list.unwrap_or_default())
    }
}

/// `side` is `old` for a removed line, `new` otherwise; `code` is the line.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Comment {
    pub id: String,
    pub key: String,
    pub path: String,
    pub side: String,
    pub line: u32,
    pub code: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReviewAdd {
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    pub path: String,
    pub side: String,
    pub line: u32,
    pub code: String,
    pub text: String,
}
request!(ReviewAdd, "review.add", Comment);

#[derive(Clone, Debug, Serialize)]
pub struct ReviewEdit {
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    pub id: String,
    pub text: String,
}
request!(ReviewEdit, "review.edit", Comment);

#[derive(Clone, Debug, Serialize)]
pub struct ReviewRm {
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    pub id: String,
}
request!(ReviewRm, "review.rm", Empty);

/// Needs `terminal` or `workspace`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ReviewSend {
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terminal: Option<String>,
}
request!(ReviewSend, "review.send", ReviewSendResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ReviewSendResult {
    pub terminal: String,
    pub sent: u32,
}
