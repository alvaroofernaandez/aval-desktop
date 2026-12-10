//! Diff review (#6): files, blocks, comment drafts and the agent to send to.
//! Pure: the rows and comments come from core's `review.*` methods.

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
