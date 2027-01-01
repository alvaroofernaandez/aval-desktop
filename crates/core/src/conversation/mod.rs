//! The transcript reducer: ACP updates in, transcript lines out. No I/O and
//! no clock; time arrives as milliseconds on the caller's clock (issue #39).

pub mod changed;
pub mod chips;
pub mod command;
pub mod edit;
pub mod helpers;
pub mod markdown;
pub mod permission;
pub mod turn;
pub mod wire;

pub use command::Command;
pub use helpers::{Activity, Helper, HelperState};
pub use permission::{Choice, Permission};
pub use turn::{Footer, Led, Notice, StopReason};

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
    /// What it was asked, when it hands work to a helper.
    pub prompt: Option<String>,
    /// The text it gave back; kept only with a prompt or calls nested under it,
    /// because a plain read gives back a whole file.
    pub result: Option<String>,
}

/// A `tool_call_update`: only what changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolPatch {
    pub id: String,
    pub title: Option<String>,
    pub state: Option<StepState>,
    pub diff: Option<Diff>,
    pub prompt: Option<String>,
    pub result: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanEntry {
    pub text: String,
    pub high: bool,
    pub done: bool,
}

/// A slash command the agent offers, with the line the `/` menu shows beside it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlashCommand {
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mode {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    User(String),
    Answer(String),
    Thought(String),
    Call(ToolCall),
    Patch(ToolPatch),
    Plan(Vec<PlanEntry>),
    Commands(Vec<SlashCommand>),
    Mode(String),
    /// The modes `session/new` listed, and the one the agent starts in.
    Modes {
        available: Vec<Mode>,
        current: Option<String>,
    },
    /// `cost_cents`: the spend in US dollars, in cents, when the agent reports one.
    Usage {
        used: u64,
        size: u64,
        cost_cents: Option<u64>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub call: ToolCall,
    /// The edit card, built when the diff arrives and not on every frame.
    pub edit: Option<edit::EditCard>,
    pub started: u64,
    pub ended: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    User(String),
    Thought {
        text: String,
        started: u64,
        ended: Option<u64>,
    },
    Step(Step),
    /// A command the agent runs in a terminal of core.
    Command(Command),
    Answer(markdown::Answer),
    /// Drawn when `session/prompt` returned `end_turn`.
    Footer(Footer),
    Notice(Notice),
    /// What the person answered to a permission request.
    Receipt(Choice),
}

/// What the view draws: an item, or two or more finished steps in a row as one.
#[derive(Debug, PartialEq, Eq)]
pub enum Line<'a> {
    Item(&'a Item),
    Group(Vec<&'a Step>),
    /// An edit step with its diff, drawn as a card.
    Edit(&'a Step),
}

#[derive(Default)]
pub struct Transcript {
    items: Vec<Item>,
    pub plan: Vec<PlanEntry>,
    pub commands: Vec<SlashCommand>,
    pub mode: Option<String>,
    pub modes: Vec<Mode>,
    pub usage: Option<(u64, u64)>,
    pub cost_cents: Option<u64>,
    pub pending: Option<Permission>,
    pub(crate) stopped: Vec<String>,
    /// As of the end of the last turn.
    pub(crate) changes: Vec<chips::Changes>,
    pub(crate) led: Led,
    pub(crate) turn_from: usize,
    pub(crate) turn_start: Option<u64>,
}

fn finished(state: StepState) -> bool {
    matches!(state, StepState::Done | StepState::Failed)
}

impl Transcript {
    pub fn apply(&mut self, update: Update, now: u64) {
        self.led = turn::led_after(&update, self.led);
        match update {
            Update::User(t) => match self.items.last_mut() {
                Some(Item::User(prev)) => prev.push_str(&t),
                _ => self.items.push(Item::User(t)),
            },
            Update::Answer(t) => {
                self.fold_thought(now);
                match self.items.last_mut() {
                    Some(Item::Answer(prev)) => prev.push(&t),
                    _ => self.items.push(Item::Answer(t.as_str().into())),
                }
            }
            Update::Thought(t) => match self.items.last_mut() {
                Some(Item::Thought {
                    text, ended: None, ..
                }) => text.push_str(&t),
                _ => self.items.push(Item::Thought {
                    text: t,
                    started: now,
                    ended: None,
                }),
            },
            Update::Call(mut call) => {
                self.fold_thought(now);
                call.result = call.result.filter(|_| call.prompt.is_some());
                let ended = finished(call.state).then_some(now);
                let edit = match (call.kind, &call.diff) {
                    (StepKind::Edit, Some(d)) => Some(edit::EditCard::new(d)),
                    _ => None,
                };
                self.items.push(Item::Step(Step {
                    edit,
                    call,
                    started: now,
                    ended,
                }));
            }
            Update::Patch(p) => {
                let nests = self.children(&p.id).next().is_some();
                let step = self.items.iter_mut().rev().find_map(|i| match i {
                    Item::Step(s) if s.call.id == p.id => Some(s),
                    _ => None,
                });
                if let Some(s) = step {
                    if let Some(title) = p.title {
                        s.call.title = title;
                    }
                    if let Some(state) = p.state {
                        s.call.state = state;
                        if finished(state) && s.ended.is_none() {
                            s.ended = Some(now);
                        }
                    }
                    if let (StepKind::Edit, Some(d)) = (s.call.kind, &p.diff) {
                        s.edit = Some(edit::EditCard::new(d));
                    }
                    s.call.diff = p.diff.or(s.call.diff.take());
                    s.call.prompt = p.prompt.or(s.call.prompt.take());
                    if nests || s.call.prompt.is_some() {
                        s.call.result = p.result.or(s.call.result.take());
                    }
                }
            }
            Update::Plan(entries) => self.plan = entries,
            Update::Commands(commands) => self.commands = commands,
            Update::Mode(m) => self.mode = Some(m),
            Update::Modes { available, current } => {
                self.modes = available;
                self.mode = current.or(self.mode.take());
            }
            Update::Usage {
                used,
                size,
                cost_cents,
            } => {
                self.usage = Some((used, size));
                self.cost_cents = cost_cents.or(self.cost_cents);
            }
        }
    }

    /// "Pensando" ends, and folds to "Pensó N s", when the answer or a step starts.
    fn fold_thought(&mut self, now: u64) {
        if let Some(Item::Thought { ended, .. }) = self.items.last_mut() {
            ended.get_or_insert(now);
        }
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn lines(&self) -> Vec<Line<'_>> {
        let mut lines = Vec::new();
        let mut run: Vec<&Item> = Vec::new();
        for item in &self.items {
            match item {
                Item::Step(s) if s.call.parent.is_some() => {}
                Item::Step(s) if s.edit.is_some() => {
                    flush(&mut lines, &mut run);
                    lines.push(Line::Edit(s));
                }
                Item::Step(s) if s.call.state == StepState::Done => run.push(item),
                other => {
                    flush(&mut lines, &mut run);
                    lines.push(Line::Item(other));
                }
            }
        }
        flush(&mut lines, &mut run);
        lines
    }
}

fn flush<'a>(lines: &mut Vec<Line<'a>>, run: &mut Vec<&'a Item>) {
    if run.len() >= 2 {
        let steps = run.drain(..).filter_map(|i| match i {
            Item::Step(s) => Some(s),
            _ => None,
        });
        lines.push(Line::Group(steps.collect()));
    } else {
        lines.extend(run.drain(..).map(Line::Item));
    }
}
