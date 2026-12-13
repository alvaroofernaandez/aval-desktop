//! Git panel rules (#19): parsers for what `git` prints, the rows the Cambios
//! section shows and the commit-readiness rule. Pure: the app runs `git`.

use std::collections::HashMap;

use crate::i18n::{t, t_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Letter {
    Added,
    Modified,
    Deleted,
    Renamed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    /// The state in the index (staged), if any.
    pub index: Option<Letter>,
    /// The state in the work tree (unstaged), if any.
    pub worktree: Option<Letter>,
    pub untracked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    pub branch: Option<String>,
    pub ahead: u32,
    pub files: Vec<Change>,
}

/// `git status --porcelain=v2 --branch -z`.
pub fn parse_status(out: &str) -> Status {
    let mut status = Status::default();
    let mut entries = out.split('\0');
    while let Some(entry) = entries.next() {
        if let Some(head) = entry.strip_prefix("# branch.head ") {
            status.branch = (head != "(detached)").then(|| head.to_string());
        } else if let Some(ab) = entry.strip_prefix("# branch.ab ") {
            let ahead = ab.split(' ').next().and_then(|a| a.strip_prefix('+'));
            status.ahead = ahead.and_then(|a| a.parse().ok()).unwrap_or(0);
        } else if let Some(path) = entry.strip_prefix("? ") {
            status.files.push(Change {
                path: path.to_string(),
                index: None,
                worktree: Some(Letter::Added),
                untracked: true,
            });
        } else if let Some(change) = changed(entry) {
            status.files.push(change);
            if entry.starts_with("2 ") {
                entries.next(); // the original path of a rename
            }
        }
    }
    status
}

/// An ordinary (`1`) or renamed (`2`) entry; unmerged and ignored are left out.
fn changed(entry: &str) -> Option<Change> {
    let fields = if entry.starts_with("1 ") {
        9
    } else if entry.starts_with("2 ") {
        10
    } else {
        return None;
    };
    let mut parts = entry.splitn(fields, ' ');
    let xy = parts.nth(1)?.as_bytes();
    let path = parts.last()?;
    Some(Change {
        path: path.to_string(),
        index: letter(*xy.first()?),
        worktree: letter(*xy.get(1)?),
        untracked: false,
    })
}

fn letter(code: u8) -> Option<Letter> {
    match code {
        b'A' => Some(Letter::Added),
        b'M' | b'T' => Some(Letter::Modified),
        b'D' => Some(Letter::Deleted),
        b'R' | b'C' => Some(Letter::Renamed),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub add: u32,
    pub del: u32,
}

/// `git diff --numstat -z`, by path (a rename by its new path). A binary
/// file counts as 0 and 0.
pub fn parse_numstat(out: &str) -> HashMap<String, Count> {
    let mut counts = HashMap::new();
    let mut entries = out.split('\0');
    while let Some(entry) = entries.next() {
        let mut parts = entry.splitn(3, '\t');
        let (Some(add), Some(del), Some(path)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let path = if path.is_empty() {
            entries.next(); // a rename: the old path, then the new one
            entries.next()
        } else {
            Some(path)
        };
        let count = Count {
            add: add.parse().unwrap_or(0),
            del: del.parse().unwrap_or(0),
        };
        if let Some(path) = path {
            counts.insert(path.to_string(), count);
        }
    }
    counts
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub files: usize,
    pub add: u32,
    pub del: u32,
}

/// The preview of a commit: the totals of `git diff --cached --numstat -z`.
pub fn preview_totals(cached_numstat: &str) -> Totals {
    let counts = parse_numstat(cached_numstat);
    Totals {
        files: counts.len(),
        add: counts.values().map(|c| c.add).sum(),
        del: counts.values().map(|c| c.del).sum(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotReady {
    NoMessage,
    NoStaged,
}

/// A commit needs a message and at least one staged file.
pub fn ready(message: &str, staged: usize) -> Result<(), NotReady> {
    if message.trim().is_empty() {
        Err(NotReady::NoMessage)
    } else if staged == 0 {
        Err(NotReady::NoStaged)
    } else {
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub letter: Letter,
    pub count: Count,
}

impl Row {
    /// "+112 −0", as the board draws it.
    pub fn delta(&self) -> String {
        format!("+{} \u{2212}{}", self.count.add, self.count.del)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sections {
    pub staged: Vec<Row>,
    pub unstaged: Vec<Row>,
}

/// The rows of Cambios: staged ones from the index state and `git diff --cached`
/// counts, unstaged ones from the work tree state and `git diff` counts.
pub fn sections(
    status: &Status,
    staged: &HashMap<String, Count>,
    unstaged: &HashMap<String, Count>,
) -> Sections {
    let mut out = Sections::default();
    for change in &status.files {
        if let Some(letter) = change.index {
            out.staged.push(row(change, letter, staged));
        }
        if let Some(letter) = change.worktree {
            out.unstaged.push(row(change, letter, unstaged));
        }
    }
    out
}

fn row(change: &Change, letter: Letter, counts: &HashMap<String, Count>) -> Row {
    let (folder, name) = change.path.rsplit_once('/').unwrap_or(("", &change.path));
    Row {
        path: change.path.clone(),
        name: name.to_string(),
        folder: folder.to_string(),
        letter,
        count: counts.get(&change.path).copied().unwrap_or_default(),
    }
}

/// "Cambios · 5 archivos · feat/review-pane · 2 por delante".
pub fn header(status: &Status) -> String {
    let files = match status.files.len() {
        1 => t("git.files.one"),
        n => t_with("git.files.many", &[("n", &n.to_string())]),
    };
    let branch = status.branch.clone().unwrap_or_else(|| t("git.detached"));
    let header = t_with("git.header", &[("files", &files), ("branch", &branch)]);
    match status.ahead {
        0 => header,
        n => t_with(
            "git.header.ahead",
            &[("header", &header), ("n", &n.to_string())],
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Staged,
    Unstaged,
}

impl Sections {
    /// Every row in the order the panel draws them, staged first.
    pub fn rows(&self) -> Vec<(Side, &Row)> {
        let staged = self.staged.iter().map(|r| (Side::Staged, r));
        staged
            .chain(self.unstaged.iter().map(|r| (Side::Unstaged, r)))
            .collect()
    }
}

/// The row after moving `delta` from `at` in a list of `len`, held inside it.
pub fn step(len: usize, at: usize, delta: i32) -> usize {
    let last = len.saturating_sub(1) as i64;
    (at as i64 + delta as i64).clamp(0, last) as usize
}
