//! The link to core: the tree from the startup snapshot, kept by `model.changed`.

use aval_desktop_core::agents::Roster;
use aval_desktop_core::workspace::{Seq, Step, Tree};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::link::{LinkState, Session, SocketCore, establish};
use aval_desktop_protocol::types::ModelSnapshot;

use super::convert;
use crate::features::agents::link::{Tracker, usage_total};

/// Sends the tree after the snapshot and after each change; returns when core
/// closes the event stream. From a core with G1 the tree is `model`'s and the
/// `seq` gate keeps it exact; before G1 it is built from `ls`.
pub fn follow(session: Session, send: impl FnMut(Tree)) {
    follow_with(session, None, send, |_| {});
}

/// `follow`, and the agents list too: `total` is core's `usage` sum, and
/// `send_agents` gets the roster after the snapshot and after each change.
pub fn follow_with(
    mut session: Session,
    total: Option<f64>,
    mut send: impl FnMut(Tree),
    mut send_agents: impl FnMut(Roster),
) {
    let mut agents = Tracker::new(&session.snapshot.agents);
    agents.roster.set_total(total);
    send_agents(agents.roster.clone());
    let model = session
        .model
        .as_ref()
        .and_then(|m| convert::tree(m).map(|tree| (Seq::at(m.seq), tree)));
    let (mut seq, mut tree) = model.unwrap_or_else(|| {
        let ls: Vec<_> = session
            .snapshot
            .terminals
            .iter()
            .map(convert::listed)
            .collect();
        (Seq::at(0), Tree::from_ls(&ls))
    });
    send(tree.clone());
    for event in session.events {
        if agents.on(&event) {
            send_agents(agents.roster.clone());
        }
        let Event::ModelChanged { change } = event else {
            continue;
        };
        let change = convert::change(&change);
        let step = if tree.model {
            seq.step(change.seq)
        } else {
            Step::Apply
        };
        let refetch = match step {
            Step::Skip => continue,
            Step::Refetch => true,
            Step::Apply => {
                tree.apply(&change);
                tree.model && Tree::needs_model(&change)
            }
        };
        if refetch {
            // A lost call ends the follow; the link thread reconnects.
            let Ok(model) = session.requests.call(&ModelSnapshot {}) else {
                return;
            };
            let Some(fresh) = convert::tree(&model) else {
                tree.stale = true;
                send(tree.clone());
                continue;
            };
            (seq, tree) = (Seq::at(model.seq), fresh);
        }
        send(tree.clone());
    }
}

/// The link thread: connect (starting core when absent), follow, and again
/// after a loss. Returns when core refuses for good (mismatch, foreign socket).
pub fn run(mut core: SocketCore, send: impl Fn(Update)) {
    while let Ok(mut session) = establish(&mut core, |state| send(Update::Link(state.clone()))) {
        let total = usage_total(&mut session.requests).unwrap_or_else(|err| {
            tracing::warn!("usage not read: {err}");
            None
        });
        follow_with(
            session,
            total,
            |tree| send(Update::Tree(tree)),
            |roster| send(Update::Agents(roster)),
        );
    }
}

/// What the link thread tells the UI.
#[derive(Debug)]
pub enum Update {
    Link(LinkState),
    Tree(Tree),
    Agents(Roster),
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
        // The roster changes on every agent event: logging it would flood desktop.log.
        Update::Agents(_) => {}
    }
}

/// The UI's copy of core:the link state and the last tree.
#[derive(Clone, Debug)]
pub struct Workspace {
    pub link: LinkState,
    pub tree: Tree,
    pub agents: Roster,
}

impl Default for Workspace {
    fn default() -> Self {
        Workspace {
            link: LinkState::Connecting,
            tree: Tree::default(),
            agents: Roster::default(),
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
            Update::Agents(roster) => self.agents = roster,
        }
    }
}
