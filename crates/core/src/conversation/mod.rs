//! The conversation model: ACP updates in, transcript items out. No I/O and
//! no clock; time arrives as milliseconds on the caller clock (issue #39).

pub mod wire;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Read,
    Edit,
    Search,
    Execute,
    Fetch,
    Think,
    Delete,
    Move,
    Github,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Pending,
    Working,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diff {
    pub path: String,
    pub old: String,
    pub new: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCall {
    pub id: String,
    pub title: String,
    pub kind: StepKind,
    pub state: StepState,
    pub diff: Option<Diff>,
    pub parent: Option<String>,
}

/// A `tool_call_update`: only what changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolPatch {
    pub id: String,
    pub title: Option<String>,
    pub state: Option<StepState>,
    pub diff: Option<Diff>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanEntry {
    pub text: String,
    pub high: bool,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    User(String),
    Answer(String),
    Thought(String),
    Call(ToolCall),
    Patch(ToolPatch),
    Plan(Vec<PlanEntry>),
    Commands(Vec<String>),
    Mode(String),
    Usage { used: u64, size: u64 },
}
