//! Events on a subscribed connection (docs/core-contract.md sections 8 and 9).

use serde::Deserialize;
use serde_json::Value;

use crate::framing::b64;
use crate::notify::NotifySettings;
use crate::runs::RunInfo;
use crate::types::{AgentState, BlockKind, TerminalState};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "event")]
pub enum Event {
    /// `seq` is the offset of the first byte in the terminal's stream.
    #[serde(rename = "terminal.output")]
    TerminalOutput {
        terminal: String,
        #[serde(default, with = "b64")]
        data: Vec<u8>,
        #[serde(default)]
        seq: u64,
    },
    #[serde(rename = "agent.state")]
    AgentState {
        terminal: String,
        state: AgentState,
        #[serde(default)]
        from: Option<AgentState>,
        /// RFC 3339.
        #[serde(default)]
        at: String,
        #[serde(default)]
        spend_usd: Option<f64>,
        /// Only while `blocked` (G4).
        #[serde(default)]
        kind: Option<BlockKind>,
        #[serde(default)]
        msg: Option<String>,
        #[serde(default)]
        tool: Option<String>,
    },
    /// The terminal's program ended; sent after its last output (G6).
    #[serde(rename = "terminal.exit")]
    TerminalExit { terminal: String, exit_code: i32 },
    /// Only without `replay`; the client treats it like a resync.
    #[serde(rename = "terminal.gap")]
    TerminalGap { terminal: String, dropped: u64 },
    /// Reset the terminal's emulator; the replay follows from `seq`.
    #[serde(rename = "terminal.resync")]
    TerminalResync {
        terminal: String,
        #[serde(default)]
        seq: u64,
    },
    #[serde(rename = "model.changed")]
    ModelChanged { change: Box<ModelEvent> },
    #[serde(rename = "ui.shown")]
    UiShown { ui: UiPanel },
    /// notify.toml changed (`notify.set` of any client, or a hand edit);
    /// `notify` is what `notify.get` would return.
    #[serde(rename = "notify.changed")]
    NotifyChanged { notify: NotifySettings },
    /// The uncommitted changes of the repository at `root` (as Git prints
    /// it) changed; only to a connection that called `review.watch`.
    #[serde(rename = "diff.changed")]
    DiffChanged { root: String },
    #[serde(rename = "run.changed")]
    RunChanged { run: RunInfo, removed: bool },
    /// A step of a `decks.build`: `validate`, `render`, `layout`, `print`, then `done` with the
    /// `pdf` written. A failed build sends no `done`.
    #[serde(rename = "deck.progress")]
    DeckProgress {
        name: String,
        step: String,
        #[serde(default)]
        pdf: Option<String>,
    },
    /// An event a newer core sends that this client does not know.
    #[serde(other)]
    Unknown,
}

/// One change to core's model. `op` is `workspace`, `tab`, `split`, `close`,
/// `move`, `resize` or `state`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ModelEvent {
    /// The change's place in core's journal; 0 from a core without G1.
    pub seq: u64,
    pub op: String,
    pub workspace: Option<String>,
    pub tab: Option<String>,
    pub pane: Option<String>,
    pub target: Option<String>,
    pub name: Option<String>,
    pub dir: Option<String>,
    pub delta: Option<i64>,
    pub terminal: Option<ModelTerminal>,
    pub state: Option<TerminalState>,
    pub code: Option<i32>,
    #[serde(with = "b64")]
    pub tail: Vec<u8>,
}

/// The terminal a `tab` or `split` op creates. Core sends its `state` empty
/// and its `size` as 0x0, so neither is read; a later `state` op sets it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ModelTerminal {
    pub id: String,
    pub cwd: String,
    pub command: Vec<String>,
    pub no_restart: bool,
    pub parent_id: Option<String>,
    pub exit_code: i32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UiPanel {
    pub id: String,
    pub kind: String,
    pub rev: u64,
    pub payload: Value,
}
