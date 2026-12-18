//! What the app does on its own: protect running work on quit and on closing
//! a pane (#37). Pure: the caller passes `ls` and `agents`.

use serde::Deserialize;

use crate::dialogs::{Button, Phase, Request, Role};
use crate::i18n::t_with;
use crate::workspace::{Listed, State};

/// `agent.state` of core's `agents` reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentState {
    Working,
    Blocked,
    Done,
    Idle,
    Error,
}

/// One entry of `agents`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Agent {
    pub terminal: String,
    pub state: AgentState,
}

/// What would be left running if the app quit now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub agents: usize,
    pub helpers: usize,
    pub commands: usize,
}

impl Summary {
    /// Agents count when `working` or `blocked`. A helper is a live terminal
    /// with a parent. A command is any other live terminal that is not an
    /// agent. Core does not say whether a shell is idle, so an open shell
    /// counts as a command (unverified, aval#409).
    pub fn of(ls: &[Listed], agents: &[Agent]) -> Self {
        let is_agent = |id: &str| agents.iter().any(|a| a.terminal == id);
        let working = agents
            .iter()
            .filter(|a| matches!(a.state, AgentState::Working | AgentState::Blocked))
            .count();
        let mut out = Summary {
            agents: working,
            ..Summary::default()
        };
        for t in ls.iter().filter(|t| t.state == State::Alive) {
            if t.parent.is_some() {
                out.helpers += 1;
            } else if !is_agent(&t.id) {
                out.commands += 1;
            }
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.agents + self.helpers + self.commands == 0
    }
}

/// What quitting does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Quit {
    Now,
    Ask(Request),
}

fn button(id: &str, role: Role) -> Button {
    Button {
        id: id.into(),
        role,
    }
}

/// A destructive confirm: Cancel first and focused, the primary last.
pub(crate) fn confirm(id: &str, primary: &str, opener: &str) -> Request {
    Request {
        id: id.into(),
        destructive: true,
        fields: 0,
        buttons: vec![
            button("cancel", Role::Cancel),
            button(primary, Role::Primary),
        ],
        opener: opener.into(),
        phase: Phase::Confirm,
    }
}

/// The quit dialog's request, for when core could not say what runs. The
/// primary is `quit` in both variants.
pub fn ask_quit(restart: bool, opener: &str) -> Request {
    let id = if restart { "restart" } else { "quit" };
    confirm(id, "quit", opener)
}

/// Quit now when nothing runs, else ask. `restart` is the "restart to
/// update" variant. The primary is `quit` in both.
pub fn quit(summary: &Summary, restart: bool, opener: &str) -> Quit {
    if summary.is_empty() {
        return Quit::Now;
    }
    Quit::Ask(ask_quit(restart, opener))
}

/// What closing a pane does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Close {
    Now,
    Ask(Request),
}

/// The close dialog's request, for when core says the pane's terminal has
/// helpers running. The primary is `stop`.
pub fn ask_close_pane(opener: &str) -> Request {
    confirm("close-pane", "stop", opener)
}

/// An idle agent, or no agent, closes without asking. The primary is `stop`
/// (core `kill`).
pub fn close_pane(agent: Option<AgentState>, opener: &str) -> Close {
    match agent {
        Some(AgentState::Working | AgentState::Blocked) => {
            Close::Ask(confirm("close-pane", "stop", opener))
        }
        _ => Close::Now,
    }
}

/// Closing the panes of a tab: one dialog when any of them works.
pub fn close_panes(agents: impl IntoIterator<Item = Option<AgentState>>, opener: &str) -> Close {
    let works = |agent| matches!(agent, Some(AgentState::Working | AgentState::Blocked));
    match agents.into_iter().any(works) {
        true => Close::Ask(confirm("close-pane", "stop", opener)),
        false => Close::Now,
    }
}

/// The summary rows, in the board's order, skipping zero counts.
pub fn quit_lines(summary: &Summary) -> Vec<String> {
    let rows = [
        ("app_life.quit.agents", summary.agents),
        ("app_life.quit.helpers", summary.helpers),
        ("app_life.quit.commands", summary.commands),
    ];
    rows.iter()
        .filter(|(_, n)| *n > 0)
        .map(|(key, n)| {
            let form = if *n == 1 { "one" } else { "other" };
            t_with(&format!("{key}.{form}"), &[("n", &n.to_string())])
        })
        .collect()
}

const STACK_MAX: usize = 10;

/// How long the app waits for core to say what runs, in seconds.
pub const PROBE_SECS: u64 = 3;

/// How long the "closed" notice stays, in seconds.
pub const CLOSED_NOTICE_SECS: u64 = 6;

/// A pane the user closed: enough to run it again where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closed {
    pub name: String,
    pub tab: String,
    pub workspace: String,
    pub command: Vec<String>,
    pub cwd: String,
}

/// The panes closed this run, the last one on top.
#[derive(Clone, Debug, Default)]
pub struct ClosedStack(Vec<Closed>);

impl ClosedStack {
    /// Keeps the last `STACK_MAX`; the oldest is dropped.
    pub fn push(&mut self, closed: Closed) {
        self.0.push(closed);
        if self.0.len() > STACK_MAX {
            self.0.remove(0);
        }
    }

    /// The last closed pane, removed.
    pub fn pop(&mut self) -> Option<Closed> {
        self.0.pop()
    }

    /// The palette entry "Reabrir el panel cerrado" is disabled when empty.
    pub fn can_reopen(&self) -> bool {
        !self.0.is_empty()
    }
}

/// How to bring a closed pane back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reopen {
    /// G1's `pane.split` in the tab it was in.
    Split {
        tab: String,
        command: Vec<String>,
        cwd: String,
    },
    /// Before G1: a new terminal with `run` in the same cwd.
    Terminal {
        workspace: String,
        command: Vec<String>,
        cwd: String,
    },
}

pub fn reopen_plan(closed: &Closed, can_split: bool) -> Reopen {
    let command = closed.command.clone();
    let cwd = closed.cwd.clone();
    if can_split {
        Reopen::Split {
            tab: closed.tab.clone(),
            command,
            cwd,
        }
    } else {
        Reopen::Terminal {
            workspace: closed.workspace.clone(),
            command,
            cwd,
        }
    }
}

/// What opening a terminal or agent in `cwd` needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Agent,
    Terminal,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Folder {
    /// The folder exists; open there.
    Here(String),
    /// An agent tab shows the "No se encuentra la carpeta" card.
    Card { path: String },
    /// A terminal opens in the workspace folder and says so.
    Fallback { cwd: String },
}

pub fn resolve_folder(
    cwd: &str,
    workspace_cwd: &str,
    kind: Kind,
    exists: impl Fn(&str) -> bool,
) -> Folder {
    if exists(cwd) {
        return Folder::Here(cwd.into());
    }
    if kind == Kind::Terminal && exists(workspace_cwd) {
        return Folder::Fallback {
            cwd: workspace_cwd.into(),
        };
    }
    Folder::Card { path: cwd.into() }
}
