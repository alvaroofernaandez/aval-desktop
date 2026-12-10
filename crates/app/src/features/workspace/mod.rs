//! Core's workspace in the app: the link that keeps the tree (#4).

pub mod convert;

pub mod frame;

pub mod link;

pub mod sidebar;

pub mod titlebar;

use std::path::PathBuf;

use aval_desktop_protocol::link::SocketCore;
use aval_desktop_protocol::path::socket_path;

use crate::features::settings::store::{Store, config_path};

/// Starts the link on its own thread; the window (#4 PR 3) will draw its
/// updates, for now they are logged.
pub fn start() {
    let var = |k: &str| std::env::var(k).ok();
    let Some(socket) = socket_path(var) else {
        tracing::warn!("no socket path: no XDG_RUNTIME_DIR, XDG_STATE_HOME or HOME");
        return;
    };
    let aval_path = config_path(var)
        .and_then(|path| Store::open(&path).ok())
        .map(|store| store.settings().core.aval_path.clone())
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    let core = SocketCore {
        socket,
        aval_path,
        repos: Vec::new(),
        focused: true,
    };
    std::thread::spawn(move || {
        link::run(core, |update| match update {
            link::Update::Link(state) => tracing::info!(?state, "core link"),
            link::Update::Tree(tree) => tracing::info!(
                spaces = tree.workspaces.len(),
                stale = tree.stale,
                "core tree"
            ),
        })
    });
}
