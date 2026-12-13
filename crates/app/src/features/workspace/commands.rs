//! The calls that change core's model (G1): split, close, move, resize, a new
//! tab and a new space. The window never edits its tree: core does, and the
//! change comes back as `model.changed`.

use std::path::Path;
use std::sync::Arc;

use aval_desktop_core::workspace::Dir;
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::types::{
    CellSize, Dir as Wire, PaneClose, PaneMove, PaneResize, PaneSplit, TabNew, TabRename,
    WorkspaceNew, WorkspaceRename,
};
use gpui::{BackgroundExecutor, Task};

/// What the window asks core to do to the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cmd {
    /// A new pane beside `pane`, in `cwd`, as big as `size`.
    Split {
        pane: String,
        dir: Dir,
        cwd: String,
        size: Option<CellSize>,
    },
    Close {
        pane: String,
        /// Also stop what the pane's terminal started.
        children: bool,
    },
    /// `pane` leaves its place and splits `target` in `dir`.
    Move {
        pane: String,
        target: String,
        dir: Dir,
    },
    /// `delta` thousandths of the border of the split facing `dir`.
    Resize {
        pane: String,
        dir: Dir,
        delta: i32,
    },
    NewTab {
        workspace: String,
        cwd: String,
        size: Option<CellSize>,
    },
    NewSpace {
        name: String,
    },
    RenameTab {
        id: String,
        name: String,
    },
    RenameSpace {
        id: String,
        name: String,
    },
}

/// What core answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reply {
    Done,
    /// `pane.close` found terminals started by this pane's terminal: ask first.
    HasChildren,
    /// A new space, empty until it gets a tab.
    Space(String),
    /// A new tab.
    Tab(String),
    /// Core refused or could not be reached.
    Failed(String),
}

/// Starts a call; the task ends with core's answer.
pub type Caller = Arc<dyn Fn(&BackgroundExecutor, Cmd) -> Task<Reply>>;

/// A caller that runs the blocking `call` on the background executor.
pub fn blocking(call: impl Fn(Cmd) -> Reply + Send + Sync + 'static) -> Caller {
    let call = Arc::new(call);
    Arc::new(move |executor, cmd| {
        let call = call.clone();
        executor.spawn(async move { call(cmd) })
    })
}

fn wire(dir: Dir) -> Wire {
    match dir {
        Dir::Row => Wire::Row,
        Dir::Column => Wire::Column,
    }
}

/// Sends `cmd` to core on its own connection; never panics.
pub fn send(socket: &Path, cmd: &Cmd) -> Reply {
    let result = Connection::open(socket).and_then(|mut conn| call(&mut conn, cmd));
    match result {
        Ok(reply) => reply,
        Err(ClientError::Core(e)) if e.code == ErrorCode::HasChildren => Reply::HasChildren,
        Err(err) => Reply::Failed(err.to_string()),
    }
}

fn call(conn: &mut Connection, cmd: &Cmd) -> Result<Reply, ClientError> {
    Ok(match cmd {
        Cmd::Split {
            pane,
            dir,
            cwd,
            size,
        } => {
            conn.call(&PaneSplit {
                pane: pane.clone(),
                dir: wire(*dir),
                cwd: Some(cwd.clone()),
                command: None,
                // A pane made here comes back with the app (docs/core-contract.md).
                restart: true,
                size: *size,
            })?;
            Reply::Done
        }
        Cmd::Close { pane, children } => {
            conn.call(&PaneClose {
                pane: pane.clone(),
                children: *children,
            })?;
            Reply::Done
        }
        Cmd::Move { pane, target, dir } => {
            conn.call(&PaneMove {
                pane: pane.clone(),
                target: target.clone(),
                dir: wire(*dir),
            })?;
            Reply::Done
        }
        Cmd::Resize { pane, dir, delta } => {
            conn.call(&PaneResize {
                pane: pane.clone(),
                dir: wire(*dir),
                delta: *delta,
            })?;
            Reply::Done
        }
        Cmd::NewTab {
            workspace,
            cwd,
            size,
        } => Reply::Tab(
            conn.call(&TabNew {
                workspace: workspace.clone(),
                name: None,
                cwd: cwd.clone(),
                command: None,
                restart: true,
                size: *size,
            })?
            .tab,
        ),
        Cmd::RenameTab { id, name } => {
            conn.call(&TabRename {
                id: id.clone(),
                name: name.clone(),
            })?;
            Reply::Done
        }
        Cmd::RenameSpace { id, name } => {
            conn.call(&WorkspaceRename {
                id: id.clone(),
                name: name.clone(),
            })?;
            Reply::Done
        }
        Cmd::NewSpace { name } => Reply::Space(
            conn.call(&WorkspaceNew {
                id: None,
                name: name.clone(),
            })?
            .id,
        ),
    })
}
