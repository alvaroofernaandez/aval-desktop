//! The sidebar: its data (`SidebarModel`) and, below, its view.

use std::collections::{BTreeSet, HashMap};

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::workspace::Tree;
use aval_desktop_protocol::link::LinkState;

use super::titlebar::{self, chip};
use crate::assets::Icon;

/// The colour role of the footer glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Muted,
    Warn,
    Fail,
}

/// What the tree cannot say about a tab; filled by #5, empty until then.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabExtra {
    pub icon: Option<Icon>,
    /// An agent waits for the user: the warn `!` and "1 te espera".
    pub waits: bool,
    /// Done of total, as "5 de 9".
    pub progress: Option<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarTab {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub active: bool,
    pub waits: bool,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarSpace {
    pub id: String,
    pub name: String,
    pub collapsed: bool,
    /// Any tab waits for the user: the warn dot.
    pub waits: bool,
    /// The tab count a collapsed space shows in place of its tabs.
    pub count: Option<String>,
    pub tabs: Vec<SidebarTab>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Footer {
    pub glyph: &'static str,
    pub tone: Tone,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarModel {
    pub spaces: Vec<SidebarSpace>,
    pub footer: Footer,
}

/// The workspace core puts a terminal in when `run` names none; never drawn.
const BG: &str = "bg";

impl SidebarModel {
    pub fn new(
        tree: &Tree,
        link: &LinkState,
        active: Option<&str>,
        collapsed: &BTreeSet<String>,
        extras: &HashMap<String, TabExtra>,
    ) -> Self {
        let spaces = tree
            .workspaces
            .iter()
            .filter(|w| w.id != BG)
            .map(|w| {
                let tabs: Vec<SidebarTab> = w
                    .tabs
                    .iter()
                    .map(|tab| {
                        let e = extras.get(&tab.id).cloned().unwrap_or_default();
                        SidebarTab {
                            id: tab.id.clone(),
                            name: tab.name.clone(),
                            icon: e.icon.unwrap_or(Icon::SquareTerminal),
                            active: active == Some(tab.id.as_str()),
                            waits: e.waits,
                            detail: detail(&e, tab.panes.len()),
                        }
                    })
                    .collect();
                let collapsed = collapsed.contains(&w.id);
                SidebarSpace {
                    id: w.id.clone(),
                    name: w.name.clone(),
                    collapsed,
                    waits: tabs.iter().any(|t| t.waits),
                    count: collapsed.then(|| match tabs.len() {
                        1 => t("sidebar.tab"),
                        n => t_with("sidebar.tabs", &[("n", &n.to_string())]),
                    }),
                    tabs: if collapsed { Vec::new() } else { tabs },
                }
            })
            .collect();
        SidebarModel {
            spaces,
            footer: footer(link),
        }
    }
}

/// The right-hand text of a tab row. A single pane says nothing, as the board's.
fn detail(e: &TabExtra, panes: usize) -> Option<String> {
    if e.waits {
        Some(t("sidebar.waits"))
    } else if let Some((a, b)) = e.progress {
        Some(t_with(
            "sidebar.progress",
            &[("a", &a.to_string()), ("b", &b.to_string())],
        ))
    } else if panes > 1 {
        Some(t_with("sidebar.panes", &[("n", &panes.to_string())]))
    } else {
        None
    }
}

fn footer(link: &LinkState) -> Footer {
    match chip(link) {
        None => Footer {
            glyph: "√",
            tone: Tone::Ok,
            text: t("sidebar.connected"),
        },
        Some((glyph, tone, text)) => Footer {
            glyph,
            tone: match tone {
                titlebar::Tone::Muted => Tone::Muted,
                titlebar::Tone::Warn => Tone::Warn,
                titlebar::Tone::Fail => Tone::Fail,
            },
            text,
        },
    }
}
