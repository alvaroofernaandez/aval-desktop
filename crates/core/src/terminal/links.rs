//! `path:line` links in terminal output (#16): a hand-written scanner over the
//! cells of one line, and the rule that finds the file a path names.

/// A link in a line of cells: `len` cells from column `start`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub start: usize,
    pub len: usize,
    pub path: String,
    pub line: u32,
    pub col: Option<u32>,
}

fn is_path_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '~' | '+' | '-')
}

/// Marks the cells of every `scheme://...` word: a URL is never a path.
fn url_mask(cells: &[char]) -> Vec<bool> {
    let mut mask = vec![false; cells.len()];
    let mut i = 0;
    while i + 2 < cells.len() {
        if cells[i] == ':' && cells[i + 1] == '/' && cells[i + 2] == '/' {
            let mut from = i;
            while from > 0
                && (cells[from - 1].is_ascii_alphanumeric() || "+-.".contains(cells[from - 1]))
            {
                from -= 1;
            }
            let mut to = i;
            while to < cells.len() && !cells[to].is_whitespace() {
                to += 1;
            }
            mask[from..to].iter_mut().for_each(|m| *m = true);
            i = to;
        } else {
            i += 1;
        }
    }
    mask
}

/// A path has a `/`, or an extension with a letter in its last segment.
fn looks_like_path(path: &[char]) -> bool {
    if !path.iter().any(|c| c.is_ascii_alphanumeric()) {
        return false;
    }
    if path.contains(&'/') {
        return true;
    }
    path.iter()
        .rposition(|c| *c == '.')
        .is_some_and(|dot| path[dot + 1..].iter().any(|c| c.is_ascii_alphabetic()))
}

/// The digits at `at`, and where they end.
fn number(cells: &[char], at: usize) -> Option<(u32, usize)> {
    let len = cells[at..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count();
    if len == 0 || len > 9 {
        return None;
    }
    let n: String = cells[at..at + len].iter().collect();
    Some((n.parse().ok()?, at + len))
}

/// The `path:line` and `path:line:col` references of one line of cells.
pub fn scan(cells: &[char]) -> Vec<Link> {
    let urls = url_mask(cells);
    let mut links = Vec::new();
    let mut i = 0;
    while i < cells.len() {
        if !is_path_char(cells[i]) || urls[i] {
            i += 1;
            continue;
        }
        let start = i;
        while i < cells.len() && is_path_char(cells[i]) && !urls[i] {
            i += 1;
        }
        let path = &cells[start..i];
        if cells.get(i) != Some(&':') || !looks_like_path(path) {
            continue;
        }
        let Some((line, mut end)) = number(cells, i + 1).filter(|(n, _)| *n > 0) else {
            continue;
        };
        let mut col = None;
        if cells.get(end) == Some(&':') {
            if let Some((c, after)) = number(cells, end + 1) {
                col = Some(c);
                end = after;
            }
        }
        links.push(Link {
            start,
            len: end - start,
            path: path.iter().collect(),
            line,
            col,
        });
        i = end;
    }
    links
}

/// Where a link's path is looked for.
#[derive(Clone, Copy, Debug)]
pub struct Roots<'a> {
    /// The cwd of the terminal.
    pub cwd: &'a str,
    /// The root of its repo.
    pub root: &'a str,
    pub home: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    At(String),
    Missing,
}

fn join(dir: &str, path: &str) -> String {
    let path = path.strip_prefix("./").unwrap_or(path);
    format!("{}/{path}", dir.trim_end_matches('/'))
}

/// The file `path` names: absolute and `~` paths as they are; a relative one
/// against the cwd, then the repo root. `exists` is the file system.
pub fn resolve(path: &str, roots: &Roots, exists: impl Fn(&str) -> bool) -> Found {
    let candidates: Vec<String> = if path.starts_with('/') {
        vec![path.to_string()]
    } else if let Some(rest) = path.strip_prefix("~/") {
        roots.home.map(|h| join(h, rest)).into_iter().collect()
    } else {
        vec![join(roots.cwd, path), join(roots.root, path)]
    };
    candidates
        .into_iter()
        .find(|c| exists(c))
        .map_or(Found::Missing, Found::At)
}
