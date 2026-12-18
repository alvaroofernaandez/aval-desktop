//! The link to core: the tree from the startup snapshot, kept by `model.changed`.

use aval_desktop_core::agents::Roster;
use aval_desktop_core::hub::serves;
use aval_desktop_core::workspace::{Seq, Step, Tree};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::link::{LinkState, Session, SocketCore, establish};
use aval_desktop_protocol::runs::{RunInfo, RunsLs};
use aval_desktop_protocol::types::{ModelSnapshot, UiListed, UiLs};

use super::convert;
use crate::features::agents::link::{Tracker, usage_total};

/// Sends the tree after the snapshot and after each change; returns when core
/// closes the event stream. From a core with G1 the tree is `model`'s and the
/// `seq` gate keeps it exact; before G1 it is built from `ls`.
pub fn follow(session: Session, send: impl FnMut(Tree)) {
    follow_with(session, None, send, |_| {}, |_| {}, |_, _| {});
}

/// `follow`, and the agents list too: `total` is core's `usage` sum,
/// `send_agents` gets the roster after the snapshot and after each change, and
/// `send_panel` each panel an agent shows.
pub fn follow_with(
    mut session: Session,
    total: Option<f64>,
    mut send: impl FnMut(Tree),
    mut send_agents: impl FnMut(Roster),
    mut send_panel: impl FnMut(UiListed),
    mut send_run: impl FnMut(RunInfo, bool),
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
        if let Event::UiShown { ui } = &event {
            send_panel(UiListed {
                id: ui.id.clone(),
                kind: ui.kind.clone(),
                rev: ui.rev,
                payload: ui.payload.clone(),
                answered: false,
            });
            continue;
        }
        if let Event::RunChanged { run, removed } = event {
            send_run(run, removed);
            continue;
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

/// The run store through `runs.ls`; `None` when core does not serve it, and the
/// plan view keeps reading run files. Call it after `subscribe`: `run.changed`
/// is not replayed.
pub fn runs_snapshot(conn: &mut Connection) -> Option<Vec<RunInfo>> {
    if !serves(&conn.hello().methods, "runs.ls") {
        return None;
    }
    match conn.call(&RunsLs {}) {
        Ok(runs) => Some(runs),
        Err(err) => {
            tracing::warn!("runs not listed: {err}");
            None
        }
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
        // `ui.shown` is not replayed: what was shown while away comes from `ui.ls`.
        match session.requests.call(&UiLs {}) {
            Ok(listed) => listed.into_iter().for_each(|ui| send(Update::Panel(ui))),
            Err(err) => tracing::warn!("panels not listed: {err}"),
        }
        if let Some(runs) = runs_snapshot(&mut session.requests) {
            send(Update::Runs(runs));
        }
        follow_with(
            session,
            total,
            |tree| send(Update::Tree(tree)),
            |roster| send(Update::Agents(roster)),
            |ui| send(Update::Panel(ui)),
            |run, removed| send(Update::RunChanged { run, removed }),
        );
    }
}

/// What the link thread tells the UI.
#[derive(Debug)]
pub enum Update {
    Link(LinkState),
    Tree(Tree),
    Agents(Roster),
    /// A panel an agent shows; the window keeps it with the person's draft.
    Panel(UiListed),
    /// `runs.ls`, after each (re)connect; none from a core without it.
    Runs(Vec<RunInfo>),
    /// A `run.changed`; `run` is the last record when `removed`.
    RunChanged {
        run: RunInfo,
        removed: bool,
    },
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
        Update::Runs(runs) => tracing::info!("core runs {}", runs.len()),
        Update::RunChanged { run, removed } => {
            tracing::info!(
                "core run {} state={:?} removed={removed}",
                run.id,
                run.state
            )
        }
        Update::Panel(ui) => tracing::info!("core panel {} kind={} rev={}", ui.id, ui.kind, ui.rev),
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
            // Routed to the window by `window::follow`; nothing to keep here.
            Update::Panel(_) | Update::Runs(_) | Update::RunChanged { .. } => {}
        }
    }
}
