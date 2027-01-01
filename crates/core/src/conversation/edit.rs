//! A file the agent edits, as the edit card shows it.

use super::{Diff, Item, Step, StepState};
use crate::i18n::t_with;

pub const MAX_ROWS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub number: usize,
    pub mark: Mark,
    pub text: String,
}

/// Context lines kept on each side of a change.
const CONTEXT: usize = 2;
/// The middle of a diff is compared line by line up to this many pairs; past
/// it the whole middle counts as replaced.
const LIMIT: usize = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditCard {
    pub path: String,
    rows: Vec<Row>,
}

impl EditCard {
    pub fn new(diff: &Diff) -> Self {
        EditCard {
            path: diff.path.clone(),
            rows: rows(&diff.old, &diff.new),
        }
    }

    pub fn added(&self) -> usize {
        self.count(Mark::Added)
    }

    pub fn removed(&self) -> usize {
        self.count(Mark::Removed)
    }

    fn count(&self, mark: Mark) -> usize {
        self.rows.iter().filter(|r| r.mark == mark).count()
    }

    /// The first `MAX_ROWS` rows.
    pub fn visible(&self) -> &[Row] {
        &self.rows[..self.rows.len().min(MAX_ROWS)]
    }

    /// Rows past the visible ones.
    pub fn more(&self) -> usize {
        self.rows.len().saturating_sub(MAX_ROWS)
    }

    /// "10 líneas más".
    pub fn more_label(&self) -> Option<String> {
        match self.more() {
            0 => None,
            n => Some(t_with("conversation.edit.more", &[("n", &n.to_string())])),
        }
    }
}

/// The edits that went through: a failed one (not allowed, say) changed nothing.
pub(super) fn edits(items: &[Item]) -> impl Iterator<Item = (&Step, &EditCard)> {
    items.iter().filter_map(|i| match i {
        Item::Step(s) if s.call.state != StepState::Failed => Some((s, s.edit.as_ref()?)),
        _ => None,
    })
}

fn rows(old: &str, new: &str) -> Vec<Row> {
    let (old, new): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    let head = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let tail = old[head..]
        .iter()
        .rev()
        .zip(new[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (mo, mn) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);

    let mut ops: Vec<(Mark, &str)> = old[..head].iter().map(|l| (Mark::Context, *l)).collect();
    ops.extend(middle(mo, mn));
    ops.extend(old[old.len() - tail..].iter().map(|l| (Mark::Context, *l)));

    // Number the rows, then keep the changes and their nearest context.
    let (mut o, mut n) = (0, 0);
    let numbered: Vec<Row> = ops
        .into_iter()
        .map(|(mark, text)| {
            let number = match mark {
                Mark::Removed => {
                    o += 1;
                    o
                }
                Mark::Added => {
                    n += 1;
                    n
                }
                Mark::Context => {
                    o += 1;
                    n += 1;
                    n
                }
            };
            Row {
                number,
                mark,
                text: text.into(),
            }
        })
        .collect();
    let changed: Vec<usize> = (0..numbered.len())
        .filter(|&i| numbered[i].mark != Mark::Context)
        .collect();
    numbered
        .into_iter()
        .enumerate()
        .filter(|(i, _)| changed.iter().any(|c| c.abs_diff(*i) <= CONTEXT))
        .map(|(_, r)| r)
        .collect()
}

/// The lines between the common head and tail: removed ones first, then added,
/// with the lines both sides still share in between as context.
fn middle<'a>(old: &[&'a str], new: &[&'a str]) -> Vec<(Mark, &'a str)> {
    let replaced = || {
        let removed = old.iter().map(|l| (Mark::Removed, *l));
        removed
            .chain(new.iter().map(|l| (Mark::Added, *l)))
            .collect()
    };
    if old.len() * new.len() > LIMIT {
        return replaced();
    }
    // lcs[i][j]: the longest shared run of old[i..] and new[j..].
    let mut lcs = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            lcs[i][j] = if old[i] == new[j] {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let (mut out, mut gone, mut came) = (Vec::new(), Vec::new(), Vec::new());
    while i < old.len() || j < new.len() {
        if i < old.len() && j < new.len() && old[i] == new[j] {
            out.append(&mut gone);
            out.append(&mut came);
            out.push((Mark::Context, old[i]));
            (i, j) = (i + 1, j + 1);
        } else if j == new.len() || (i < old.len() && lcs[i + 1][j] >= lcs[i][j + 1]) {
            gone.push((Mark::Removed, old[i]));
            i += 1;
        } else {
            came.push((Mark::Added, new[j]));
            j += 1;
        }
    }
    out.append(&mut gone);
    out.append(&mut came);
    out
}
