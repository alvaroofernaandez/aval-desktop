//! Find in the terminal: matches and the one in view.

use super::select::Lines;

/// `len` counts cells; a wide character is two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Every match of `query` in `lines`, reading order, ignoring case. Nothing
/// for an empty query. A match lies in one line.
pub fn find(lines: &dyn Lines, query: &str) -> Vec<Match> {
    let want: Vec<char> = query.chars().map(fold).collect();
    let mut found = Vec::new();
    if want.is_empty() {
        return found;
    }
    for n in 0..lines.len() {
        let Some(line) = lines.line(n) else { continue };
        // (folded char, column, cells it takes)
        let chars: Vec<(char, usize, usize)> = line
            .cells
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.spacer)
            .map(|(col, c)| {
                let wide = line.cells.get(col + 1).is_some_and(|s| s.spacer);
                (fold(c.ch), col, 1 + usize::from(wide))
            })
            .collect();
        if chars.len() < want.len() {
            continue;
        }
        for i in 0..=chars.len() - want.len() {
            if chars[i..i + want.len()]
                .iter()
                .map(|c| c.0)
                .eq(want.iter().copied())
            {
                let (first, last) = (chars[i], chars[i + want.len() - 1]);
                found.push(Match {
                    line: n,
                    col: first.1,
                    len: last.1 + last.2 - first.1,
                });
            }
        }
    }
    found
}

/// The matches of a query and which one is current.
#[derive(Debug, Default)]
pub struct Finder {
    matches: Vec<Match>,
    current: Option<usize>,
}

impl Finder {
    /// A new query: the current match is the last one, the nearest to the prompt.
    pub fn set(&mut self, lines: &dyn Lines, query: &str) {
        self.matches = find(lines, query);
        self.current = self.matches.len().checked_sub(1);
    }

    /// The same query over new lines: the current match stays when it still exists.
    pub fn refresh(&mut self, lines: &dyn Lines, query: &str) {
        let old = self.current();
        self.matches = find(lines, query);
        self.current = old
            .and_then(|o| {
                self.matches
                    .iter()
                    .position(|m| (m.line, m.col) == (o.line, o.col))
            })
            .or(self.matches.len().checked_sub(1));
    }

    pub fn next(&mut self) {
        let n = self.matches.len();
        self.current = self.current.map(|i| (i + 1) % n);
    }

    pub fn prev(&mut self) {
        let n = self.matches.len();
        self.current = self.current.map(|i| (i + n - 1) % n);
    }

    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    pub fn current(&self) -> Option<Match> {
        self.current.and_then(|i| self.matches.get(i).copied())
    }

    /// 1-based index of the current match, for "2 of 5".
    pub fn index(&self) -> Option<usize> {
        self.current.map(|i| i + 1)
    }
}
