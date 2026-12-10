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

/// A tab's layout. Before G1 core cannot split, so every tab is one pane.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Node {
    Pane { pane: String },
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
    pub op: String,
    pub workspace: Option<String>,
    pub tab: Option<String>,
    pub pane: Option<String>,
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
