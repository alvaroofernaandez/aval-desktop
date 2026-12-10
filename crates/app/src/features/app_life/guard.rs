//! What the window needs to guard quitting and closing a working pane: where
//! it learns what runs, how it stops a terminal, and which dialog is open.

use std::path::PathBuf;

use super::calls::{self, Running};

/// What runs now; none when core cannot be asked (nothing to protect).
pub type Probe = Box<dyn Fn() -> Option<Running>>;
/// Stops these terminals and the helpers they started.
pub type Stopper = Box<dyn Fn(&[String])>;

/// The dialog the guard has open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pending {
    Quit,
    ClosePane { terminals: Vec<String> },
}

/// What a dialog button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    /// The user confirmed: the app quits.
    Quit,
    /// The terminals were stopped; the dialog is closed.
    Stopped,
    /// Not a button of the guard.
    Nothing,
}

#[derive(Default)]
pub struct Guard {
    pub probe: Option<Probe>,
    pub stopper: Option<Stopper>,
    pub pending: Option<Pending>,
}

impl Guard {
    /// The guard of the window that talks to core over `socket`.
    pub fn over(socket: PathBuf) -> Self {
        let on = socket.clone();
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
            pending: None,
        }
    }

    pub fn running(&self) -> Option<Running> {
        self.probe.as_ref().and_then(|probe| probe())
    }
}
