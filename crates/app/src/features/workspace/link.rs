//! The link to core: the tree from the startup snapshot, kept by `model.changed`.

use aval_desktop_core::workspace::Tree;
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::link::{LinkState, Session, SocketCore, establish};

use super::convert;

/// Sends the tree after the snapshot and after each change; returns when core
/// closes the event stream.
pub fn follow(session: Session, mut send: impl FnMut(Tree)) {
    let ls: Vec<_> = session
        .snapshot
        .terminals
        .iter()
        .map(convert::listed)
        .collect();
    let mut tree = Tree::from_ls(&ls);
    send(tree.clone());
    for event in session.events {
        if let Event::ModelChanged { change } = event {
            tree.apply(&convert::change(&change));
            send(tree.clone());
        }
    }
}

/// The link thread: connect (starting core when absent), follow, and again
/// after a loss. Returns when core refuses for good (mismatch, foreign socket).
pub fn run(mut core: SocketCore, send: impl Fn(Update)) {
    while let Ok(session) = establish(&mut core, |state| send(Update::Link(state.clone()))) {
        follow(session, |tree| send(Update::Tree(tree)));
    }
}

/// What the link thread tells the UI.
#[derive(Debug)]
pub enum Update {
    Link(LinkState),
    Tree(Tree),
}

/// The `desktop.log` lines for an update: each link state, and each tree as counts.
pub fn log(update: &Update) {
    match update {
        Update::Link(state) => tracing::info!("core link {state:?}"),
        Update::Tree(tree) => {
            let terminals: usize = tree
                .workspaces
                .iter()
                .flat_map(|w| &w.tabs)
                .map(|t| t.panes.len())
                .sum();
            tracing::info!(
                "core tree spaces={} terminals={terminals} stale={}",
                tree.workspaces.len(),
                tree.stale
            );
        }
    }
}

/// The UI's copy of core:the link state and the last tree.
#[derive(Clone, Debug)]
pub struct Workspace {
    pub link: LinkState,
    pub tree: Tree,
}

impl Default for Workspace {
    fn default() -> Self {
        Workspace {
            link: LinkState::Connecting,
            tree: Tree::default(),
        }
    }
}

impl Workspace {
    /// Any state but Ready means core may have changed unseen; only a new
    /// tree, built from `ls`, clears the mark.
    pub fn on(&mut self, update: Update) {
        match update {
            Update::Link(link) => {
                if link != LinkState::Ready {
                    self.tree.stale = true;
                }
                self.link = link;
            }
            Update::Tree(tree) => self.tree = tree,
        }
    }
}
