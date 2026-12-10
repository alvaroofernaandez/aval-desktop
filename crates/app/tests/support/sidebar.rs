//! The Sidebar board's sample: what its `active` values draw.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use aval_desktop::assets::Icon;
use aval_desktop::features::workspace::sidebar::{SidebarModel, TabExtra};
use aval_desktop_core::workspace::{Node, Space, State, Tab, Terminal, Tree};
use aval_desktop_protocol::link::LinkState;

/// Board `active` value and the tab it marks.
pub const ACTIVE: [(&str, &str); 5] = [
    ("main", "main"),
    ("agents", "agentes"),
    ("review", "revisión"),
    ("spike", "spike"),
    ("docs", "decks"),
];

fn tab(name: &str, panes: usize) -> Tab {
    let terminal = |n: usize| Terminal {
        id: format!("{name}.t{n}"),
        cwd: "/".into(),
        command: vec!["zsh".into()],
        state: State::Alive,
        exit_code: 0,
        parent_id: None,
    };
    Tab {
        id: name.into(),
        name: name.into(),
        layout: Node::Pane {
            pane: format!("{name}.p0"),
        },
        panes: BTreeMap::from_iter((0..panes).map(|n| (format!("{name}.p{n}"), terminal(n)))),
    }
}

fn space(name: &str, tabs: Vec<Tab>) -> Space {
    Space {
        id: name.into(),
        name: name.into(),
        tabs,
    }
}

/// The board's spaces and tabs; `main` holds the three panes the Workspace board draws.
pub fn tree() -> Tree {
    Tree {
        workspaces: vec![
            space(
                "aval",
                vec![tab("main", 3), tab("agentes", 1), tab("revisión", 1)],
            ),
            space("aval-desktop", vec![tab("spike", 1), tab("decks", 1)]),
            space("site", vec![tab("dev", 1), tab("build", 1)]),
            space("dotfiles", vec![tab("nvim", 1)]),
        ],
        stale: false,
        model: false,
    }
}

/// The board's spaces, tabs and marks, `active` tab marked.
pub fn sample(active: &str) -> SidebarModel {
    sample_with(active, &LinkState::Ready)
}

/// `sample` with the footer of `link`.
pub fn sample_with(active: &str, link: &LinkState) -> SidebarModel {
    let tree = tree();
    let extras = HashMap::from([
        (
            "agentes".to_string(),
            TabExtra {
                icon: Some(Icon::Bot),
                waits: true,
                progress: None,
            },
        ),
        (
            "revisión".to_string(),
            TabExtra {
                icon: Some(Icon::FilePlus),
                waits: false,
                progress: Some((5, 9)),
            },
        ),
        (
            "decks".to_string(),
            TabExtra {
                icon: Some(Icon::Presentation),
                ..TabExtra::default()
            },
        ),
    ]);
    let collapsed = BTreeSet::from(["site".to_string(), "dotfiles".to_string()]);
    SidebarModel::new(&tree, link, Some(active), &collapsed, &extras)
}
