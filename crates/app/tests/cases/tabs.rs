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

fn on_nav(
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

fn shown(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> (String, String) {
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
