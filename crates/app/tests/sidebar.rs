use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use aval_desktop::assets::Icon;
use aval_desktop::features::workspace::sidebar::{SidebarModel, TabExtra, Tone};
use aval_desktop_core::workspace::{Node, Space, State, Tab, Terminal, Tree};
use aval_desktop_protocol::link::LinkState;

fn tab(id: &str, name: &str, panes: usize) -> Tab {
    let terminal = |n: usize| Terminal {
        id: format!("{id}.t{n}"),
        cwd: "/".into(),
        command: vec!["zsh".into()],
        state: State::Alive,
        exit_code: 0,
        parent_id: None,
    };
    Tab {
        id: id.into(),
        name: name.into(),
        layout: Node::Pane {
            pane: format!("{id}.p0"),
        },
        panes: BTreeMap::from_iter((0..panes).map(|n| (format!("{id}.p{n}"), terminal(n)))),
    }
}

fn space(id: &str, tabs: Vec<Tab>) -> Space {
    Space {
        id: id.into(),
        name: id.into(),
        tabs,
    }
}

fn tree() -> Tree {
    Tree {
        workspaces: vec![
            space("bg", vec![tab("t9", "zsh", 1)]),
            space("aval", vec![tab("a1", "main", 3), tab("a2", "agentes", 1)]),
            space("site", vec![tab("s1", "dev", 1), tab("s2", "build", 1)]),
            space("dotfiles", vec![tab("d1", "nvim", 1)]),
        ],
        stale: false,
        model: false,
    }
}

fn model(collapsed: &[&str], extras: &HashMap<String, TabExtra>, link: &LinkState) -> SidebarModel {
    let collapsed = collapsed
        .iter()
        .map(|s| s.to_string())
        .collect::<BTreeSet<_>>();
    SidebarModel::new(&tree(), link, Some("a2"), &collapsed, extras)
}

#[test]
fn spaces_follow_the_tree_and_bg_comes_last_with_its_own_label() {
    let m = model(&[], &HashMap::new(), &LinkState::Ready);
    let names: Vec<_> = m.spaces.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["aval", "site", "dotfiles", "Segundo plano"]);
    assert_eq!(m.spaces[3].id, "bg");
    assert_eq!(m.spaces[3].tabs.len(), 1);
}

#[test]
fn a_tree_with_only_bg_lists_it() {
    let tree = Tree {
        workspaces: vec![space("bg", vec![tab("t1", "cat", 1)])],
        stale: false,
        model: false,
    };
    let m = SidebarModel::new(
        &tree,
        &LinkState::Ready,
        None,
        &BTreeSet::new(),
        &HashMap::new(),
    );
    assert_eq!(m.spaces.len(), 1);
    assert_eq!(m.spaces[0].name, "Segundo plano");
}

#[test]
fn an_empty_bg_is_not_listed() {
    let tree = Tree {
        workspaces: vec![space("bg", vec![])],
        stale: false,
        model: false,
    };
    let m = SidebarModel::new(
        &tree,
        &LinkState::Ready,
        None,
        &BTreeSet::new(),
        &HashMap::new(),
    );
    assert!(m.spaces.is_empty());
}

#[test]
fn an_open_space_lists_its_tabs_with_the_pane_count_and_the_active_one() {
    let m = model(&[], &HashMap::new(), &LinkState::Ready);
    let aval = &m.spaces[0];
    assert!(!aval.collapsed);
    assert_eq!(aval.count, None);
    let tabs: Vec<_> = aval
        .tabs
        .iter()
        .map(|t| (t.name.as_str(), t.active, t.detail.as_deref(), t.icon))
        .collect();
    assert_eq!(
        tabs,
        [
            ("main", false, Some("3 paneles"), Icon::SquareTerminal),
            ("agentes", true, None, Icon::SquareTerminal),
        ]
    );
}

#[test]
fn a_collapsed_space_shows_its_tab_count_and_no_tabs() {
    let m = model(&["site", "dotfiles"], &HashMap::new(), &LinkState::Ready);
    let (site, dotfiles) = (&m.spaces[1], &m.spaces[2]);
    assert!(site.collapsed && site.tabs.is_empty());
    assert_eq!(site.count.as_deref(), Some("2 pestañas"));
    assert_eq!(dotfiles.count.as_deref(), Some("1 pestaña"));
}

#[test]
fn extras_fill_the_marks_icons_and_counts_the_tree_lacks() {
    let extras = HashMap::from([
        (
            "a2".to_string(),
            TabExtra {
                icon: Some(Icon::Bot),
                waits: true,
                progress: None,
            },
        ),
        (
            "a1".to_string(),
            TabExtra {
                progress: Some((5, 9)),
                ..TabExtra::default()
            },
        ),
    ]);
    let m = model(&[], &extras, &LinkState::Ready);
    let aval = &m.spaces[0];
    assert!(aval.waits, "a waiting tab marks its space");
    assert!(!m.spaces[1].waits);
    assert_eq!(aval.tabs[0].detail.as_deref(), Some("5 de 9"));
    assert_eq!(aval.tabs[1].icon, Icon::Bot);
    assert!(aval.tabs[1].waits);
    assert_eq!(aval.tabs[1].detail.as_deref(), Some("1 te espera"));
}

#[test]
fn a_collapsed_space_still_shows_the_warn_dot() {
    let extras = HashMap::from([(
        "s2".to_string(),
        TabExtra {
            waits: true,
            ..TabExtra::default()
        },
    )]);
    let m = model(&["site"], &extras, &LinkState::Ready);
    assert!(m.spaces[1].waits);
}

#[test]
fn the_footer_follows_the_link() {
    let footer = |link| {
        let f = model(&[], &HashMap::new(), &link).footer;
        (f.glyph, f.tone, f.text)
    };
    assert_eq!(
        footer(LinkState::Ready),
        ("√", Tone::Ok, "Conectado a aval".into())
    );
    assert_eq!(
        footer(LinkState::Connecting),
        ("…", Tone::Muted, "Conectando con aval".into())
    );
    assert_eq!(
        footer(LinkState::Reconnecting {
            retry_in: Duration::from_secs(4)
        }),
        ("!", Tone::Warn, "Reconectando en 4 s".into())
    );
    assert_eq!(
        footer(LinkState::Mismatch),
        ("×", Tone::Fail, "aval necesita actualizarse".into())
    );
}
