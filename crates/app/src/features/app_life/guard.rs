//! What the window needs to guard quitting and closing a working pane: where
//! it learns what runs, how it stops a terminal, and which dialog is open.

use std::path::PathBuf;

use aval_desktop_core::app_life::{Closed, Reopen};

use super::calls::{self, Running};

/// What runs now; none when core cannot be asked (nothing to protect).
pub type Probe = Box<dyn Fn() -> Option<Running>>;
/// Stops these terminals and the helpers they started.
pub type Stopper = Box<dyn Fn(&[String])>;
/// Brings a closed pane back; core opens the terminal.
pub type Runner = Box<dyn Fn(&Reopen)>;
/// Stops one agent; `Err` carries core's error code.
pub type Killer = Box<dyn Fn(&str) -> Result<(), String>>;
/// Whether a folder exists on this machine.
pub type Exists = Box<dyn Fn(&str) -> bool>;

/// The dialog the guard has open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pending {
    Quit,
    /// Restarting to finish an update.
    Restart,
    ClosePane {
        terminals: Vec<String>,
    },
    /// The "folder not found" card of a pane that was being reopened.
    Folder {
        closed: Closed,
    },
}

/// What a dialog button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// The user confirmed: the app quits.
    Quit,
    /// The terminals were stopped; the dialog is closed.
    Stopped,
    /// The user confirmed a restart: the app starts again.
    Restart,
    /// A closed pane came back.
    Reopened,
    /// Not a button of the guard.
    Nothing,
}

#[derive(Default)]
pub struct Guard {
    pub probe: Option<Probe>,
    pub stopper: Option<Stopper>,
    pub runner: Option<Runner>,
    pub killer: Option<Killer>,
    pub exists: Option<Exists>,
    pub pending: Option<Pending>,
}

impl Guard {
    /// The guard of the window that talks to core over `socket`.
    pub fn over(socket: PathBuf) -> Self {
        let on = socket.clone();
        let reopen = socket.clone();
        let kill = socket.clone();
        Guard {
            probe: Some(Box::new(move || match calls::running(&on) {
                Ok(running) => Some(running),
                Err(err) => {
                    tracing::warn!("what runs was not read: {err}");
                    None
                }
            })),
            stopper: Some(Box::new(move |ids| {
                if let Err(err) = calls::stop(&socket, ids) {
                    tracing::warn!("terminals not stopped: {err}");
                }
            })),
            runner: Some(Box::new(move |plan| {
                if let Err(err) = calls::reopen(&reopen, plan) {
                    tracing::warn!("pane not reopened: {err}");
                }
            })),
            killer: Some(Box::new(move |id| calls::kill_one(&kill, id))),
            exists: Some(Box::new(|path| std::path::Path::new(path).is_dir())),
            pending: None,
        }
    }

    /// True when `path` is a folder; with no check wired, it is.
    pub fn folder_exists(&self, path: &str) -> bool {
        self.exists.as_ref().is_none_or(|exists| exists(path))
    }

    pub fn running(&self) -> Option<Running> {
        self.probe.as_ref().and_then(|probe| probe())
    }
}
