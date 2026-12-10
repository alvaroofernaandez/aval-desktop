//! The scenes of the TitleBar board.

use std::time::Duration;

use aval_desktop::assets::Icon;
use aval_desktop::features::workspace::titlebar::{Space, Tab, TitleBarModel};
use aval_desktop_protocol::link::LinkState;

/// The board's `core` prop values and the link state each stands for.
pub fn links() -> [(&'static str, LinkState); 4] {
    [
        ("ok", LinkState::Ready),
        ("connecting", LinkState::Connecting),
        (
            "reconnecting",
            LinkState::Reconnecting {
                retry_in: Duration::from_secs(4),
            },
        ),
        ("mismatch", LinkState::Mismatch),
    ]
}

/// The board's sample: space aval with a waiting agent, three tabs, the
/// first active, bell 3 and no decisions.
pub fn model(link: &LinkState) -> TitleBarModel {
    let tab = |title: &str, icon, needs_you| Tab {
        title: title.to_string(),
        icon,
        needs_you,
    };
    let space = Space {
        name: "aval".to_string(),
        needs_you: true,
    };
    let tabs = vec![
        tab("main", Icon::SquareTerminal, false),
        tab("agentes", Icon::Bot, true),
        tab("revisión", Icon::FilePlus, false),
    ];
    let mut model = TitleBarModel::new(link, space, tabs, 0);
    model.bell = 3;
    model
}
