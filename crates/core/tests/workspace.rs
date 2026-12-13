use aval_desktop_core::workspace::{Change, Listed, State, Tree};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Line {
    Ls(Vec<Listed>),
    Change(Box<Change>),
    Model(Snapshot),
}

#[derive(Deserialize)]
struct Snapshot {
    model: Tree,
}

/// `Tree::from_ls` plus every change since `subscribe`, the startup recipe's
/// order, against the `snapshot.json` core wrote.
fn rebuild(name: &str) -> (Tree, Tree) {
    let path = format!(
        "{}/tests/fixtures/workspace/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let (mut ls, mut changes, mut model) = (None, Vec::new(), None);
    for line in text.lines() {
        match serde_json::from_str(line).unwrap() {
            Line::Ls(l) => ls = Some(l),
            Line::Change(c) => changes.push(*c),
            Line::Model(s) => model = Some(s.model),
        }
    }
    let mut tree = Tree::from_ls(&ls.unwrap());
    for change in &changes {
        tree.apply(change);
    }
    (tree, model.unwrap())
}

#[test]
fn tree_from_ls_and_model_changed() {
    for name in ["bg.jsonl", "named.jsonl", "empty.jsonl"] {
        let (tree, model) = rebuild(name);
        assert!(
            !model.workspaces.is_empty(),
            "{name}: the snapshot holds a model"
        );
        assert_eq!(tree, model, "{name}");
    }
}

fn change(json: &str) -> Change {
    serde_json::from_str(json).unwrap()
}

#[test]
fn a_change_core_cannot_send_before_g1_marks_the_tree_stale() {
    let (before, _) = rebuild("named.jsonl");
    let mut tree = before.clone();
    tree.apply(&change(
        r#"{"op":"split","target":"t1.pane","pane":"t9.pane","dir":"row"}"#,
    ));
    assert!(tree.stale);
    assert_eq!(tree.workspaces, before.workspaces);
}

#[test]
fn a_state_for_an_unknown_pane_marks_the_tree_stale() {
    let (mut tree, _) = rebuild("bg.jsonl");
    tree.apply(&change(
        r#"{"op":"state","pane":"t9.pane","state":"alive"}"#,
    ));
    assert!(tree.stale);
}

#[test]
fn a_new_ls_clears_the_mark() {
    let mut tree = Tree::default();
    tree.apply(&change(r#"{"op":"close","pane":"t1.pane"}"#));
    assert!(tree.stale);
    assert!(!Tree::from_ls(&[]).stale);
}

#[test]
fn first_tab_of_a_space() {
    use aval_desktop_core::workspace::{Node, Space, Tab};
    let tab = |id: &str| Tab {
        id: id.into(),
        name: id.into(),
        layout: Node::Pane {
            pane: format!("{id}.p"),
        },
        panes: Default::default(),
    };
    let space = |id: &str, tabs| Space {
        id: id.into(),
        name: id.into(),
        tabs,
    };
    let tree = Tree {
        workspaces: vec![
            space("a", vec![tab("a1"), tab("a2")]),
            space("empty", vec![]),
        ],
        stale: false,
        model: false,
    };
    assert_eq!(tree.first_tab("a"), Some("a1"));
    assert_eq!(tree.first_tab("empty"), None);
    assert_eq!(tree.first_tab("nope"), None);
}

#[test]
fn a_tab_in_an_unknown_workspace_marks_the_tree_stale() {
    let mut tree = Tree::from_ls(&[]);
    tree.apply(&change(
        r#"{"op":"tab","workspace":"w9","tab":"t1.tab","pane":"t1.pane","terminal":{"id":"t1"}}"#,
    ));
    assert!(tree.stale);
    assert!(tree.workspaces.is_empty());
}

fn listed(id: &str, workspace: Option<&str>) -> Listed {
    Listed {
        id: id.into(),
        command: vec!["cat".into()],
        cwd: "/".into(),
        state: State::Alive,
        exit_code: 0,
        parent: None,
        workspace: workspace.map(Into::into),
    }
}

fn shown(ls: &[Listed]) -> Vec<String> {
    let tree = Tree::from_ls(ls);
    tree.shown().iter().map(|s| s.id.clone()).collect()
}

#[test]
fn terminals_without_a_workspace_show_in_bg_after_the_named_spaces() {
    let ls = [
        listed("t1", None),
        listed("t2", Some("proj")),
        listed("t3", None),
    ];
    assert_eq!(shown(&ls), ["proj", "bg"]);
}

#[test]
fn a_tree_with_only_unassigned_terminals_shows_bg() {
    assert_eq!(shown(&[listed("t1", None)]), ["bg"]);
}

#[test]
fn an_empty_bg_is_not_shown() {
    let mut tree = Tree::from_ls(&[listed("t1", None), listed("t2", Some("proj"))]);
    tree.workspaces[0].tabs.clear();
    let ids: Vec<_> = tree.shown().iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["proj"]);
    assert!(shown(&[]).is_empty());
}

#[test]
fn live_drops_the_tabs_whose_terminals_all_exited() {
    let mut gone = listed("t1", Some("proj"));
    gone.state = State::Exited;
    let tree = Tree::from_ls(&[gone, listed("t2", Some("proj")), listed("t3", None)]);
    let live = tree.live();
    let tabs: Vec<_> = live
        .workspaces
        .iter()
        .flat_map(|w| w.tabs.iter().map(|t| t.id.as_str()))
        .collect();
    assert_eq!(tabs, ["t2.tab", "t3.tab"]);
    assert_eq!(live.model, tree.model);
    assert_eq!(live.stale, tree.stale);
}

#[test]
fn live_hides_a_bg_whose_terminals_all_exited() {
    let mut gone = listed("t1", None);
    gone.state = State::Exited;
    let live = Tree::from_ls(&[gone, listed("t2", Some("proj"))]).live();
    let ids: Vec<_> = live.shown().iter().map(|s| s.id.clone()).collect();
    assert_eq!(ids, ["proj"]);
}
