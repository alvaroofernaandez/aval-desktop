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

const SUBSCRIBED: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@sub", "method": "subscribe", "params": {"replay": true}}}
{"send": {"id": "@sub", "result": {}}}
{"send": {"event": "model.changed", "change": {"op": "tab", "workspace": "bg", "tab": "t2.tab", "pane": "t2.pane", "name": "true", "terminal": {"id": "t2", "cwd": "/", "command": ["true"]}}}}
{"send": {"event": "model.changed", "change": {"op": "state", "pane": "t2.pane", "state": "alive"}}}
"#;

const REQUESTS: &str = r#"
{"recv": {"id": "@hello", "method": "hello"}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@ls", "method": "ls"}}
{"send": {"id": "@ls", "result": [{"id": "t1", "command": ["zsh"], "cwd": "/", "state": "alive", "exit_code": 0}]}}
{"recv": {"id": "@agents", "method": "agents"}}
{"send": {"id": "@agents", "result": []}}
{"recv": {"id": "@focus", "method": "focus", "params": {"focused": true}}}
{"send": {"id": "@focus", "result": {}}}
"#;

#[test]
fn follow_builds_the_tree_until_the_stream_ends() {
    use aval_desktop::features::workspace::link::follow;
    use aval_desktop_core::workspace::State;
    use aval_desktop_protocol::fake::{FakeCore, Script};
    use aval_desktop_protocol::link::startup;

    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(
        dir.path(),
        vec![
            Script::parse("subscribed", SUBSCRIBED).unwrap(),
            Script::parse("requests", REQUESTS).unwrap(),
        ],
    )
    .unwrap();
    let session = startup(core.socket(), &[], true).unwrap();
    let mut trees = Vec::new();
    follow(session, |tree| trees.push(tree));
    core.finish().unwrap();

    assert_eq!(trees.len(), 3, "after ls and after each change");
    let tabs: Vec<_> = trees[2].workspaces[0]
        .tabs
        .iter()
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(tabs, ["t1.tab", "t2.tab"]);
    assert_eq!(
        trees[2].workspaces[0].tabs[1].panes["t2.pane"].state,
        State::Alive
    );
    assert!(!trees[2].stale);
}

/// While the link is down the tree stays, marked stale until `ls` returns.
#[test]
fn a_lost_link_marks_the_tree_stale() {
    use aval_desktop::features::workspace::link::{Update, Workspace};
    use aval_desktop_protocol::link::LinkState;
    use std::time::Duration;

    let ls: Vec<TerminalInfo> = serde_json::from_str(
        r#"[{"id":"t1","command":["zsh"],"cwd":"/","state":"alive","exit_code":0}]"#,
    )
    .unwrap();
    let tree = Tree::from_ls(&ls.iter().map(convert::listed).collect::<Vec<_>>());
    let mut workspace = Workspace::default();
    workspace.on(Update::Tree(tree.clone()));
    for lost in [
        LinkState::Reconnecting {
            retry_in: Duration::from_secs(1),
        },
        LinkState::Connecting,
        LinkState::Ready,
    ] {
        workspace.on(Update::Link(lost.clone()));
        assert_eq!(workspace.link, lost);
        assert!(workspace.tree.stale, "{lost:?}");
        assert_eq!(workspace.tree.workspaces, tree.workspaces);
    }
    workspace.on(Update::Tree(tree));
    assert!(!workspace.tree.stale);
}

/// G1's fields reach the tree's own change: the gate reads `seq`, a split names
/// its `target` and `dir`. A direction core does not know is none.
#[test]
fn a_change_keeps_its_seq_target_and_direction() {
    let event: ModelEvent = serde_json::from_str(
        r#"{"seq":7,"op":"split","target":"t1.pane","pane":"t2.pane","dir":"column"}"#,
    )
    .unwrap();
    let change = convert::change(&event);
    assert_eq!(change.seq, 7);
    assert_eq!(change.target.as_deref(), Some("t1.pane"));
    assert_eq!(change.dir, Some(aval_desktop_core::workspace::Dir::Column));
    let odd: ModelEvent = serde_json::from_str(r#"{"op":"move","dir":"diagonal"}"#).unwrap();
    assert_eq!(convert::change(&odd).dir, None);
}
