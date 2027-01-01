//! Requests, results and the incoming line (docs/core-contract.md sections 4
//! and 7). Shapes follow aval v0.6.0 `internal/core/api`.
//!
//! `model`, the pane, tab and workspace calls (G1, aval#409), `resize` and
//! `run` with `restart`, `cols` and `rows` (G2, aval#410 and G3, aval#411) are
//! in; an older core refuses the G1 ones with `bad_request`.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::errors::CoreError;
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

/// A line from core: a response matched by `id`, or an event as received,
/// which `events::Event` decodes.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    /// An `id` of `0` was not matched to a request (contract section 4).
    Response {
        id: u64,
        outcome: Result<Value, CoreError>,
    },
    Event(Value),
}

impl Incoming {
    pub fn parse(line: &[u8]) -> serde_json::Result<Self> {
        let value: Value = serde_json::from_slice(line)?;
        if value.get("event").is_some() {
            return Ok(Incoming::Event(value));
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
    /// The core build (aval main); an older core does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    /// When core started (RFC 3339, UTC); an older core does not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started: Option<String>,
    /// Every method core serves, sorted; empty for a core that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub methods: Vec<String>,
    /// Every event core sends, sorted; empty for a core that does not say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<String>,
}
request!(Hello, "hello", Hello);

/// `update.check` (aval#455): reads core's cache, never the network.
#[derive(Clone, Debug, Default, Serialize)]
pub struct UpdateCheck {}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UpdateInfo {
    pub current: String,
    /// Present only when a newer version is cached and checks are on.
    #[serde(default)]
    pub latest: Option<String>,
    /// `stable`, `prerelease` or `dev`.
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub checked: Option<String>,
}
request!(UpdateCheck, "update.check", UpdateInfo);

/// `hooks.ls` (aval#455): without `cwd` the user hooks only; a relative one is `bad_request`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct HooksLs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct HookRow {
    pub event: String,
    #[serde(default)]
    pub matcher: String,
    #[serde(default, rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub command: String,
    /// `user`, `project` or `local`.
    pub source: String,
}
request!(HooksLs, "hooks.ls", Vec<HookRow>);

/// `backups.ls` (aval#473): the runs of `~/.aval-backup`, newest first.
#[derive(Clone, Debug, Default, Serialize)]
pub struct BackupsLs {}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct BackupRow {
    pub id: String,
    /// RFC 3339; a `legacy` run has the zero time.
    pub time: String,
    pub entries: u32,
    pub pinned: bool,
    pub failed: bool,
    pub pending: bool,
    /// A run without a readable manifest.
    pub legacy: bool,
    /// Why a run failed.
    #[serde(default)]
    pub reason: Option<String>,
    /// The command that made it (`sync`, `doctor --fix`, ...).
    #[serde(default)]
    pub origin: Option<String>,
    /// Bytes of the saved copies; absent for a `legacy` run or when nothing was saved.
    #[serde(default)]
    pub size: Option<u64>,
    /// The paths the run touched, in manifest order; absent for a `legacy` run.
    #[serde(default)]
    pub paths: Vec<String>,
}
request!(BackupsLs, "backups.ls", Vec<BackupRow>);

/// `dev.ls` (aval#465): the sandboxes of `aval dev`, by name.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DevLs {}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Sandbox {
    pub name: String,
    pub root: String,
    /// False until the first install finished.
    pub ready: bool,
}
request!(DevLs, "dev.ls", Vec<Sandbox>);

/// One check of `doctor.run` (aval#452); `status` is `ok`, `warn` or `fail`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DoctorCheck {
    pub id: String,
    pub status: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub fixable: bool,
}

/// `[]` when core has no source to check; `internal` when it finds no aval repo.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DoctorRun {}
request!(DoctorRun, "doctor.run", Vec<DoctorCheck>);

/// `relay.status` (aval#415): what `aval relay status --json` prints from `cwd`; without
/// `cwd`, `repo` and `paused` are absent. A relative `cwd` is `bad_request`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RelayStatus {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

/// The newest relay line of `relay.status`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RelayLast {
    pub at: String,
    pub trigger: String,
    pub action: String,
    pub tokens_before: u64,
    pub tokens_after: u64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RelayState {
    pub enabled: bool,
    pub window: u64,
    pub runtime: String,
    pub tier: String,
    pub source: String,
    /// The estimate's error in percent (`0.8` is 0,8 %).
    pub err_pct: f64,
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub paused: bool,
    pub relays: u64,
    #[serde(default)]
    pub last: Option<RelayLast>,
    /// `"on"` or `"off"` (aval#493); an older core does not send it.
    #[serde(default)]
    pub note: Option<String>,
}
request!(RelayStatus, "relay.status", RelayState);

/// `relay.note.set` (aval#493): switches the handoff note; `on` is required. An older core
/// answers `bad_request: unknown method`.
#[derive(Clone, Debug, Serialize)]
pub struct RelayNoteSet {
    pub on: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RelayNote {
    /// `"on"` or `"off"`.
    pub note: String,
}
request!(RelayNoteSet, "relay.note.set", RelayNote);

/// `relay.log` (aval#476): the rows of `aval relay log --json`, oldest first; with `cwd`,
/// only the relays of the repository holding it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct RelayLog {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

/// What the first tool calls after a relay did.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RelayQuality {
    pub calls: u32,
    pub rereads: u32,
    pub repeats: u32,
}

/// A log line; the measured fields are absent when unknown.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RelayRow {
    pub at: String,
    pub session_id: String,
    pub trigger: String,
    pub action: String,
    pub source: String,
    pub tokens_before: u64,
    pub tokens_after: u64,
    pub floor: u64,
    #[serde(default)]
    pub relay_ms: Option<u64>,
    #[serde(default)]
    pub freed_pct: Option<u32>,
    #[serde(default)]
    pub quality: Option<RelayQuality>,
}
request!(RelayLog, "relay.log", Vec<RelayRow>);
/// `guard.levels` (aval#465): every guard rule's level as the hook reads it from `cwd`;
/// without `cwd` the global layers only. A relative `cwd` is `bad_request`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct GuardLevels {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

/// `layer` is `built-in`, `global` or `project`; `level` is `deny`, `ask` or `allow`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct GuardRule {
    pub rule: String,
    pub level: String,
    pub layer: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct GuardProtected {
    pub glob: String,
    pub layer: String,
}

/// The last denied command; `exact` is false when it was redacted or cut.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct GuardLast {
    pub time: String,
    pub command: String,
    pub rule: String,
    pub exact: bool,
}

/// Every optional field is absent when empty or unreadable.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct GuardPolicy {
    pub rules: Vec<GuardRule>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub protected: Vec<GuardProtected>,
    #[serde(default)]
    pub allowed: Vec<String>,
    #[serde(default)]
    pub last: Option<GuardLast>,
}
request!(GuardLevels, "guard.levels", GuardPolicy);

/// `guard.why` (aval#498): what the guard hook would decide for `command`; runs nothing.
/// A relative `cwd` or an empty `command` is `bad_request`.
#[derive(Clone, Debug, Serialize)]
pub struct GuardWhy {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    pub command: String,
}

/// `decision` is `allow`, `ask` or `deny`; with no matching rule it is the only field.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct GuardVerdict {
    pub decision: String,
    pub rule: Option<String>,
    pub level: Option<String>,
    /// `built-in`, `global` or `project`.
    pub layer: Option<String>,
    /// The allow-list let the command pass the rule.
    #[serde(default)]
    pub allowed: bool,
}
request!(GuardWhy, "guard.why", GuardVerdict);

/// `secrets.ls` (aval#467): the names in the keychain; `entries` only with a manifest.
/// A value is never part of it.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SecretsLs {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
}

/// `state` is `pending`, `missing` or `stored`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct SecretEntry {
    pub name: String,
    pub var: String,
    #[serde(default)]
    pub env: Option<String>,
    pub state: String,
    #[serde(default)]
    pub reason: Option<String>,
    /// RFC 3339, absent when never logged.
    #[serde(default)]
    pub last_used: Option<String>,
}

/// Where `aval secrets push dokploy` last pushed the repository; never a token.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DokployTarget {
    pub url: String,
    pub app: String,
    /// RFC 3339 UTC of the last push (aval#498); absent for old targets.
    pub pushed: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct SecretsList {
    pub names: Vec<String>,
    #[serde(default)]
    pub entries: Vec<SecretEntry>,
    #[serde(default)]
    pub dokploy: Option<DokployTarget>,
}
request!(SecretsLs, "secrets.ls", SecretsList);

/// `decks.ls` (aval#416): the `*.deck.json` of the repository holding `cwd`, by name.
/// `cwd` must be absolute, else `bad_request`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DecksLs {
    pub cwd: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DeckFile {
    pub name: String,
    pub spec: String,
    /// `null` until the deck is built.
    #[serde(default)]
    pub pdf: Option<String>,
    /// The spec is newer than its PDF.
    #[serde(default)]
    pub stale: bool,
    /// RFC 3339 modification time of the PDF; absent while `pdf` is `null`.
    #[serde(default)]
    pub built: Option<String>,
}
request!(DecksLs, "decks.ls", Vec<DeckFile>);

/// `decks.get`: one deck of `decks.ls` with its slides, validated as `aval deck build` reads
/// them. An unknown `name` is `not_found`; a spec that fails validation is `bad_request`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DecksGet {
    pub cwd: String,
    pub name: String,
}

/// Empty fields are absent; speaker notes, tables and chips are not sent.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DeckSlideItem {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
    /// `good`, `warn` or `muted`.
    #[serde(default)]
    pub tone: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DeckSlide {
    pub layout: String,
    #[serde(default)]
    pub eyebrow: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub lede: Option<String>,
    #[serde(default)]
    pub items: Vec<DeckSlideItem>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DeckDetail {
    pub name: String,
    pub slides: Vec<DeckSlide>,
}
request!(DecksGet, "decks.get", DeckDetail);

/// `decks.check`: every problem of one deck's spec at once. An unknown `name` is `not_found`, a
/// path in `name` is `bad_request`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DecksCheck {
    pub cwd: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DeckProblem {
    /// 1-based; 0 is the whole deck.
    #[serde(default)]
    pub slide: u32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DeckCheck {
    /// Empty when the spec is valid.
    pub problems: Vec<DeckProblem>,
}
request!(DecksCheck, "decks.check", DeckCheck);

/// `decks.build`: builds one deck's PDF. The call holds its connection until the build ends, so
/// make it on a connection of its own; each step is a `deck.progress` event to subscribers. A
/// spec that fails validation or layout is `bad_request` with `data: {"problems": [...]}`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct DecksBuild {
    pub cwd: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct DeckBuilt {
    pub pdf: String,
}
request!(DecksBuild, "decks.build", DeckBuilt);

/// The problems a failed `decks.build` carries in `error.data`; empty for any other error.
pub fn build_problems(e: &CoreError) -> Vec<DeckProblem> {
    e.data
        .clone()
        .and_then(|d| serde_json::from_value::<DeckCheck>(d).ok())
        .map_or_else(Vec::new, |c| c.problems)
}

/// `memory.search` (aval#416): the entries of core's memory store, newest first. `query` must
/// not be blank, else `bad_request`; `limit` is 1 to 100 (core's default is 20).
#[derive(Clone, Debug, Default, Serialize)]
pub struct MemorySearch {
    pub query: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MemoryHit {
    pub id: String,
    pub project: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub scope: String,
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub topic_key: Option<String>,
    /// RFC 3339; absent when the store does not know it.
    #[serde(default)]
    pub created_at: Option<String>,
}
request!(MemorySearch, "memory.search", Vec<MemoryHit>);

/// `memory.status` (aval#492): whether core has a memory store, so a client can tell "no store"
/// from a search with no hits.
#[derive(Clone, Debug, Default, Serialize)]
pub struct MemoryStatus {}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct MemoryState {
    pub backend: bool,
    /// `sqlite` or `engram`; absent when `backend` is false.
    #[serde(default)]
    pub store: Option<String>,
}
request!(MemoryStatus, "memory.status", MemoryState);

/// `plan.ls` (aval#416): one entry per `odd/tasks/*.md` of the repository holding `cwd`.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PlanLs {
    pub cwd: String,
}

/// `state` is `none`, `ok` or `stale` (the plan changed after the spec).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PlanDeckState {
    pub state: String,
    #[serde(default)]
    pub slides: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PlanFile {
    pub file: String,
    pub deck: PlanDeckState,
}
request!(PlanLs, "plan.ls", Vec<PlanFile>);

/// `notes.ls` (aval#415): the notes of the repository holding `cwd`, oldest first. A relative
/// `cwd` or one in no repository is `bad_request`.
#[derive(Clone, Debug, Serialize)]
pub struct NotesLs {
    pub cwd: String,
}

/// `date` is `YYYY-MM-DD`; `kind` is `next`, `gotcha` or `decision`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NoteRow {
    pub date: String,
    pub kind: String,
    pub text: String,
    #[serde(default)]
    pub evidence: Option<String>,
}
request!(NotesLs, "notes.ls", Vec<NoteRow>);

/// `lessons.ls` (aval#415): the lessons of the lessons folder, sorted by name.
#[derive(Clone, Debug, Default, Serialize)]
pub struct LessonsLs {}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct LessonRow {
    pub name: String,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub commands: Vec<String>,
    pub body: String,
}
request!(LessonsLs, "lessons.ls", Vec<LessonRow>);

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
    /// Run the command again, same id, when core stops and starts (G3).
    #[serde(skip_serializing_if = "is_false")]
    pub restart: bool,
    /// The pty starts at this size (G2); without it, at core's default.
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub size: Option<CellSize>,
}
request!(Run, "run", RunResult);

// G1: the model and its calls (aval#409). An older core answers `bad_request`
// to each of these methods.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Row,
    Column,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ModelSnapshot {}
request!(ModelSnapshot, "model", ModelResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ModelResult {
    pub seq: u64,
    pub workspaces: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct PaneSplit {
    pub pane: String,
    pub dir: Dir,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<Vec<String>>,
    #[serde(skip_serializing_if = "is_false")]
    pub restart: bool,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub size: Option<CellSize>,
}
request!(PaneSplit, "pane.split", PaneSplitResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct PaneSplitResult {
    pub pane: String,
    pub terminal: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PaneClose {
    pub pane: String,
    #[serde(skip_serializing_if = "is_false")]
    pub children: bool,
}
request!(PaneClose, "pane.close", Empty);

#[derive(Clone, Debug, Serialize)]
pub struct PaneMove {
    pub pane: String,
    pub target: String,
    pub dir: Dir,
}
request!(PaneMove, "pane.move", Empty);

#[derive(Clone, Debug, Serialize)]
pub struct PaneResize {
    pub pane: String,
    pub dir: Dir,
    pub delta: i32,
}
request!(PaneResize, "pane.resize", Empty);

#[derive(Clone, Debug, Serialize)]
pub struct WorkspaceNew {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub name: String,
}
request!(WorkspaceNew, "workspace.new", WorkspaceNewResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct WorkspaceNewResult {
    pub id: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct WorkspaceRename {
    pub id: String,
    pub name: String,
}
request!(WorkspaceRename, "workspace.rename", Empty);

#[derive(Clone, Debug, Serialize)]
pub struct TabNew {
    pub workspace: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub cwd: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<Vec<String>>,
    #[serde(skip_serializing_if = "is_false")]
    pub restart: bool,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    pub size: Option<CellSize>,
}
request!(TabNew, "tab.new", TabNewResult);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct TabNewResult {
    pub tab: String,
    pub pane: String,
    pub terminal: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct TabRename {
    pub id: String,
    pub name: String,
}
request!(TabRename, "tab.rename", Empty);

/// A terminal size in cells. Core takes 1 to 65535 for each; both or neither
/// on `run`, so a `CellSize` is always whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct CellSize {
    cols: u16,
    rows: u16,
}

impl CellSize {
    pub fn cols(&self) -> u16 {
        self.cols
    }

    pub fn rows(&self) -> u16 {
        self.rows
    }

    /// `None` when `cols` or `rows` is 0, which core refuses as `bad_request`.
    pub fn new(cols: u16, rows: u16) -> Option<Self> {
        (cols > 0 && rows > 0).then_some(CellSize { cols, rows })
    }
}

/// Sets the size of a running terminal. A terminal that exited answers
/// `not_running`.
#[derive(Clone, Debug, Serialize)]
pub struct Resize {
    pub id: String,
    #[serde(flatten)]
    pub size: CellSize,
}
request!(Resize, "resize", Empty);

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
    /// Only while `blocked` (G4); a later state carries none of the three.
    #[serde(default)]
    pub kind: Option<BlockKind>,
    #[serde(default)]
    pub msg: Option<String>,
    #[serde(default)]
    pub tool: Option<String>,
}

/// What a blocked agent asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    Permission,
    Question,
    Auth,
    #[serde(other)]
    Unknown,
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

/// The open panels in creation order (G5). `ui.shown` is not replayed, so call
/// it after `subscribe`.
#[derive(Clone, Debug, Serialize)]
pub struct UiLs {}
request!(UiLs, "ui.ls", Vec<UiListed>);

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct UiListed {
    pub id: String,
    pub kind: String,
    pub rev: u64,
    pub payload: Value,
    /// Whether the current revision has an answer.
    pub answered: bool,
}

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

/// The terminals a `task.rm` refused with `has_children` carries in `error.data`, as running in
/// the worktree; empty for any other error.
pub fn running_terminals(e: &CoreError) -> Vec<String> {
    #[derive(Deserialize)]
    struct Refused {
        terminals: Vec<String>,
    }
    e.data
        .clone()
        .and_then(|d| serde_json::from_value::<Refused>(d).ok())
        .map_or_else(Vec::new, |r| r.terminals)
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

/// Only on a subscribed connection: core then sends `diff.changed` for the
/// repository holding `cwd`, at most once a second (G7).
#[derive(Clone, Debug, Serialize)]
pub struct ReviewWatch {
    pub cwd: String,
}
request!(ReviewWatch, "review.watch", Empty);

#[derive(Clone, Debug, Serialize)]
pub struct ReviewUnwatch {
    pub cwd: String,
}
request!(ReviewUnwatch, "review.unwatch", Empty);

/// `history.search` (aval#499): past agent sessions. A blank `query` lists every one, newest
/// first; with words every word must match, best first. `limit` is 1 to 200 (core's default
/// is 50) and `before` (RFC 3339) keeps the sessions last active earlier.
#[derive(Clone, Debug, Default, Serialize)]
pub struct HistorySearch {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub query: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct HistoryRow {
    pub id: String,
    pub agent: String,
    /// The absolute folder the session ran in.
    pub cwd: String,
    /// The first prompt, shortened, with credentials masked.
    pub excerpt: String,
    /// RFC 3339.
    pub last: String,
    /// It ran inside the repository holding the request's `cwd`; absent otherwise.
    #[serde(default)]
    pub here: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct HistoryPage {
    pub rows: Vec<HistoryRow>,
    /// Rows were left out.
    pub more: bool,
}
request!(HistorySearch, "history.search", HistoryPage);
