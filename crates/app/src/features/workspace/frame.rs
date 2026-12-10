//! The window frame: which panes the body holds, which one is focused and
//! the core-state banner (`FrameModel`).

use std::collections::{BTreeSet, HashMap};

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::workspace::Terminal;
use aval_desktop_protocol::link::LinkState;

use super::link::Workspace;
use super::sidebar::SidebarModel;
use super::titlebar::{self, TitleBarModel, Tone};
use crate::assets::Icon;

/// The workspace core puts a terminal in when `run` names none; never drawn.
const BG: &str = "bg";

/// The board's left pane and right column, in px of its 1002 px pane area.
const LEFT: u32 = 556;
const RIGHT: u32 = 440;

/// A pane's box: terminals draw inside it (PR 4); until then it is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneBox {
    pub id: String,
    /// What a screen reader calls it.
    pub label: String,
    pub focused: bool,
}

/// A column of panes; columns share the width by `weight`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub weight: u32,
    pub panes: Vec<PaneBox>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Details,
    RetryNow,
    CopyCommand,
    Update,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub act: Act,
    pub label: String,
}

/// The card over the pane area while core is not Ready.
#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub glyph: &'static str,
    pub tone: Tone,
    pub title: String,
    pub hint: String,
    pub secondary: Option<Button>,
    pub primary: Button,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameModel {
    pub titlebar: TitleBarModel,
    pub sidebar: SidebarModel,
    pub columns: Vec<Column>,
    pub banner: Option<Banner>,
}

fn button(act: Act, key: &str) -> Button {
    Button { act, label: t(key) }
}

/// The card CoreStates draws for `link`; none when core is Ready.
pub fn banner(link: &LinkState) -> Option<Banner> {
    let details = || button(Act::Details, "core.state.details");
    Some(match link {
        LinkState::Ready => return None,
        LinkState::Connecting => Banner {
            glyph: "…",
            tone: Tone::Muted,
            title: t("core.state.starting"),
            hint: t("core.state.starting.hint"),
            secondary: None,
            primary: details(),
        },
        LinkState::Reconnecting { retry_in } => Banner {
            glyph: "!",
            tone: Tone::Warn,
            title: t("core.state.unreachable"),
            hint: t_with(
                "core.state.unreachable.hint",
                &[("seconds", &retry_in.as_secs().to_string())],
            ),
            secondary: Some(details()),
            primary: button(Act::RetryNow, "core.state.retry_now"),
        },
        LinkState::Mismatch => Banner {
            glyph: "×",
            tone: Tone::Fail,
            title: t("core.state.mismatch.title"),
            hint: t("core.state.mismatch.hint"),
            secondary: Some(button(Act::CopyCommand, "core.state.copy_command")),
            primary: button(Act::Update, "core.state.update"),
        },
        LinkState::Unresponsive => Banner {
            glyph: "×",
            tone: Tone::Fail,
            title: t("core.state.unreachable"),
            hint: t("core.state.unreachable.static"),
            secondary: None,
            primary: details(),
        },
    })
}

/// The board's layout: one pane fills the area; more put the first on the
/// left and the rest stacked in a column on the right.
pub fn columns(panes: &[PaneBox]) -> Vec<Column> {
    match panes {
        [] => Vec::new(),
        [only] => vec![Column {
            weight: 1,
            panes: vec![only.clone()],
        }],
        [first, rest @ ..] => vec![
            Column {
                weight: LEFT,
                panes: vec![first.clone()],
            },
            Column {
                weight: RIGHT,
                panes: rest.to_vec(),
            },
        ],
    }
}

impl FrameModel {
    /// The frame of `ws`: `active` names the tab shown (the first one of the
    /// first space when none), `focused` the focused pane (the first one).
    pub fn new(ws: &Workspace, active: Option<&str>, focused: Option<&str>) -> Self {
        let spaces = || ws.tree.workspaces.iter().filter(|w| w.id != BG);
        let found = active.and_then(|id| {
            spaces().find_map(|s| s.tabs.iter().position(|t| t.id == id).map(|i| (s, i)))
        });
        let (space, index) = found
            .or_else(|| spaces().find(|s| !s.tabs.is_empty()).map(|s| (s, 0)))
            .map_or((None, 0), |(s, i)| (Some(s), i));
        let tabs = space.map_or(&[][..], |s| &s.tabs[..]);
        let tab = tabs.get(index);
        let titlebar = TitleBarModel::new(
            &ws.link,
            titlebar::Space {
                name: space.map(|s| s.name.clone()).unwrap_or_default(),
                needs_you: false,
            },
            tabs.iter()
                .map(|t| titlebar::Tab {
                    title: t.name.clone(),
                    icon: Icon::SquareTerminal,
                    needs_you: false,
                })
                .collect(),
            index,
        );
        let mut panes: Vec<PaneBox> = tab
            .map(|t| {
                t.panes
                    .iter()
                    .map(|(id, terminal)| PaneBox {
                        id: id.clone(),
                        label: t_with("frame.pane", &[("name", &program(terminal))]),
                        focused: false,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let at = panes
            .iter()
            .position(|p| Some(p.id.as_str()) == focused)
            .unwrap_or(0);
        if let Some(p) = panes.get_mut(at) {
            p.focused = true;
        }
        FrameModel {
            titlebar,
            sidebar: SidebarModel::new(
                &ws.tree,
                &ws.link,
                tab.map(|t| t.id.as_str()),
                &BTreeSet::new(),
                &HashMap::new(),
            ),
            columns: columns(&panes),
            banner: banner(&ws.link),
        }
    }
}

/// The program a terminal runs, as the board names its panes.
fn program(terminal: &Terminal) -> String {
    let program = terminal.command.first().map_or("", String::as_str);
    program.rsplit('/').next().unwrap_or(program).to_string()
}
