//! The Workspace and CoreStates boards' sample, and the parts of them the
//! window can be compared on while panes are empty boxes.

use aval_desktop::features::workspace::frame::FrameModel;
use aval_desktop::features::workspace::link::Workspace;
use aval_desktop_protocol::link::LinkState;

use super::visual::Crop;
use super::{sidebar, titlebar};

/// The board's window: the sample spaces, `main` shown with its three panes,
/// the title bar and sidebar marks of the board, and `focused` (a pane id).
pub fn model(link: &LinkState, focused: Option<&str>) -> FrameModel {
    let ws = Workspace {
        link: link.clone(),
        tree: sidebar::tree(),
        ..Workspace::default()
    };
    let mut model = FrameModel::new(&ws, Some("main"), focused);
    model.titlebar = titlebar::model(link);
    model.sidebar = sidebar::sample_with("main", link);
    model
}

/// The title bar.
pub const TITLE: Crop = (0, 0, 1280, 36);

/// The sidebar.
pub const SIDEBAR: Crop = (6, 42, 260, 772);

/// The banner card CoreStates draws at (284, 54).
pub const BANNER: Crop = (284, 54, 978, 62);

/// The top edge of the three panes (their border, corners and focus), and
/// with `bottoms` their bottom edge: the terminal text inside a pane is PR 4's,
/// and CoreStates' "other states" card covers the bottom of the left pane.
pub fn edges(bottoms: bool) -> Vec<Crop> {
    let mut edges = vec![(272, 42, 556, 10), (834, 42, 440, 10), (834, 431, 440, 10)];
    if bottoms {
        edges.extend([
            (272, 804, 556, 10),
            (834, 415, 440, 10),
            (834, 804, 440, 10),
        ]);
    }
    edges
}
