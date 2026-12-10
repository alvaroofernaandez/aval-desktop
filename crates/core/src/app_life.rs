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
fn confirm(id: &str, primary: &str, opener: &str) -> Request {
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

/// Quit now when nothing runs, else ask. `restart` is the "restart to
/// update" variant. The primary is `quit` in both.
pub fn quit(summary: &Summary, restart: bool, opener: &str) -> Quit {
    if summary.is_empty() {
        return Quit::Now;
    }
    let id = if restart { "restart" } else { "quit" };
    Quit::Ask(confirm(id, "quit", opener))
}

/// What closing a pane does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Close {
    Now,
    Ask(Request),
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
