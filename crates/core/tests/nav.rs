use aval_desktop_core::nav::{Rename, Target, digit, go, nth_space, nth_tab, step_space, step_tab};
use aval_desktop_core::workspace::{Dir, Node, Space, Tab, Toward, Tree};

fn tab(id: &str) -> Tab {
    Tab {
        id: id.into(),
        name: id.into(),
        layout: Node::Pane {
            pane: format!("{id}.p"),
        },
        panes: Default::default(),
    }
}

fn space(id: &str, tabs: &[&str]) -> Space {
    Space {
        id: id.into(),
        name: id.into(),
        tabs: tabs.iter().map(|t| tab(t)).collect(),
    }
}

fn tree() -> Tree {
    Tree {
        workspaces: vec![
            space("a", &["a1", "a2", "a3"]),
            space("empty", &[]),
            space("b", &["b1"]),
        ],
        stale: false,
        model: true,
    }
}

#[test]
fn next_and_prev_wrap_inside_the_space() {
    let t = tree();
    assert_eq!(step_tab(&t, "a1", 1).as_deref(), Some("a2"));
    assert_eq!(step_tab(&t, "a3", 1).as_deref(), Some("a1"));
    assert_eq!(step_tab(&t, "a1", -1).as_deref(), Some("a3"));
    assert_eq!(step_tab(&t, "b1", 1).as_deref(), Some("b1"));
    assert_eq!(step_tab(&t, "nope", 1), None);
}

#[test]
fn select_n_is_one_based_and_bounded() {
    let t = tree();
    assert_eq!(nth_tab(&t, "a2", 1).as_deref(), Some("a1"));
    assert_eq!(nth_tab(&t, "a2", 3).as_deref(), Some("a3"));
    assert_eq!(nth_tab(&t, "a2", 4), None);
    assert_eq!(nth_tab(&t, "a2", 0), None);
    assert_eq!(nth_tab(&t, "b1", 2), None);
    assert_eq!(digit("tab.select_7"), Some(7));
    assert_eq!(digit("space.select_1"), Some(1));
    assert_eq!(digit("tab.next"), None);
}

#[test]
fn spaces_skip_the_ones_with_no_tab() {
    let t = tree();
    assert_eq!(step_space(&t, "a", 1).as_deref(), Some("b"));
    assert_eq!(step_space(&t, "b", 1).as_deref(), Some("a"));
    assert_eq!(step_space(&t, "a", -1).as_deref(), Some("b"));
    assert_eq!(nth_space(&t, 1).as_deref(), Some("a"));
    assert_eq!(nth_space(&t, 2).as_deref(), Some("b"));
    assert_eq!(nth_space(&t, 3), None);
    assert_eq!(nth_space(&t, 0), None);
}

#[test]
fn go_moves_to_the_pane_beside() {
    let pane = |p: &str| Box::new(Node::Pane { pane: p.into() });
    let layout = Node::Split {
        dir: Dir::Row,
        ratio: 500,
        a: pane("l"),
        b: Box::new(Node::Split {
            dir: Dir::Column,
            ratio: 500,
            a: pane("top"),
            b: pane("bottom"),
        }),
    };
    assert_eq!(go(&layout, "top", Toward::Down).as_deref(), Some("bottom"));
    assert_eq!(go(&layout, "bottom", Toward::Up).as_deref(), Some("top"));
    assert_eq!(go(&layout, "l", Toward::Right).as_deref(), Some("top"));
    assert_eq!(go(&layout, "bottom", Toward::Left).as_deref(), Some("l"));
    assert_eq!(go(&layout, "top", Toward::Up), None);
    assert_eq!(go(&layout, "nope", Toward::Up), None);
}

#[test]
fn a_rename_trims_and_refuses_empty() {
    let mut r = Rename::new(Target::Tab("t".into()), "ab");
    r.type_text("c");
    assert_eq!(r.text, "abc");
    r.backspace();
    r.backspace();
    r.backspace();
    r.type_text("  x  ");
    assert_eq!(r.commit().as_deref(), Some("x"));
    assert!(!r.refused);

    let mut r = Rename::new(Target::Space("s".into()), "ab");
    r.backspace();
    r.backspace();
    r.backspace();
    assert_eq!(r.text, "");
    r.type_text("   ");
    assert_eq!(r.commit(), None);
    assert!(r.refused);
    r.type_text("ok");
    assert_eq!(r.commit().as_deref(), Some("ok"));
    assert!(!r.refused);
}
