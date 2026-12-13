//! What the window needs to guard quitting and closing a working pane: where
//! it learns what runs, how it stops a terminal, and which dialog is open.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aval_desktop_core::app_life::{Closed, PROBE_SECS, Reopen};
use aval_desktop_core::decisions::Choice;
use gpui::{BackgroundExecutor, Task};

use super::calls::{self, Running};
use crate::features::decisions::send;
use crate::features::workspace::commands::{self, Caller};

/// Starts asking core what runs; none in the answer when core cannot be
/// reached (nothing to protect). The task may never finish: the caller times it out.
pub type Probe = Box<dyn Fn(&BackgroundExecutor) -> Task<Option<Running>>>;

/// What the window learned about core before it decided.
#[derive(Debug)]
pub enum Found {
    /// Core answered.
    Known(Running),
    /// Core is not there: nothing runs, nothing to protect.
    Unreachable,
    /// Core did not answer in time: what runs is not known.
    Unknown,
}

/// A probe that runs the blocking `ask` on the background executor.
pub fn blocking(ask: impl Fn() -> Option<Running> + Send + Sync + 'static) -> Probe {
    let ask = Arc::new(ask);
    Box::new(move |executor| {
        let ask = ask.clone();
        executor.spawn(async move { ask() })
    })
}
/// Sends the answer `choice` to the agent in a terminal, off the UI thread;
/// `Err` is core's error code, or `peer` when core could not be reached.
pub type Answerer = Box<dyn Fn(&BackgroundExecutor, &str, Choice) -> Task<Result<(), String>>>;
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
    /// `pane.close` found helpers under the pane's terminal: stopping them
    /// is the retry with `children`.
    /// Closing a tab with a working agent in it: stopping is closing each pane.
    CloseTab {
        panes: Vec<String>,
    },
    /// The "folder not found" card of an agent tab that was opened.
    TabFolder {
        tab: String,
        workspace: String,
        panes: Vec<String>,
    },
    ClosePaneTree {
        pane: String,
        terminal: String,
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

pub struct Guard {
    pub probe: Option<Probe>,
    pub stopper: Option<Stopper>,
    pub runner: Option<Runner>,
    pub killer: Option<Killer>,
    /// Answers a permission through `send`.
    pub answerer: Option<Answerer>,
    pub exists: Option<Exists>,
    /// The calls that change core's model (G1).
    pub caller: Option<Caller>,
    pub pending: Option<Pending>,
    /// What each pane being closed leaves to reopen, until core answers.
    pub closing: HashMap<String, Closed>,
    /// The notice about a terminal that opened in another folder, and which one.
    /// Tabs whose missing folder was already asked about.
    pub carded: HashSet<String>,
    pub folder_notice: Option<(u64, String)>,
    /// How long to wait for the probe.
    pub timeout: Duration,
    /// A probe is running: another ask is ignored until it ends.
    pub probing: bool,
}

impl Default for Guard {
    fn default() -> Self {
        Guard {
            probe: None,
            stopper: None,
            runner: None,
            killer: None,
            answerer: None,
            exists: None,
            caller: None,
            pending: None,
            closing: HashMap::new(),
            carded: HashSet::new(),
            folder_notice: None,
            timeout: Duration::from_secs(PROBE_SECS),
            probing: false,
        }
    }
}

impl Guard {
    /// The guard of the window that talks to core over `socket`.
    pub fn over(socket: PathBuf) -> Self {
        let on = socket.clone();
        let reopen = socket.clone();
        let model = socket.clone();
        let kill = socket.clone();
        let answer = socket.clone();
        Guard {
            probe: Some(blocking(move || match calls::running(&on) {
                Ok(running) => Some(running),
                Err(err) => {
                    tracing::warn!("what runs was not read: {err}");
                    None
                }
            })),
            // Core may hang: the UI never waits for a call of these two.
            stopper: Some(Box::new(move |ids| {
                let (socket, ids) = (socket.clone(), ids.to_vec());
                std::thread::spawn(move || {
                    if let Err(err) = calls::stop(&socket, &ids) {
                        tracing::warn!("terminals not stopped: {err}");
                    }
                });
            })),
            runner: Some(Box::new(move |plan| {
                let (socket, plan) = (reopen.clone(), plan.clone());
                std::thread::spawn(move || {
                    if let Err(err) = calls::reopen(&socket, &plan) {
                        tracing::warn!("pane not reopened: {err}");
                    }
                });
            })),
            killer: Some(Box::new(move |id| calls::kill_one(&kill, id))),
            answerer: Some(send::over(answer)),
            exists: Some(Box::new(|path| std::path::Path::new(path).is_dir())),
            caller: Some(commands::blocking(move |cmd| commands::send(&model, &cmd))),
            ..Guard::default()
        }
    }

    /// True when `path` is a folder; with no check wired, it is.
    pub fn folder_exists(&self, path: &str) -> bool {
        self.exists.as_ref().is_none_or(|exists| exists(path))
    }
}
