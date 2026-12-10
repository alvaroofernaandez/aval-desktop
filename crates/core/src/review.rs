//! Diff review (#6): files, blocks, comment drafts and the agent to send to.
//! Pure: the rows and comments come from core's `review.*` methods.

use std::collections::HashMap;

use crate::app_life::AgentState;
use crate::i18n::{t, t_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Modified,
    Added,
    Deleted,
    Renamed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub old_path: Option<String>,
    pub status: Status,
    pub binary: bool,
    pub untracked: bool,
    pub add: u32,
    pub del: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hunk,
    Add,
    Del,
    Context,
    NoNewline,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: Kind,
    /// Line numbers; 0 where the row has none.
    pub old: u32,
    pub new: u32,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Groups {
    pub changes: Vec<usize>,
    pub untracked: Vec<usize>,
}

/// Core does not say staged from unstaged (aval#412), so tracked files are
/// one group; the lists hold indices into `files`, in their order.
pub fn group(files: &[File]) -> Groups {
    let mut groups = Groups::default();
    for (i, f) in files.iter().enumerate() {
        if f.untracked {
            groups.untracked.push(i);
        } else {
            groups.changes.push(i);
        }
    }
    groups
}

/// Added and removed lines of all files.
pub fn totals(files: &[File]) -> (u32, u32) {
    files
        .iter()
        .fold((0, 0), |(a, d), f| (a + f.add, d + f.del))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// Index of the `@@` row, and one past the block's last row.
    pub head: usize,
    pub end: usize,
    /// Where the block starts on each side.
    pub old: u32,
    pub new: u32,
    pub add: u32,
    pub del: u32,
    pub header: String,
}

/// The blocks of a file's rows: one per `@@` row, up to the next one. Rows
/// before the first header belong to none.
pub fn blocks(rows: &[Row]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        if row.kind == Kind::Hunk {
            let (old, new) = hunk_starts(&row.text);
            out.push(Block {
                head: i,
                end: i + 1,
                old,
                new,
                add: 0,
                del: 0,
                header: row.text.clone(),
            });
        } else if let Some(block) = out.last_mut() {
            block.end = i + 1;
            match row.kind {
                Kind::Add => block.add += 1,
                Kind::Del => block.del += 1,
                _ => {}
            }
        }
    }
    out
}

/// `@@ -40,8 +42,13 @@ ...` gives (40, 42); 0 where it does not parse.
fn hunk_starts(header: &str) -> (u32, u32) {
    let start = |sign: char| {
        header
            .split_whitespace()
            .find_map(|w| w.strip_prefix(sign))
            .and_then(|w| w.split(',').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or(0)
    };
    (start('-'), start('+'))
}

/// The block holding row `row`.
pub fn block_at(blocks: &[Block], row: usize) -> Option<usize> {
    blocks.iter().position(|b| b.head <= row && row < b.end)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Old,
    New,
}

impl Side {
    pub fn as_str(self) -> &'static str {
        match self {
            Side::Old => "old",
            Side::New => "new",
        }
    }
}

/// The line a comment is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub path: String,
    pub side: Side,
    pub line: u32,
    pub code: String,
}

/// The target of `row`: removed lines by their old number, the rest by the
/// new one. Headers and markers have none.
pub fn target(path: &str, row: &Row) -> Option<Target> {
    let (side, line) = match row.kind {
        Kind::Del => (Side::Old, row.old),
        Kind::Add | Kind::Context => (Side::New, row.new),
        Kind::Hunk | Kind::NoNewline => return None,
    };
    Some(Target {
        path: path.to_string(),
        side,
        line,
        code: row.text.clone(),
    })
}

/// What core calls the line: `path:side:line`.
pub fn comment_key(path: &str, row: &Row) -> Option<String> {
    target(path, row).map(|t| format!("{}:{}:{}", t.path, t.side.as_str(), t.line))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub key: String,
    pub path: String,
    pub side: Side,
    pub line: u32,
    pub code: String,
    pub text: String,
}

impl Comment {
    /// `link.rs:47`: the file name and the line.
    pub fn place(&self) -> String {
        let name = self.path.rsplit('/').next().unwrap_or(&self.path);
        format!("{name}:{}", self.line)
    }
}

/// In file and line order, as core writes them in the message.
pub fn sort_comments(mut comments: Vec<Comment>) -> Vec<Comment> {
    comments.sort_by(|a, b| (&a.path, a.line).cmp(&(&b.path, b.line)));
    comments
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Save {
    Add { target: Target, text: String },
    Edit { id: String, text: String },
}

/// The comment box: a draft for a line, or the text of a comment being edited.
#[derive(Clone, Debug)]
pub struct Editor {
    target: Option<Target>,
    id: Option<String>,
    original: String,
    text: String,
}

impl Editor {
    pub fn add(target: Target) -> Self {
        Editor {
            target: Some(target),
            id: None,
            original: String::new(),
            text: String::new(),
        }
    }

    pub fn edit(comment: &Comment) -> Self {
        Editor {
            target: None,
            id: Some(comment.id.clone()),
            original: comment.text.clone(),
            text: comment.text.clone(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn insert(&mut self, s: &str) {
        self.text.push_str(s);
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    /// What Enter does: nothing for a blank text or an edit that changed
    /// nothing, so it makes no call.
    pub fn save(&self) -> Option<Save> {
        let text = self.text.trim();
        if text.is_empty() {
            return None;
        }
        match (&self.target, &self.id) {
            (Some(target), _) => Some(Save::Add {
                target: target.clone(),
                text: text.to_string(),
            }),
            (None, Some(id)) if text != self.original.trim() => Some(Save::Edit {
                id: id.clone(),
                text: text.to_string(),
            }),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    Pending,
    Accepted,
    Rejected,
}

/// Block marks are desktop-local: core has no method for them (#6). A block is
/// known by its file and `@@` header, so it keeps its mark across a refresh.
#[derive(Debug, Default)]
pub struct Marks(HashMap<(String, String), Mark>);

fn key(path: &str, block: &Block) -> (String, String) {
    (path.to_string(), block.header.clone())
}

impl Marks {
    pub fn get(&self, path: &str, block: &Block) -> Mark {
        self.0.get(&key(path, block)).copied().unwrap_or_default()
    }

    /// Accepting an accepted block clears it; so does rejecting a rejected one.
    pub fn accept(&mut self, path: &str, block: &Block) {
        self.toggle(path, block, Mark::Accepted);
    }

    pub fn reject(&mut self, path: &str, block: &Block) {
        self.toggle(path, block, Mark::Rejected);
    }

    fn toggle(&mut self, path: &str, block: &Block, mark: Mark) {
        if self.get(path, block) == mark {
            self.0.remove(&key(path, block));
        } else {
            self.0.insert(key(path, block), mark);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub terminal: String,
    pub label: String,
    pub state: AgentState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    NoComments,
    NoAgent,
    /// Selectable, but core would answer `agent_busy`: send stays disabled.
    Working(String),
    Ready(String),
}

/// The agents a review can go to, and the one picked.
#[derive(Debug, Default)]
pub struct Picker {
    agents: Vec<Agent>,
    selected: Option<String>,
}

impl Picker {
    pub fn new(agents: Vec<Agent>) -> Self {
        let mut p = Picker::default();
        p.set_agents(agents);
        p
    }

    /// A pick that is still listed and selectable stays; with one agent left
    /// that is the pick.
    pub fn set_agents(&mut self, agents: Vec<Agent>) {
        self.agents = agents;
        let kept = self.selected.take().filter(|id| self.can_pick(id));
        self.selected = kept.or_else(|| match self.agents.as_slice() {
            [only] if only.state != AgentState::Blocked => Some(only.terminal.clone()),
            _ => None,
        });
    }

    pub fn agents(&self) -> &[Agent] {
        &self.agents
    }

    pub fn selected(&self) -> Option<&str> {
        self.selected.as_deref()
    }

    fn can_pick(&self, terminal: &str) -> bool {
        self.agents
            .iter()
            .any(|a| a.terminal == terminal && a.state != AgentState::Blocked)
    }

    /// A `blocked` agent is refused: typing would answer its prompt.
    pub fn select(&mut self, terminal: &str) -> bool {
        let ok = self.can_pick(terminal);
        if ok {
            self.selected = Some(terminal.to_string());
        }
        ok
    }

    pub fn gate(&self, comments: usize) -> Gate {
        if comments == 0 {
            return Gate::NoComments;
        }
        let Some(id) = self.selected.clone() else {
            return Gate::NoAgent;
        };
        match self.agents.iter().find(|a| a.terminal == id) {
            Some(a) if a.state == AgentState::Working => Gate::Working(id),
            _ => Gate::Ready(id),
        }
    }
}

/// "Sin comentarios", "1 comentario", "2 comentarios".
pub fn count_label(n: usize) -> String {
    match n {
        0 => t("review.count.none"),
        1 => t("review.count.one"),
        _ => t_with("review.count.many", &[("n", &n.to_string())]),
    }
}

/// "Enviar 2 comentarios" (the keycap is the view's).
pub fn send_label(n: usize) -> String {
    match n {
        1 => t("review.send.one"),
        _ => t_with("review.send.many", &[("n", &n.to_string())]),
    }
}

/// "+18 −4".
pub fn delta_label(add: u32, del: u32) -> String {
    t_with(
        "review.delta",
        &[("add", &add.to_string()), ("del", &del.to_string())],
    )
}

/// "Bloque 2 de 3".
pub fn block_of(n: usize, total: usize) -> String {
    t_with(
        "review.block.of",
        &[("n", &n.to_string()), ("total", &total.to_string())],
    )
}
