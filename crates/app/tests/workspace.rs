use aval_desktop::features::workspace::convert;
use aval_desktop_core::workspace::Tree;
use aval_desktop_protocol::events::ModelEvent;
use aval_desktop_protocol::types::TerminalInfo;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Line {
    Ls(Vec<TerminalInfo>),
    Change(Box<ModelEvent>),
    Model(Snapshot),
}

#[derive(Deserialize)]
struct Snapshot {
    model: Tree,
}

/// PR 1's recorded sessions, read as the wire types the client gets.
#[test]
fn protocol_types_build_core_snapshot() {
    for name in ["bg.jsonl", "named.jsonl", "empty.jsonl"] {
        let path = format!(
            "{}/../core/tests/fixtures/workspace/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(path).unwrap();
        let (mut tree, mut model) = (Tree::default(), None);
        for line in text.lines() {
            match serde_json::from_str(line).unwrap() {
                Line::Ls(ls) => {
                    tree = Tree::from_ls(&ls.iter().map(convert::listed).collect::<Vec<_>>())
                }
                Line::Change(c) => tree.apply(&convert::change(&c)),
                Line::Model(s) => model = Some(s.model),
            }
        }
        assert_eq!(tree, model.unwrap(), "{name}");
    }
}

/// A state a newer core sends leaves the tree as it was and marks it stale.
#[test]
fn an_unknown_state_marks_the_tree_stale() {
    let ls: Vec<TerminalInfo> = serde_json::from_str(
        r#"[{"id":"t1","command":["zsh"],"cwd":"/","state":"alive","exit_code":0}]"#,
    )
    .unwrap();
    let mut tree = Tree::from_ls(&ls.iter().map(convert::listed).collect::<Vec<_>>());
    let before = tree.clone();
    let event: ModelEvent =
        serde_json::from_str(r#"{"op":"state","pane":"t1.pane","state":"paused"}"#).unwrap();
    tree.apply(&convert::change(&event));
    assert!(tree.stale);
    assert_eq!(tree.workspaces, before.workspaces);
}
