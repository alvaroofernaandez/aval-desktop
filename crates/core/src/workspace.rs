//! Core's workspace tree: spaces, tabs and panes, built from `ls` and
//! `model.changed`. Its JSON is core's model (`snapshot.json`, and G1's
//! `model` snapshot).

use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Tree {
    pub workspaces: Vec<Space>,
    /// The tree may differ from core's: an event it cannot apply arrived.
    #[serde(skip)]
    pub stale: bool,
    /// Built from core's `model`, so core can split and the like (G1).
    #[serde(skip)]
    pub model: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Space {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub tabs: Vec<Tab>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Tab {
    pub id: String,
    pub name: String,
    pub layout: Node,
    pub panes: BTreeMap<String, Terminal>,
}

/// A tab's layout as core sends it. Before G1 every tab is one pane.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Node {
    Pane {
        pane: String,
    },
    /// `ratio` is the first side's share in thousandths.
    Split {
        dir: Dir,
        ratio: u16,
        a: Box<Node>,
        b: Box<Node>,
    },
}

/// `row`: side by side; `column`: stacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dir {
    Row,
    Column,
}

impl Node {
    /// The pane ids of the layout, first to last.
    pub fn panes(&self) -> Vec<&str> {
        match self {
            Node::Pane { pane } => vec![pane],
            Node::Split { a, b, .. } => {
                let mut panes = a.panes();
                panes.extend(b.panes());
                panes
            }
        }
    }
}

/// Where a pane looks for a neighbour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
    Up,
    Down,
}

impl Node {
    /// The pane next to `pane` toward `toward`, and the `dir` that puts `pane`
    /// beside it (`pane.move`). None at the edge, or for a pane not in the layout.
    pub fn neighbour(&self, pane: &str, toward: Toward) -> Option<(String, Dir)> {
        let (axis, forward) = match toward {
            Toward::Left => (Dir::Row, false),
            Toward::Right => (Dir::Row, true),
            Toward::Up => (Dir::Column, false),
            Toward::Down => (Dir::Column, true),
        };
        self.look(pane, axis, forward).flatten()
    }

    /// Some when `pane` is in this subtree; the inner option is the neighbour
    /// found so far.
    fn look(&self, pane: &str, axis: Dir, forward: bool) -> Option<Option<(String, Dir)>> {
        match self {
            Node::Pane { pane: id } => (id == pane).then_some(None),
            Node::Split { dir, a, b, .. } => {
                let (inner, first, other) = match a.look(pane, axis, forward) {
                    Some(found) => (found, true, b),
                    None => (b.look(pane, axis, forward)?, false, a),
                };
                if inner.is_some() || *dir != axis || first != forward {
                    return Some(inner);
                }
                let panes = other.panes();
                let near = if forward { panes.first() } else { panes.last() };
                Some(near.map(|p| (p.to_string(), axis)))
            }
        }
    }
}

/// What the gate says of one `model.changed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Skip,
    Apply,
    Refetch,
}

/// The `seq` gate of the follow recipe: the last change the tree holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seq(u64);

impl Seq {
    pub fn at(snapshot: u64) -> Seq {
        Seq(snapshot)
    }

    /// A change from a core without `seq` (0) applies. One at or below the
    /// last is the snapshot's or a duplicate; one past the next is a gap, and
    /// the caller fetches `model` and starts a new gate with `Seq::at`.
    pub fn step(&mut self, change: u64) -> Step {
        if change == 0 {
            return Step::Apply;
        }
        match change.cmp(&(self.0 + 1)) {
            std::cmp::Ordering::Less => Step::Skip,
            std::cmp::Ordering::Equal => {
                self.0 = change;
                Step::Apply
            }
            std::cmp::Ordering::Greater => Step::Refetch,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Terminal {
    pub id: String,
    pub cwd: String,
    pub command: Vec<String>,
    pub state: State,
    #[serde(default)]
    pub exit_code: i32,
    #[serde(default)]
    pub parent_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Created,
    Alive,
    Restoring,
    Exited,
}

/// One terminal of `ls`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Listed {
    pub id: String,
    pub command: Vec<String>,
    pub cwd: String,
    pub state: State,
    #[serde(default)]
    pub exit_code: i32,
    #[serde(default)]
    pub parent: Option<String>,
    #[serde(default)]
    pub workspace: Option<String>,
}

/// One `model.changed` change.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Change {
    pub seq: u64,
    pub op: String,
    pub workspace: Option<String>,
    pub tab: Option<String>,
    pub pane: Option<String>,
    pub target: Option<String>,
    pub dir: Option<Dir>,
    pub name: Option<String>,
    pub terminal: Option<NewTerminal>,
    pub state: Option<State>,
    pub code: Option<i32>,
}

/// The terminal a `tab` change creates; core sends its state empty.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NewTerminal {
    pub id: String,
    pub cwd: String,
    pub command: Vec<String>,
    pub parent_id: Option<String>,
}

/// The workspace core puts a terminal in when `run` names none.
pub const BG: &str = "bg";

impl Tree {
    /// The tree of core's `model` snapshot.
    pub fn from_model(workspaces: Vec<Space>) -> Tree {
        Tree {
            workspaces,
            stale: false,
            model: true,
        }
    }

    /// True when `change` moves panes in the layout: the app asks core for the
    /// `model` again and never works the layout out itself.
    pub fn needs_model(change: &Change) -> bool {
        matches!(change.op.as_str(), "split" | "close" | "move" | "resize")
    }

    /// The tree without the tabs whose terminals all exited.
    pub fn live(&self) -> Tree {
        let mut tree = self.clone();
        for space in &mut tree.workspaces {
            space.tabs.retain(|t| {
                t.panes.is_empty() || t.panes.values().any(|p| p.state != State::Exited)
            });
        }
        tree
    }

    /// The spaces to draw: the named ones in tree order, then `bg` when it
    /// holds a tab. An empty `bg` is never drawn.
    pub fn shown(&self) -> Vec<&Space> {
        let named = self.workspaces.iter().filter(|w| w.id != BG);
        let bg = self
            .workspaces
            .iter()
            .filter(|w| w.id == BG && !w.tabs.is_empty());
        named.chain(bg).collect()
    }

    /// The first tab of space `space`; none when the space is empty or unknown.
    pub fn first_tab(&self, space: &str) -> Option<&str> {
        let space = self.workspaces.iter().find(|w| w.id == space)?;
        space.tabs.first().map(|t| t.id.as_str())
    }

    /// The tree before G1: core's `run` gives every terminal `tN` its own tab
    /// `tN.tab`, named by its command, with the pane `tN.pane`.
    pub fn from_ls(ls: &[Listed]) -> Tree {
        let mut tree = Tree::default();
        for t in ls {
            let workspace = t.workspace.as_deref().unwrap_or(BG);
            let name = if workspace == BG {
                "background"
            } else {
                workspace
            };
            tree.add_space(workspace, name);
            let terminal = Terminal {
                id: t.id.clone(),
                cwd: t.cwd.clone(),
                command: t.command.clone(),
                state: t.state,
                exit_code: t.exit_code,
                parent_id: t.parent.clone(),
            };
            tree.add_tab(
                workspace,
                &format!("{}.tab", t.id),
                &t.command.join(" "),
                &format!("{}.pane", t.id),
                terminal,
            );
        }
        tree
    }

    /// Applies `change`. One already in the tree changes nothing, as the
    /// startup recipe replays the changes `ls` holds. One it cannot apply
    /// leaves the tree as it was and marks it stale.
    pub fn apply(&mut self, change: &Change) {
        let applied = match change.op.as_str() {
            "workspace" => {
                change
                    .workspace
                    .as_deref()
                    .zip(change.name.as_deref())
                    .map(|(id, name)| {
                        self.add_space(id, name);
                        true
                    })
            }
            "tab" => match (
                &change.workspace,
                &change.tab,
                &change.pane,
                &change.terminal,
            ) {
                (Some(ws), Some(tab), Some(pane), Some(t)) => {
                    let terminal = Terminal {
                        id: t.id.clone(),
                        cwd: t.cwd.clone(),
                        command: t.command.clone(),
                        state: State::Created,
                        exit_code: 0,
                        parent_id: t.parent_id.clone(),
                    };
                    let name = change.name.clone().unwrap_or_default();
                    Some(self.add_tab(ws, tab, &name, pane, terminal))
                }
                _ => None,
            },
            "rename" => change
                .name
                .as_deref()
                .map(|name| self.rename(change.workspace.as_deref(), change.tab.as_deref(), name)),
            "state" => match (&change.pane, change.state) {
                (Some(pane), Some(state)) => {
                    Some(self.set_state(pane, state, change.code.unwrap_or(0)))
                }
                _ => None,
            },
            _ => None,
        };
        if applied != Some(true) {
            self.stale = true;
        }
    }

    /// A known workspace is kept.
    fn add_space(&mut self, id: &str, name: &str) {
        if !self.workspaces.iter().any(|w| w.id == id) {
            self.workspaces.push(Space {
                id: id.into(),
                name: name.into(),
                tabs: Vec::new(),
            });
        }
    }

    /// False when the workspace is unknown; a known tab is kept.
    fn add_tab(
        &mut self,
        workspace: &str,
        tab: &str,
        name: &str,
        pane: &str,
        terminal: Terminal,
    ) -> bool {
        if self
            .workspaces
            .iter()
            .flat_map(|w| &w.tabs)
            .any(|t| t.id == tab)
        {
            return true;
        }
        let Some(space) = self.workspaces.iter_mut().find(|w| w.id == workspace) else {
            return false;
        };
        space.tabs.push(Tab {
            id: tab.into(),
            name: name.into(),
            layout: Node::Pane { pane: pane.into() },
            panes: BTreeMap::from([(pane.into(), terminal)]),
        });
        true
    }

    /// Names a workspace or a tab; false when it is unknown.
    fn rename(&mut self, workspace: Option<&str>, tab: Option<&str>, name: &str) -> bool {
        if let Some(id) = workspace {
            let found = self.workspaces.iter_mut().find(|w| w.id == id);
            return found.map(|w| w.name = name.into()).is_some();
        }
        let tabs = self.workspaces.iter_mut().flat_map(|w| &mut w.tabs);
        let found = tabs.into_iter().find(|t| Some(t.id.as_str()) == tab);
        found.map(|t| t.name = name.into()).is_some()
    }

    /// False when the pane is unknown.
    fn set_state(&mut self, pane: &str, state: State, code: i32) -> bool {
        let found = self
            .workspaces
            .iter_mut()
            .flat_map(|w| &mut w.tabs)
            .find_map(|t| t.panes.get_mut(pane));
        let Some(terminal) = found else {
            return false;
        };
        terminal.state = state;
        if state == State::Exited {
            terminal.exit_code = code;
        }
        true
    }
}
