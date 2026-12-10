//! Which terminal views the window keeps, opens and drops, and which pane
//! box is focused: pure, so GPUI is not needed to test them.

use aval_desktop_protocol::link::LinkState;

use super::frame::FrameModel;

/// What to do to the open terminal views when the tree changes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub open: Vec<String>,
    pub drop: Vec<String>,
}

/// The terminals the boxes of `model` show, in column order.
pub fn wanted(model: &FrameModel) -> Vec<String> {
    model
        .columns
        .iter()
        .flat_map(|c| &c.panes)
        .map(|p| p.terminal.clone())
        .collect()
}

/// Focuses the box of pane `id` and no other; false, and nothing changes,
/// when no box has that pane.
pub fn focus(model: &mut FrameModel, id: &str) -> bool {
    let mut boxes = model.columns.iter_mut().flat_map(|c| &mut c.panes);
    if !boxes.any(|p| p.id == id) {
        return false;
    }
    for p in model.columns.iter_mut().flat_map(|c| &mut c.panes) {
        p.focused = p.id == id;
    }
    true
}

/// `have` is the terminals with a view, `want` the ones the boxes name.
pub fn plan(have: &[String], want: &[String]) -> Plan {
    let mut open: Vec<String> = Vec::new();
    for id in want {
        if !have.contains(id) && !open.contains(id) {
            open.push(id.clone());
        }
    }
    let drop = have
        .iter()
        .filter(|id| !want.contains(id))
        .cloned()
        .collect();
    Plan { open, drop }
}

/// True when the open views must be dropped and opened again.
pub fn reopen(before: &LinkState, now: &LinkState) -> bool {
    *before != LinkState::Ready && *now == LinkState::Ready
}
