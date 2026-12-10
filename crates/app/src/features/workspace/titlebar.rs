//! The title bar: its data (`TitleBarModel`) and, below, its view.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_protocol::link::LinkState;

use crate::assets::Icon;

/// The colour role of a chip's glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Warn,
    Fail,
}

/// The core chip: glyph, its tone and the text beside it.
pub type Chip = (&'static str, Tone, String);

/// The chip the TitleBar board draws when the link is not Ready.
pub fn chip(link: &LinkState) -> Option<Chip> {
    match link {
        LinkState::Ready => None,
        LinkState::Connecting => Some(("…", Tone::Muted, t("core.state.connecting"))),
        LinkState::Reconnecting { retry_in } => Some((
            "!",
            Tone::Warn,
            t_with(
                "core.state.reconnecting",
                &[("seconds", &retry_in.as_secs().to_string())],
            ),
        )),
        LinkState::Mismatch => Some(("×", Tone::Fail, t("core.state.mismatch.chip"))),
        LinkState::Unresponsive => Some(("×", Tone::Fail, t("core.state.unreachable"))),
    }
}

/// The space button: its name and the warn dot of an agent waiting.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    pub name: String,
    pub needs_you: bool,
}

/// One tab: its title, its icon and the warn `!` of an agent waiting.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub title: String,
    pub icon: Icon,
    pub needs_you: bool,
}

/// Everything the title bar draws.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBarModel {
    pub space: Space,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub chip: Option<Chip>,
    /// Unread notices (#36); the badge is hidden at 0.
    pub bell: u32,
    /// Decisions waiting (#10); the pill is hidden at 0.
    pub decisions: u32,
}

impl TitleBarModel {
    pub fn new(link: &LinkState, space: Space, tabs: Vec<Tab>, active: usize) -> Self {
        TitleBarModel {
            space,
            tabs,
            active,
            chip: chip(link),
            bell: 0,
            decisions: 0,
        }
    }
}
