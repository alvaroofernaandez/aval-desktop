//! Which terminal views the window keeps, opens and drops, and which pane
//! box is focused: pure, so GPUI is not needed to test them.

/// What to do to the open terminal views when the tree changes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub open: Vec<String>,
    pub drop: Vec<String>,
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
