//! Row heights of the diff and the window of rows in view.

use aval_desktop_core::review::Kind;

/// A hunk header row, as the Review board draws it.
pub const HEAD: f32 = 24.;
/// A code row.
pub const ROW: f32 = 20.;
/// A saved comment under its line: 36 px and 4 px above and below.
pub const CARD: f32 = 44.;
/// The comment box under its line: 122 px and 6 px above and below.
pub const EDITOR: f32 = 134.;

/// A row with what hangs under it: the box takes the place of the card.
pub fn height(kind: Kind, card: bool, editor: bool) -> f32 {
    let own = if kind == Kind::Hunk { HEAD } else { ROW };
    match (editor, card) {
        (true, _) => own + EDITOR,
        (false, true) => own + CARD,
        (false, false) => own,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// The first row that shows and one past the last.
    pub first: usize,
    pub end: usize,
    /// The height of the rows before `first`, and of all of them.
    pub before: f32,
    pub total: f32,
}

/// The rows that touch the `view` px starting `top` px down.
pub fn window(heights: &[f32], top: f32, view: f32) -> Window {
    let total: f32 = heights.iter().sum();
    let (mut first, mut before, mut at) = (None, 0., 0.);
    let mut end = 0;
    for (i, h) in heights.iter().enumerate() {
        if first.is_none() && at + h > top {
            first = Some(i);
            before = at;
        }
        if at < top + view {
            end = i + 1;
        }
        at += h;
    }
    match first {
        Some(first) => Window {
            first,
            end,
            before,
            total,
        },
        None => Window {
            first: heights.len(),
            end: heights.len(),
            before: total,
            total,
        },
    }
}

/// The scroll that shows `row` with the least movement from `top`.
pub fn scroll_into_view(heights: &[f32], row: usize, top: f32, view: f32) -> f32 {
    let start: f32 = heights.iter().take(row).sum();
    let bottom = start + heights.get(row).copied().unwrap_or(0.);
    if start < top {
        start
    } else if bottom > top + view {
        bottom - view
    } else {
        top
    }
}
