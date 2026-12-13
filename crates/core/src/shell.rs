//! The window shell: what the main area shows with nothing open, where a new
//! terminal starts, which panels are shown, and the shortcuts sheet. Pure.

use serde::{Deserialize, Serialize};

use crate::i18n::t;
use crate::keys::{ACTIONS, Category, Gate, Keymap};
use crate::workspace::Tree;

/// What the main area asks for when it has no terminal to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    NoSpace,
    NoTab,
}

/// What to ask for given `tree`: a space when none is shown, a terminal when
/// the spaces have no tab; none when there is a tab to draw.
pub fn empty(tree: &Tree) -> Option<Empty> {
    let shown = tree.shown();
    if shown.is_empty() {
        Some(Empty::NoSpace)
    } else if shown.iter().all(|s| s.tabs.is_empty()) {
        Some(Empty::NoTab)
    } else {
        None
    }
}

/// Where a new terminal starts: the focused pane's folder, else the home
/// folder (when absolute), else the root.
pub fn start_folder(focused: Option<&str>, home: Option<&str>) -> String {
    focused
        .or(home.filter(|h| h.starts_with('/')))
        .unwrap_or("/")
        .to_string()
}

/// The panels the user hid or opened, kept in `state.json`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Chrome {
    pub sidebar_hidden: bool,
    pub right_open: bool,
}

/// One line of the shortcuts sheet.
pub struct Row {
    pub id: &'static str,
    pub name: String,
    pub binding: String,
}

/// The rows of one category, in registry order.
pub struct Section {
    pub category: Category,
    pub rows: Vec<Row>,
}

/// The shortcuts sheet: every action that is built and has a key or a leader
/// path, grouped by palette category.
pub fn help(keymap: &Keymap) -> Vec<Section> {
    Category::ALL
        .into_iter()
        .filter_map(|category| {
            let rows: Vec<Row> = ACTIONS
                .iter()
                .filter(|a| a.category == category && a.gate != Gate::Pending)
                .map(|a| Row {
                    id: a.id,
                    name: t(&format!("keys.action.{}", a.id)),
                    binding: keymap.binding(a),
                })
                .filter(|r| !r.binding.is_empty())
                .collect();
            (!rows.is_empty()).then_some(Section { category, rows })
        })
        .collect()
}
