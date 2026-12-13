//! Host cases for tabs, spaces and pane focus; they share the helpers of `host.rs`.

use super::*;

/// Two spaces. `aval` has tabs `t1` (a pane on the left, two stacked on the
/// right), `t2` and `t3`; `docs` has `d1`.
fn nav_tree() -> Tree {
    let tab = |id: &str, layout: Node, panes: &[&str]| Tab {
        id: id.into(),
        name: id.into(),
        layout,
        panes: panes
            .iter()
            .map(|p| {
                (
                    p.to_string(),
                    Terminal {
                        id: format!("{p}.term"),
                        cwd: "/".into(),
                        command: vec!["zsh".into()],
                        state: State::Alive,
                        exit_code: 0,
                        parent_id: None,
                    },
                )
            })
            .collect(),
    };
    let leaf = |p: &str| Node::Pane { pane: p.into() };
    let split = |dir, a, b| Node::Split {
        dir,
        ratio: 500,
        a: Box::new(a),
        b: Box::new(b),
    };
    let t1 = tab(
        "t1",
        split(
            Dir::Row,
            leaf("t1.l"),
            split(Dir::Column, leaf("t1.top"), leaf("t1.bottom")),
        ),
        &["t1.l", "t1.top", "t1.bottom"],
    );
    let space = |id: &str, tabs| Space {
        id: id.into(),
        name: id.into(),
        tabs,
    };
    Tree {
        workspaces: vec![
            space(
                "aval",
                vec![
                    t1,
                    tab("t2", leaf("t2.p"), &["t2.p"]),
                    tab("t3", leaf("t3.p"), &["t3.p"]),
                ],
            ),
            space("docs", vec![tab("d1", leaf("d1.p"), &["d1.p"])]),
        ],
        stale: false,
        model: true,
    }
}

pub(super) fn on_nav(
    guard: Guard,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open_with(guard);
    let ws = Workspace {
        tree: nav_tree(),
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    (cx, window, frame)
}

pub(super) fn shown(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> (String, String) {
    frame.read_with(cx, |v, _| {
        (
            v.model.space.clone().unwrap_or_default(),
            v.model.tab.clone().unwrap_or_default(),
        )
    })
}

/// Next, previous and select-N change the tab shown, wrap, and ignore a number
/// the space has no tab for.
pub fn tab_keys_switch_the_tab_shown() {
    let (mut cx, window, frame) = on_nav(Guard::default());
    assert_eq!(shown(&cx, &frame).1, "t1");
    act(&mut cx, window, "tab.next");
    assert_eq!(shown(&cx, &frame).1, "t2");
    act(&mut cx, window, "tab.next");
    act(&mut cx, window, "tab.next");
    assert_eq!(shown(&cx, &frame).1, "t1", "wraps");
    act(&mut cx, window, "tab.prev");
    assert_eq!(shown(&cx, &frame).1, "t3", "wraps back");
    act(&mut cx, window, "tab.select_2");
    assert_eq!(shown(&cx, &frame).1, "t2");
    act(&mut cx, window, "tab.select_9");
    assert_eq!(shown(&cx, &frame).1, "t2", "no ninth tab");
}

/// Space keys show the first tab of the space; a key shown on a window with no
/// space beyond the last does nothing.
pub fn space_keys_switch_the_space_shown() {
    let (mut cx, window, frame) = on_nav(Guard::default());
    assert_eq!(shown(&cx, &frame), ("aval".into(), "t1".into()));
    act(&mut cx, window, "space.next");
    assert_eq!(shown(&cx, &frame), ("docs".into(), "d1".into()));
    act(&mut cx, window, "space.next");
    assert_eq!(shown(&cx, &frame), ("aval".into(), "t1".into()), "wraps");
    act(&mut cx, window, "space.prev");
    assert_eq!(shown(&cx, &frame).0, "docs");
    act(&mut cx, window, "space.select_1");
    assert_eq!(shown(&cx, &frame).0, "aval");
    act(&mut cx, window, "space.select_5");
    assert_eq!(shown(&cx, &frame).0, "aval", "no fifth space");
}

/// Left, right, up and down move the focus to the pane beside the focused one,
/// and stay put at an edge.
pub fn pane_go_moves_the_focus() {
    let (mut cx, window, frame) = on_nav(Guard::default());
    // The first box in id order is focused: `t1.bottom`.
    assert_eq!(focused_pane(&cx, &frame), "t1.bottom");
    act(&mut cx, window, "pane.go_up");
    assert_eq!(focused_pane(&cx, &frame), "t1.top");
    act(&mut cx, window, "pane.go_up");
    assert_eq!(focused_pane(&cx, &frame), "t1.top", "the edge");
    act(&mut cx, window, "pane.go_down");
    assert_eq!(focused_pane(&cx, &frame), "t1.bottom");
    act(&mut cx, window, "pane.go_left");
    assert_eq!(focused_pane(&cx, &frame), "t1.l");
    act(&mut cx, window, "pane.go_right");
    assert_eq!(focused_pane(&cx, &frame), "t1.top");
}

pub(super) fn bar_event(
    cx: &mut VisualTestAppContext,
    frame: &Entity<FrameView>,
    event: aval_desktop::features::workspace::titlebar::TitleBarEvent,
) {
    let bar = frame.read_with(cx, |v, _| v.titlebar_entity().unwrap());
    cx.update(|cx| bar.update(cx, |_, cx| cx.emit(event)));
    cx.run_until_parked();
}

/// A click on a tab of the bar shows that tab.
pub fn a_tab_of_the_bar_is_shown_when_picked() {
    use aval_desktop::features::workspace::titlebar::TitleBarEvent;
    let (mut cx, _window, frame) = on_nav(Guard::default());
    bar_event(&mut cx, &frame, TitleBarEvent::PickTab(2));
    assert_eq!(shown(&cx, &frame).1, "t3");
}

/// The close button of a tab closes every pane of that tab, not of the one shown.
pub fn closing_a_tab_from_the_bar_closes_its_panes() {
    use aval_desktop::features::workspace::titlebar::TitleBarEvent;
    let (guard, sent) = calling(vec![]);
    let (mut cx, _window, frame) = on_nav(guard);
    assert_eq!(shown(&cx, &frame).1, "t1");
    bar_event(&mut cx, &frame, TitleBarEvent::CloseTab(2));
    bar_event(&mut cx, &frame, TitleBarEvent::CloseTab(0));
    let close = |pane: &str| Cmd::Close {
        pane: pane.into(),
        children: false,
    };
    // The calls run on the background executor: their order is not promised.
    let mut sent: Vec<String> = sent
        .lock()
        .unwrap()
        .iter()
        .map(|cmd| format!("{cmd:?}"))
        .collect();
    sent.sort();
    let mut want: Vec<String> = ["t1.bottom", "t1.l", "t1.top", "t3.p"]
        .iter()
        .map(|p| format!("{:?}", close(p)))
        .collect();
    want.sort();
    assert_eq!(sent, want);
}

/// The button is there with core's model, named by the tab, and absent before it.
pub fn a_tab_has_a_close_button_with_a_label() {
    use aval_desktop::features::workspace::titlebar::close_label;
    let (cx, _window, frame) = on_nav(Guard::default());
    assert!(frame.read_with(&cx, |v, _| v.model.titlebar.close_tab.enabled));
    assert_eq!(close_label("t1"), "Cerrar pestaña t1");
    let (cx, _window, frame) = open();
    assert!(!frame.read_with(&cx, |v, _| v.model.titlebar.close_tab.enabled));
}

type Focused = (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
    Arc<Mutex<Vec<Cmd>>>,
);

/// A window on `nav_tree` with the focus on the frame, so keys reach it.
fn focused_nav() -> Focused {
    let (guard, sent) = calling(vec![]);
    let (mut cx, window, frame) = on_nav(guard);
    window
        .update(&mut cx, |view, window, cx| {
            let focus = view.opener_focus(cx);
            window.focus(&focus, cx);
        })
        .unwrap();
    (cx, window, frame, sent)
}

fn keys(cx: &mut VisualTestAppContext, window: WindowHandle<FrameView>, keys: &str) {
    cx.simulate_keystrokes(window.into(), keys);
    cx.run_until_parked();
}

type Edit = Option<aval_desktop::features::workspace::titlebar::Edit>;

fn edit_tab(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Edit {
    frame.read_with(cx, |v, _| v.model.titlebar.edit_tab.clone())
}

fn edit(text: &str, invalid: bool) -> Edit {
    Some(aval_desktop::features::workspace::titlebar::Edit {
        text: text.into(),
        invalid,
    })
}

/// F2 opens the name of the tab shown; Enter sends `tab.rename` with the typed name.
pub fn renaming_a_tab_sends_the_name_on_enter() {
    let (mut cx, window, frame, sent) = focused_nav();
    keys(&mut cx, window, "f2");
    assert_eq!(edit_tab(&cx, &frame), edit("t1", false));
    keys(&mut cx, window, "backspace backspace n e w");
    assert_eq!(edit_tab(&cx, &frame), edit("new", false));
    assert!(sent.lock().unwrap().is_empty(), "nothing before Enter");
    keys(&mut cx, window, "enter");
    assert_eq!(
        *sent.lock().unwrap(),
        [Cmd::RenameTab {
            id: "t1".into(),
            name: "new".into()
        }]
    );
    assert_eq!(edit_tab(&cx, &frame), None, "the box closes");
}

/// Esc leaves the name as it was and calls nothing.
pub fn escape_cancels_a_rename() {
    let (mut cx, window, frame, sent) = focused_nav();
    keys(&mut cx, window, "f2 x");
    assert_eq!(edit_tab(&cx, &frame), edit("t1x", false));
    keys(&mut cx, window, "escape");
    assert_eq!(edit_tab(&cx, &frame), None);
    keys(&mut cx, window, "enter");
    assert!(sent.lock().unwrap().is_empty());
}

/// An empty name is not sent: the box stays open and is marked, and a name
/// typed after it goes through.
pub fn an_empty_name_is_not_sent() {
    let (mut cx, window, frame, sent) = focused_nav();
    keys(&mut cx, window, "f2 backspace backspace enter");
    assert!(sent.lock().unwrap().is_empty());
    assert_eq!(edit_tab(&cx, &frame), edit("", true));
    keys(&mut cx, window, "z enter");
    assert_eq!(
        *sent.lock().unwrap(),
        [Cmd::RenameTab {
            id: "t1".into(),
            name: "z".into()
        }]
    );
}

/// Shift+F2 names the space shown, through `workspace.rename`.
pub fn renaming_a_space_sends_workspace_rename() {
    let (mut cx, window, frame, sent) = focused_nav();
    keys(&mut cx, window, "shift-f2");
    assert_eq!(
        frame.read_with(&cx, |v, _| v.model.titlebar.edit_space.clone()),
        edit("aval", false)
    );
    keys(&mut cx, window, "backspace x enter");
    assert_eq!(
        *sent.lock().unwrap(),
        [Cmd::RenameSpace {
            id: "aval".into(),
            name: "avax".into()
        }]
    );
}

/// A double click on a tab of the bar shows it and opens its name.
pub fn a_double_click_renames_the_tab_clicked() {
    use aval_desktop::features::workspace::titlebar::TitleBarEvent;
    let (mut cx, _window, frame, _) = focused_nav();
    bar_event(&mut cx, &frame, TitleBarEvent::RenameTab(1));
    assert_eq!(shown(&cx, &frame).1, "t2");
    assert_eq!(edit_tab(&cx, &frame), edit("t2", false));
}

/// A double click on a sidebar row names that row's tab or space.
pub fn a_double_click_on_a_sidebar_row_renames_it() {
    use aval_desktop::features::workspace::sidebar::Pick;
    let (mut cx, window, frame, sent) = focused_nav();
    let side = frame.read_with(&cx, |v, _| v.sidebar_entity().unwrap());
    cx.update(|cx| side.update(cx, |_, cx| cx.emit(Pick::RenameTab("t3".into()))));
    cx.run_until_parked();
    assert_eq!(shown(&cx, &frame).1, "t3");
    assert_eq!(
        frame.read_with(&cx, |v, _| v.model.sidebar.edit.clone().map(|e| e.id)),
        Some("t3".to_string())
    );
    keys(&mut cx, window, "escape");
    cx.update(|cx| side.update(cx, |_, cx| cx.emit(Pick::RenameSpace("docs".into()))));
    cx.run_until_parked();
    assert_eq!(shown(&cx, &frame).0, "docs");
    keys(&mut cx, window, "x enter");
    assert_eq!(
        *sent.lock().unwrap(),
        [Cmd::RenameSpace {
            id: "docs".into(),
            name: "docsx".into()
        }]
    );
}

/// Core cannot remove an exited terminal: its tab is out of the strip and the
/// sidebar, and the bar's numbers count only what is drawn.
pub fn an_exited_tab_is_not_listed() {
    let (mut cx, window, frame) = open_with(Guard::default());
    let mut tree = nav_tree();
    tree.workspaces[0].tabs[1].panes.values_mut().for_each(|t| {
        t.state = State::Exited;
    });
    let ws = Workspace {
        tree,
        ..Workspace::default()
    };
    window
        .update(&mut cx, |view, _, cx| view.set_workspace(ws, cx))
        .unwrap();
    cx.run_until_parked();
    let (bar, side) = frame.read_with(&cx, |v, _| {
        let bar: Vec<_> = v
            .model
            .titlebar
            .tabs
            .iter()
            .map(|t| t.title.clone())
            .collect();
        let side: Vec<_> = v.model.sidebar.spaces[0]
            .tabs
            .iter()
            .map(|t| t.id.clone())
            .collect();
        (bar, side)
    });
    assert_eq!(bar, ["t1", "t3"]);
    assert_eq!(side, ["t1", "t3"]);
}
