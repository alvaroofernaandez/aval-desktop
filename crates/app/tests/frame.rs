use std::collections::BTreeMap;
use std::time::Duration;

use aval_desktop::features::workspace::frame::{Act, FrameModel, Layout, PaneBox, banner, columns};
use aval_desktop::features::workspace::link::Workspace;
use aval_desktop::features::workspace::titlebar::Tone;
use aval_desktop_core::workspace::{Node, Space, State, Tab, Terminal, Tree};
use aval_desktop_protocol::link::LinkState;

fn tab(id: &str, panes: usize) -> Tab {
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
        name: id.into(),
        layout: Node::Pane {
            pane: format!("{id}.p0"),
        },
        panes: BTreeMap::from_iter((0..panes).map(|n| (format!("{id}.p{n}"), terminal(n)))),
    }
}

fn workspace(link: LinkState) -> Workspace {
    let space = |id: &str, tabs| Space {
        id: id.into(),
        name: id.into(),
        tabs,
    };
    Workspace {
        link,
        tree: Tree {
            workspaces: vec![
                space("bg", vec![tab("t9", 1)]),
                space("aval", vec![tab("main", 3), tab("agentes", 1)]),
                space("site", vec![tab("dev", 2)]),
            ],
            stale: false,
            model: false,
        },
        ..Workspace::default()
    }
}

fn ready() -> Workspace {
    workspace(LinkState::Ready)
}

fn ids(m: &FrameModel) -> Vec<Vec<&str>> {
    m.columns
        .iter()
        .map(|c| c.panes.iter().map(|p| p.id.as_str()).collect())
        .collect()
}

#[test]
fn the_first_tab_of_the_first_space_shows_when_none_is_named() {
    let m = FrameModel::new(&ready(), None, None);
    assert_eq!(m.titlebar.space.name, "aval");
    assert_eq!(m.titlebar.tabs.len(), 2);
    assert_eq!(m.titlebar.active, 0);
    assert_eq!(ids(&m), [vec!["main.p0"], vec!["main.p1", "main.p2"]]);
}

#[test]
fn a_named_tab_shows_with_its_space_and_marks_the_sidebar() {
    let m = FrameModel::new(&ready(), Some("dev"), None);
    assert_eq!(m.titlebar.space.name, "site");
    assert_eq!(ids(&m), [vec!["dev.p0"], vec!["dev.p1"]]);
    let marked: Vec<_> = m
        .sidebar
        .spaces
        .iter()
        .flat_map(|s| &s.tabs)
        .filter(|t| t.active)
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(marked, ["dev"]);
}

#[test]
fn an_unknown_tab_falls_back_to_the_first() {
    let m = FrameModel::new(&ready(), Some("gone"), None);
    assert_eq!(m.titlebar.space.name, "aval");
}

#[test]
fn a_tree_with_only_bg_shows_its_terminal() {
    let mut ws = ready();
    ws.tree.workspaces.retain(|s| s.id == "bg");
    let m = FrameModel::new(&ws, None, None);
    assert_eq!(m.titlebar.space.name, "Segundo plano");
    assert_eq!(ids(&m), [vec!["t9.p0"]]);
    assert_eq!(m.sidebar.spaces.len(), 1);
}

#[test]
fn a_bg_tab_can_be_picked_among_named_spaces() {
    let m = FrameModel::new(&ready(), Some("t9"), None);
    assert_eq!(m.titlebar.space.name, "Segundo plano");
    assert_eq!(ids(&m), [vec!["t9.p0"]]);
}

#[test]
fn an_empty_tree_has_no_panes() {
    let m = FrameModel::new(&Workspace::default(), None, None);
    assert!(m.columns.is_empty());
    assert!(m.titlebar.tabs.is_empty());
}

#[test]
fn the_focused_pane_is_the_one_named_or_else_the_first() {
    let focused = |m: &FrameModel| -> Vec<String> {
        m.columns
            .iter()
            .flat_map(|c| &c.panes)
            .filter(|p| p.focused)
            .map(|p| p.id.clone())
            .collect()
    };
    assert_eq!(focused(&FrameModel::new(&ready(), None, None)), ["main.p0"]);
    assert_eq!(
        focused(&FrameModel::new(&ready(), None, Some("main.p2"))),
        ["main.p2"]
    );
    assert_eq!(
        focused(&FrameModel::new(&ready(), None, Some("elsewhere"))),
        ["main.p0"]
    );
}

#[test]
fn panes_lay_out_as_the_board_does() {
    let pane = |n: usize| PaneBox {
        id: n.to_string(),
        terminal: String::new(),
        label: String::new(),
        focused: false,
    };
    let shape = |n: usize| -> Vec<(u32, usize)> {
        let panes: Vec<_> = (0..n).map(pane).collect();
        columns(&panes)
            .iter()
            .map(|c| (c.weight, c.panes.len()))
            .collect()
    };
    assert_eq!(shape(0), []);
    assert_eq!(shape(1), [(1, 1)]);
    assert_eq!(shape(2), [(556, 1), (440, 1)]);
    assert_eq!(shape(3), [(556, 1), (440, 2)]);
    assert_eq!(shape(5), [(556, 1), (440, 4)]);
}

#[test]
fn a_pane_is_named_by_its_command() {
    let m = FrameModel::new(&ready(), None, None);
    assert_eq!(m.columns[0].panes[0].label, "Terminal: zsh");
}

#[test]
fn a_ready_link_has_no_banner() {
    assert_eq!(banner(&LinkState::Ready), None);
    assert_eq!(FrameModel::new(&ready(), None, None).banner, None);
}

type Parts = (&'static str, Tone, String, String, Option<Act>, Act);

fn parts(link: LinkState) -> Parts {
    let b = banner(&link).unwrap();
    (
        b.glyph,
        b.tone,
        b.title,
        b.hint,
        b.secondary.map(|s| s.act),
        b.primary.act,
    )
}

#[test]
fn connecting_says_starting_and_offers_details() {
    let (glyph, tone, title, hint, secondary, primary) = parts(LinkState::Connecting);
    assert_eq!((glyph, tone), ("…", Tone::Muted));
    assert_eq!(title, "Iniciando aval");
    assert_eq!(
        hint,
        "Tus paneles muestran dónde lo dejaste hasta que aval esté listo."
    );
    assert_eq!((secondary, primary), (None, Act::Details));
}

#[test]
fn reconnecting_counts_down_and_offers_retry_and_details() {
    let link = LinkState::Reconnecting {
        retry_in: Duration::from_secs(4),
    };
    let (glyph, tone, title, hint, secondary, primary) = parts(link.clone());
    assert_eq!((glyph, tone), ("!", Tone::Warn));
    assert_eq!(title, "No se puede conectar con aval");
    assert_eq!(
        hint,
        "Tus paneles siguen como estaban. Se reintenta en 4 s."
    );
    assert_eq!((secondary, primary), (Some(Act::Details), Act::RetryNow));
    let b = banner(&link).unwrap();
    assert_eq!(b.primary.label, "Reintentar ahora");
    assert_eq!(b.secondary.unwrap().label, "Ver detalles");
}

#[test]
fn mismatch_offers_the_command_and_the_update() {
    let (glyph, tone, title, hint, secondary, primary) = parts(LinkState::Mismatch);
    assert_eq!((glyph, tone), ("×", Tone::Fail));
    assert_eq!(title, "aval está desactualizado");
    assert_eq!(
        hint,
        "Tus paneles siguen como estaban. Actualiza aval y la app se reconectará sola."
    );
    assert_eq!((secondary, primary), (Some(Act::CopyCommand), Act::Update));
}

#[test]
fn an_unresponsive_core_is_not_retried() {
    let (glyph, tone, title, hint, secondary, primary) = parts(LinkState::Unresponsive);
    assert_eq!((glyph, tone), ("×", Tone::Fail));
    assert_eq!(title, "No se puede conectar con aval");
    assert_eq!(hint, "Tus paneles siguen como estaban.");
    assert_eq!((secondary, primary), (None, Act::Details));
}

#[test]
fn the_frame_carries_the_banner_of_the_link() {
    let m = FrameModel::new(&workspace(LinkState::Mismatch), None, None);
    assert_eq!(m.banner, banner(&LinkState::Mismatch));
}

#[test]
fn new_tab_and_new_space_are_disabled_with_their_tooltip() {
    let m = FrameModel::new(&ready(), None, None);
    for control in [&m.titlebar.new_tab, &m.sidebar.new_space] {
        assert!(!control.enabled);
        assert_eq!(control.tip.as_deref(), Some("Disponible con aval 0.7"));
    }
}

#[test]
fn wanted_lists_the_active_tabs_terminals() {
    use aval_desktop::features::workspace::panes::wanted;
    let model = FrameModel::new(&ready(), Some("main"), None);
    assert_eq!(wanted(&model), ["main.t0", "main.t1", "main.t2"]);
    let model = FrameModel::new(&ready(), Some("agentes"), None);
    assert_eq!(wanted(&model), ["agentes.t0"]);
}

#[test]
fn focus_moves_the_focused_border() {
    use aval_desktop::features::workspace::panes::focus;
    let focused = |m: &FrameModel| -> Vec<String> {
        m.columns
            .iter()
            .flat_map(|c| &c.panes)
            .filter(|p| p.focused)
            .map(|p| p.id.clone())
            .collect()
    };
    let mut model = FrameModel::new(&ready(), Some("main"), None);
    assert!(focus(&mut model, "main.p2"));
    assert_eq!(focused(&model), ["main.p2"]);
    assert!(!focus(&mut model, "elsewhere"));
    assert_eq!(focused(&model), ["main.p2"]);
}

#[test]
fn a_tab_pick_shows_that_tab_on_its_first_pane() {
    use aval_desktop::features::workspace::frame::Selection;
    let ws = ready();
    let mut sel = Selection::default();
    sel.pick_pane("main.p2");
    sel.pick_tab("agentes");
    assert_eq!(sel.tab.as_deref(), Some("agentes"));
    assert_eq!(sel.pane, None);
    let model = FrameModel::new(&ws, sel.tab.as_deref(), sel.pane.as_deref());
    assert_eq!(ids(&model), [["agentes.p0"]]);
    assert!(model.columns[0].panes[0].focused);
}

#[test]
fn a_space_pick_shows_its_first_tab() {
    use aval_desktop::features::workspace::frame::Selection;
    let ws = ready();
    let mut sel = Selection::default();
    sel.pick_tab("agentes");
    assert!(sel.pick_space(&ws.tree, "site"));
    assert_eq!(sel.tab.as_deref(), Some("dev"));
    assert_eq!(sel.pane, None);
    let before = sel.clone();
    assert!(!sel.pick_space(&ws.tree, "nope"));
    assert_eq!(sel, before);
}

#[test]
fn a_pane_pick_keeps_the_tab() {
    use aval_desktop::features::workspace::frame::Selection;
    let mut sel = Selection::default();
    sel.pick_tab("main");
    sel.pick_pane("main.p1");
    assert_eq!(sel.tab.as_deref(), Some("main"));
    assert_eq!(sel.pane.as_deref(), Some("main.p1"));
    // The tab already shown keeps its focused pane.
    sel.pick_tab("main");
    assert_eq!(sel.pane.as_deref(), Some("main.p1"));
}

/// With G1 the frame draws core's layout as it is: ratios and nesting, no guess.
#[test]
fn a_model_tab_draws_core_s_splits() {
    use aval_desktop_core::workspace::Dir;
    let node: Node = serde_json::from_value(serde_json::json!({
        "dir": "row", "ratio": 300,
        "a": {"pane": "m.p0"},
        "b": {"dir": "column", "ratio": 700, "a": {"pane": "m.p1"}, "b": {"pane": "m.p2"}}
    }))
    .unwrap();
    let mut tab = tab("m", 3);
    tab.layout = node;
    let tree = Tree::from_model(vec![Space {
        id: "aval".into(),
        name: "aval".into(),
        tabs: vec![tab],
    }]);
    let ws = Workspace {
        link: LinkState::Ready,
        tree,
        ..Workspace::default()
    };
    let m = FrameModel::new(&ws, None, Some("m.p1"));
    let Some(Layout::Split { dir, ratio, a, b }) = &m.layout else {
        panic!("{:?}", m.layout)
    };
    assert_eq!((*dir, *ratio), (Dir::Row, 300));
    assert!(matches!(**a, Layout::Pane(ref p) if p.id == "m.p0" && !p.focused));
    let Layout::Split { ratio, a, .. } = &**b else {
        panic!("{b:?}")
    };
    assert_eq!(*ratio, 700);
    assert!(matches!(**a, Layout::Pane(ref p) if p.id == "m.p1" && p.focused));
    let all: Vec<_> = m
        .columns
        .iter()
        .flat_map(|c| &c.panes)
        .map(|p| p.id.as_str())
        .collect();
    assert_eq!(
        all,
        ["m.p0", "m.p1", "m.p2"],
        "the views still open for every pane"
    );
}

/// Core's model can make a tab and a space, so the two buttons turn on; an
/// older core keeps them off (the test above).
#[test]
fn the_model_turns_on_new_tab_and_new_space() {
    let mut ws = ready();
    ws.tree.model = true;
    let m = FrameModel::new(&ws, None, None);
    assert!(m.titlebar.new_tab.enabled);
    assert!(m.sidebar.new_space.enabled);
    assert_eq!(m.space.as_deref(), Some("aval"));
    assert_eq!(m.tab.as_deref(), Some("main"));
}
