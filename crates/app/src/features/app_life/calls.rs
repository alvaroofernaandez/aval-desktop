//! The core calls the quit guard needs: what runs, and `kill`.

use std::path::Path;

use aval_desktop_core::app_life::{Agent, AgentState, Reopen};
use aval_desktop_core::workspace::Listed;
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::types::{AgentInfo, Agents, Kill, Ls, Run};

use crate::features::workspace::convert;

/// What core runs now: `ls` and `agents`.
#[derive(Debug, Default)]
pub struct Running {
    pub ls: Vec<Listed>,
    pub agents: Vec<Agent>,
}

fn agent(info: &AgentInfo) -> Agent {
    use aval_desktop_protocol::types::AgentState as Wire;
    Agent {
        terminal: info.terminal.clone(),
        // A state a newer core sends claims no work.
        state: match info.state {
            Wire::Working => AgentState::Working,
            Wire::Blocked => AgentState::Blocked,
            Wire::Done => AgentState::Done,
            Wire::Error => AgentState::Error,
            Wire::Idle | Wire::Unknown => AgentState::Idle,
        },
    }
}

pub fn running(socket: &Path) -> Result<Running, ClientError> {
    let mut conn = Connection::open(socket)?;
    let ls = conn.call(&Ls {})?.iter().map(convert::listed).collect();
    let agents = conn.call(&Agents {})?.iter().map(agent).collect();
    Ok(Running { ls, agents })
}

/// `kill` for each of `ids`, with the helpers each one started.
pub fn stop(socket: &Path, ids: &[String]) -> Result<(), ClientError> {
    let mut conn = Connection::open(socket)?;
    for id in ids {
        conn.call(&Kill {
            id: id.clone(),
            children: true,
        })?;
    }
    Ok(())
}

/// `kill` for one agent, with its helpers; `Err` is core's error code, or
/// `peer` when core could not be reached.
pub fn kill_one(socket: &Path, id: &str) -> Result<(), String> {
    let mut conn = Connection::open(socket).map_err(|_| "peer".to_string())?;
    conn.call(&Kill {
        id: id.into(),
        children: true,
    })
    .map(|_| ())
    .map_err(|e| match e {
        ClientError::Core(e) => e.code.as_str().to_string(),
        _ => "peer".to_string(),
    })
}

/// `run` for a closed pane's plan. Before G1 only a new terminal in the
/// workspace exists; a split plan is not sent.
pub fn reopen(socket: &Path, plan: &Reopen) -> Result<(), ClientError> {
    let Reopen::Terminal {
        workspace,
        command,
        cwd,
    } = plan
    else {
        return Ok(());
    };
    let mut conn = Connection::open(socket)?;
    conn.call(&Run {
        command: command.clone(),
        cwd: cwd.clone(),
        workspace: Some(workspace.clone()),
        parent: None,
        restart: false,
        size: None,
    })?;
    Ok(())
}
