//! Moving between tabs, spaces and panes, and the inline rename. Pure: the
//! window feeds it core's tree and acts on the answer.

use crate::workspace::{Node, Toward, Tree};

/// `from` moved `delta` places in a ring of `len`.
fn wrap(from: usize, delta: i32, len: usize) -> usize {
    (from as i64 + i64::from(delta)).rem_euclid(len as i64) as usize
}

/// The tab `delta` places from `tab`, wrapping inside its space.
pub fn step_tab(tree: &Tree, tab: &str, delta: i32) -> Option<String> {
    let tabs = &tree
        .workspaces
        .iter()
        .find(|w| w.tabs.iter().any(|t| t.id == tab))?
        .tabs;
    let at = tabs.iter().position(|t| t.id == tab)?;
    Some(tabs[wrap(at, delta, tabs.len())].id.clone())
}

/// Tab number `n` (from 1) of the space that holds `tab`.
pub fn nth_tab(tree: &Tree, tab: &str, n: usize) -> Option<String> {
    let space = tree
        .workspaces
        .iter()
        .find(|w| w.tabs.iter().any(|t| t.id == tab))?;
    space.tabs.get(n.checked_sub(1)?).map(|t| t.id.clone())
}

/// The spaces a key can land on: the shown ones that hold a tab.
fn reachable(tree: &Tree) -> Vec<&str> {
    let shown = tree.shown();
    let with_tabs = shown.iter().filter(|s| !s.tabs.is_empty());
    with_tabs.map(|s| s.id.as_str()).collect()
}

/// The space `delta` places from `space` among the shown ones that have a tab.
pub fn step_space(tree: &Tree, space: &str, delta: i32) -> Option<String> {
    let spaces = reachable(tree);
    let at = spaces.iter().position(|s| *s == space)?;
    Some(spaces[wrap(at, delta, spaces.len())].to_string())
}

/// Space number `n` (from 1) among the shown ones that have a tab.
pub fn nth_space(tree: &Tree, n: usize) -> Option<String> {
    let spaces = reachable(tree);
    spaces.get(n.checked_sub(1)?).map(|s| s.to_string())
}

/// The number an action id ends in: `tab.select_3` is 3.
pub fn digit(id: &str) -> Option<usize> {
    id.rsplit('_').next()?.parse().ok()
}

/// The pane to focus when moving `to` from `pane`.
pub fn go(layout: &Node, pane: &str, to: Toward) -> Option<String> {
    layout.neighbour(pane, to).map(|(target, _)| target)
}

/// What a rename names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Tab(String),
    Space(String),
}

/// A name being typed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rename {
    pub target: Target,
    pub text: String,
    /// The last Enter found the name empty.
    pub refused: bool,
}

impl Rename {
    pub fn new(target: Target, current: &str) -> Self {
        Rename {
            target,
            text: current.to_string(),
            refused: false,
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.text.push_str(text);
        self.refused = false;
    }

    pub fn backspace(&mut self) {
        self.text.pop();
        self.refused = false;
    }

    /// The name to send, trimmed; none (and `refused` set) when it is empty.
    pub fn commit(&mut self) -> Option<String> {
        let name = self.text.trim();
        self.refused = name.is_empty();
        (!self.refused).then(|| name.to_string())
    }
}
