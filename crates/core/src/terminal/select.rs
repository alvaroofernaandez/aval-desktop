//! A selection over lines of cells, and the text it copies.

/// One cell of a line; `spacer` is the right half of a wide character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub spacer: bool,
}

/// A row of the grid. `wrapped`: the text goes on in the next line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub cells: Vec<Cell>,
    pub wrapped: bool,
}

/// The lines of the history and the screen, oldest first.
pub trait Lines {
    fn len(&self) -> usize;
    fn line(&self, idx: usize) -> Option<Line>;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Lines for Vec<Line> {
    fn len(&self) -> usize {
        Vec::len(self)
    }
    fn line(&self, idx: usize) -> Option<Line> {
        self.get(idx).cloned()
    }
}

/// A cell: `line` counts from the oldest line of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Cells,
    Word,
    Line,
}

/// The cells from `start` to `end`, both included, reading order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: Pos,
    pub end: Pos,
}

impl Span {
    /// The columns `[from, to)` of `line` that are inside, for a line `width` wide.
    pub fn cols_on(&self, line: usize, width: usize) -> Option<(usize, usize)> {
        if line < self.start.line || line > self.end.line {
            return None;
        }
        let from = if line == self.start.line {
            self.start.col
        } else {
            0
        };
        let to = if line == self.end.line {
            (self.end.col + 1).min(width)
        } else {
            width
        };
        (from < to).then_some((from, to))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    anchor: Pos,
    head: Pos,
    mode: Mode,
}

impl Selection {
    pub fn new(at: Pos, mode: Mode) -> Self {
        Selection {
            anchor: at,
            head: at,
            mode,
        }
    }

    /// The pointer moved to `to` with the button down.
    pub fn drag(&mut self, to: Pos) {
        self.head = to;
    }

    /// What it covers; `None` for a click that did not drag.
    pub fn span(&self, lines: &dyn Lines) -> Option<Span> {
        let (a, b) = (snap(lines, self.anchor), snap(lines, self.head));
        match self.mode {
            Mode::Cells => {
                if a == b {
                    return None;
                }
                let (start, mut end) = (a.min(b), a.max(b));
                if lines
                    .line(end.line)
                    .and_then(|l| l.cells.get(end.col + 1).copied())
                    .is_some_and(|c| c.spacer)
                {
                    end.col += 1;
                }
                Some(Span { start, end })
            }
            Mode::Word => {
                let (a, b) = (word(lines, a)?, word(lines, b)?);
                Some(Span {
                    start: a.start.min(b.start),
                    end: a.end.max(b.end),
                })
            }
            Mode::Line => {
                let (a, b) = (a.min(b), a.max(b));
                let (first, last) = (group_start(lines, a.line), group_end(lines, b.line));
                let width = lines.line(last)?.cells.len();
                Some(Span {
                    start: Pos {
                        line: first,
                        col: 0,
                    },
                    end: Pos {
                        line: last,
                        col: width.saturating_sub(1),
                    },
                })
            }
        }
    }

    /// The text it copies; `None` when nothing is selected.
    pub fn text(&self, lines: &dyn Lines) -> Option<String> {
        let span = self.span(lines)?;
        let mut out = String::new();
        for n in span.start.line..=span.end.line {
            let line = lines.line(n)?;
            let len = line.cells.len();
            let from = if n == span.start.line {
                span.start.col
            } else {
                0
            };
            let to = if n == span.end.line {
                (span.end.col + 1).min(len)
            } else {
                len
            };
            let part: String = line
                .cells
                .get(from..to.max(from))
                .unwrap_or_default()
                .iter()
                .filter(|c| !c.spacer)
                .map(|c| c.ch)
                .collect();
            // A wrapped line is full: its blanks are text. Others end at their last glyph.
            if to >= len && !line.wrapped {
                out.push_str(part.trim_end_matches(' '));
            } else {
                out.push_str(&part);
            }
            if n != span.end.line && !line.wrapped {
                out.push('\n');
            }
        }
        Some(out)
    }
}

/// A position on a wide character's spacer moves onto the character.
fn snap(lines: &dyn Lines, mut p: Pos) -> Pos {
    if let Some(line) = lines.line(p.line)
        && line.cells.get(p.col).is_some_and(|c| c.spacer)
    {
        p.col = p.col.saturating_sub(1);
    }
    p
}

#[derive(PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Other,
}

fn class(ch: char) -> Class {
    if ch == ' ' || ch == '\0' {
        Class::Blank
    } else if ch.is_alphanumeric() || "_-./~@:%+=#".contains(ch) {
        Class::Word
    } else {
        Class::Other
    }
}

/// The run of one class around `p`, within its line.
fn word(lines: &dyn Lines, p: Pos) -> Option<Span> {
    let line = lines.line(p.line)?;
    let classes: Vec<Class> = line.cells.iter().map(|c| class(c.ch)).collect();
    let at = classes.get(p.col)?;
    let mut start = p.col;
    while start > 0 && classes[start - 1] == *at {
        start -= 1;
    }
    let mut end = p.col;
    while end + 1 < classes.len() && classes[end + 1] == *at {
        end += 1;
    }
    Some(Span {
        start: Pos {
            line: p.line,
            col: start,
        },
        end: Pos {
            line: p.line,
            col: end,
        },
    })
}

fn group_start(lines: &dyn Lines, mut n: usize) -> usize {
    while n > 0 && lines.line(n - 1).is_some_and(|l| l.wrapped) {
        n -= 1;
    }
    n
}

fn group_end(lines: &dyn Lines, mut n: usize) -> usize {
    while n + 1 < lines.len() && lines.line(n).is_some_and(|l| l.wrapped) {
        n += 1;
    }
    n
}
