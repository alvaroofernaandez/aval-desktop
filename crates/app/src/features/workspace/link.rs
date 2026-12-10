//! The link to core: the tree from the startup snapshot, kept by `model.changed`.

use aval_desktop_core::workspace::Tree;
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::link::Session;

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
