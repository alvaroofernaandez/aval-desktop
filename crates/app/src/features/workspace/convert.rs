//! The protocol's types into the tree's own (`aval-desktop-core` depends on
//! no workspace crate).

use aval_desktop_core::workspace::{Change, Dir, Listed, NewTerminal, State, Tree};
use aval_desktop_protocol::events::ModelEvent;
use aval_desktop_protocol::types::{ModelResult, TerminalInfo, TerminalState};

pub fn listed(t: &TerminalInfo) -> Listed {
    Listed {
        id: t.id.clone(),
        command: t.command.clone(),
        cwd: t.cwd.clone(),
        // A state a newer core sends claims nothing here.
        state: state(t.state).unwrap_or(State::Created),
        exit_code: t.exit_code,
        parent: t.parent.clone(),
        workspace: t.workspace.clone(),
    }
}

/// The tree of core's `model` snapshot; none when its JSON is not the model's.
pub fn tree(model: &ModelResult) -> Option<Tree> {
    let spaces = serde_json::from_value(model.workspaces.clone()).ok()?;
    Some(Tree::from_model(spaces))
}

/// An unknown state becomes none: a `state` op without one marks the tree stale.
pub fn change(e: &ModelEvent) -> Change {
    Change {
        seq: e.seq,
        op: e.op.clone(),
        workspace: e.workspace.clone(),
        tab: e.tab.clone(),
        pane: e.pane.clone(),
        target: e.target.clone(),
        dir: e.dir.as_deref().and_then(dir),
        name: e.name.clone(),
        terminal: e.terminal.as_ref().map(|t| NewTerminal {
            id: t.id.clone(),
            cwd: t.cwd.clone(),
            command: t.command.clone(),
            parent_id: t.parent_id.clone(),
        }),
        state: e.state.and_then(state),
        code: e.code,
    }
}

fn dir(s: &str) -> Option<Dir> {
    match s {
        "row" => Some(Dir::Row),
        "column" => Some(Dir::Column),
        _ => None,
    }
}

fn state(s: TerminalState) -> Option<State> {
    match s {
        TerminalState::Alive => Some(State::Alive),
        TerminalState::Restoring => Some(State::Restoring),
        TerminalState::Exited => Some(State::Exited),
        TerminalState::Unknown => None,
    }
}
