//! G1's model in the tree: layout nodes, the `seq` gate, renames.

use aval_desktop_core::workspace::{Change, Dir, Node, Seq, Step, Tree};
use serde_json::json;

fn change(v: serde_json::Value) -> Change {
    serde_json::from_value(v).unwrap()
}

fn leaf(id: &str) -> Node {
    Node::Pane { pane: id.into() }
}

#[test]
fn a_layout_is_a_leaf_or_a_split_with_core_s_ratio() {
    let node: Node = serde_json::from_value(json!({
        "dir": "row", "ratio": 500,
        "a": {"pane": "t1.pane"},
        "b": {"dir": "column", "ratio": 300, "a": {"pane": "t2.pane"}, "b": {"pane": "t3.pane"}}
    }))
    .unwrap();
    let Node::Split { dir, ratio, a, b } = &node else {
        panic!("{node:?}")
    };
    assert_eq!((*dir, *ratio), (Dir::Row, 500));
    assert_eq!(**a, leaf("t1.pane"));
    assert_eq!(node.panes(), ["t1.pane", "t2.pane", "t3.pane"]);
    assert!(matches!(
        **b,
        Node::Split {
            dir: Dir::Column,
            ratio: 300,
            ..
        }
    ));
}

#[test]
fn the_gate_skips_what_the_snapshot_holds_and_applies_the_next() {
    let mut seq = Seq::at(10);
    assert_eq!(seq.step(9), Step::Skip, "older");
    assert_eq!(seq.step(10), Step::Skip, "the snapshot's own");
    assert_eq!(seq.step(11), Step::Apply);
    assert_eq!(seq.step(11), Step::Skip, "a duplicate");
    assert_eq!(seq.step(12), Step::Apply);
}

#[test]
fn a_jump_asks_for_the_model_again_and_the_new_snapshot_restarts_the_gate() {
    let mut seq = Seq::at(10);
    assert_eq!(seq.step(13), Step::Refetch);
    seq = Seq::at(13);
    assert_eq!(seq.step(13), Step::Skip);
    assert_eq!(seq.step(14), Step::Apply);
}

#[test]
fn a_change_without_seq_is_applied() {
    let mut seq = Seq::at(10);
    assert_eq!(seq.step(0), Step::Apply);
}

#[test]
fn layout_ops_need_the_model_and_the_others_do_not() {
    for op in ["split", "close", "move", "resize"] {
        assert!(Tree::needs_model(&change(json!({"op": op}))), "{op}");
    }
    for op in ["workspace", "tab", "state", "rename"] {
        assert!(!Tree::needs_model(&change(json!({"op": op}))), "{op}");
    }
}

fn tree() -> Tree {
    serde_json::from_value(json!({"workspaces": [{"id": "w1", "name": "a", "tabs": [
        {"id": "t1.tab", "name": "zsh", "layout": {"pane": "t1.pane"},
         "panes": {"t1.pane": {"id": "t1", "cwd": "/", "command": ["zsh"], "state": "alive"}}}]}]}))
    .unwrap()
}

#[test]
fn rename_sets_a_workspace_or_a_tab_name() {
    let mut tree = tree();
    tree.apply(&change(
        json!({"op": "rename", "workspace": "w1", "name": "api"}),
    ));
    tree.apply(&change(
        json!({"op": "rename", "tab": "t1.tab", "name": "build"}),
    ));
    assert_eq!(tree.workspaces[0].name, "api");
    assert_eq!(tree.workspaces[0].tabs[0].name, "build");
    assert!(!tree.stale);
    tree.apply(&change(json!({"op": "rename", "tab": "nope", "name": "x"})));
    assert!(tree.stale, "an unknown id may mean a missed change");
}

#[test]
fn a_tree_from_the_model_says_so() {
    let from_ls = Tree::default();
    assert!(!from_ls.model);
    let tree = Tree::from_model(tree().workspaces);
    assert!(tree.model);
}

#[test]
fn a_neighbour_is_the_nearest_pane_across_the_split_that_faces_that_way() {
    use aval_desktop_core::workspace::Toward::{Down, Left, Right, Up};
    // [1 | [2 / 3]]
    let node: Node = serde_json::from_value(json!({
        "dir": "row", "ratio": 500, "a": {"pane": "1"},
        "b": {"dir": "column", "ratio": 500, "a": {"pane": "2"}, "b": {"pane": "3"}}
    }))
    .unwrap();
    let near = |p: &str, to| node.neighbour(p, to);
    assert_eq!(near("1", Right), Some(("2".into(), Dir::Row)));
    assert_eq!(near("3", Left), Some(("1".into(), Dir::Row)));
    assert_eq!(near("2", Down), Some(("3".into(), Dir::Column)));
    assert_eq!(near("3", Up), Some(("2".into(), Dir::Column)));
    assert_eq!(near("1", Left), None, "the edge");
    assert_eq!(near("2", Up), None);
    assert_eq!(near("1", Down), None, "no split that way");
    assert_eq!(near("9", Right), None, "not in the layout");
}
