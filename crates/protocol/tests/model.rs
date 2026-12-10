//! G1: the `model` snapshot and the pane, tab and workspace calls (aval
//! `docs/core-protocol.md`, "The model").

use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::*;
use serde_json::{Value, json};

fn wire<R: Request>(r: &R) -> Value {
    serde_json::to_value(r).unwrap()
}

#[test]
fn the_g1_methods_have_core_names() {
    assert_eq!(ModelSnapshot::METHOD, "model");
    assert_eq!(PaneSplit::METHOD, "pane.split");
    assert_eq!(PaneClose::METHOD, "pane.close");
    assert_eq!(PaneMove::METHOD, "pane.move");
    assert_eq!(PaneResize::METHOD, "pane.resize");
    assert_eq!(WorkspaceNew::METHOD, "workspace.new");
    assert_eq!(WorkspaceRename::METHOD, "workspace.rename");
    assert_eq!(TabNew::METHOD, "tab.new");
    assert_eq!(TabRename::METHOD, "tab.rename");
}

#[test]
fn a_split_carries_what_it_has_and_nothing_else() {
    let bare = PaneSplit {
        pane: "t1.pane".into(),
        dir: Dir::Row,
        cwd: None,
        command: None,
        restart: false,
        size: None,
    };
    assert_eq!(wire(&bare), json!({"pane": "t1.pane", "dir": "row"}));
    let full = PaneSplit {
        dir: Dir::Column,
        cwd: Some("/w".into()),
        command: Some(vec!["zsh".into()]),
        restart: true,
        size: CellSize::new(80, 24),
        ..bare
    };
    assert_eq!(
        wire(&full),
        json!({"pane": "t1.pane", "dir": "column", "cwd": "/w", "command": ["zsh"],
            "restart": true, "cols": 80, "rows": 24})
    );
}

#[test]
fn close_move_and_resize_params() {
    let close = PaneClose {
        pane: "t1.pane".into(),
        children: false,
    };
    assert_eq!(wire(&close), json!({"pane": "t1.pane"}));
    let close = PaneClose {
        children: true,
        ..close
    };
    assert_eq!(wire(&close), json!({"pane": "t1.pane", "children": true}));
    let mv = PaneMove {
        pane: "t3.pane".into(),
        target: "t1.pane".into(),
        dir: Dir::Column,
    };
    assert_eq!(
        wire(&mv),
        json!({"pane": "t3.pane", "target": "t1.pane", "dir": "column"})
    );
    let grow = PaneResize {
        pane: "t1.pane".into(),
        dir: Dir::Row,
        delta: -100,
    };
    assert_eq!(
        wire(&grow),
        json!({"pane": "t1.pane", "dir": "row", "delta": -100})
    );
}

#[test]
fn tabs_and_workspaces() {
    let tab = TabNew {
        workspace: "w2".into(),
        name: None,
        cwd: "/w".into(),
        command: None,
        restart: true,
        size: CellSize::new(100, 30),
    };
    assert_eq!(
        wire(&tab),
        json!({"workspace": "w2", "cwd": "/w", "restart": true, "cols": 100, "rows": 30})
    );
    assert_eq!(
        wire(&WorkspaceNew {
            id: None,
            name: "api".into()
        }),
        json!({"name": "api"})
    );
    assert_eq!(
        wire(&WorkspaceRename {
            id: "w2".into(),
            name: "backend".into()
        }),
        json!({"id": "w2", "name": "backend"})
    );
    assert_eq!(
        wire(&TabRename {
            id: "t3.tab".into(),
            name: "build".into()
        }),
        json!({"id": "t3.tab", "name": "build"})
    );
}

#[test]
fn results_decode() {
    let split: PaneSplitResult =
        serde_json::from_value(json!({"pane": "t2.pane", "terminal": "t2"})).unwrap();
    assert_eq!(
        (split.pane.as_str(), split.terminal.as_str()),
        ("t2.pane", "t2")
    );
    let tab: TabNewResult =
        serde_json::from_value(json!({"tab": "t3.tab", "pane": "t3.pane", "terminal": "t3"}))
            .unwrap();
    assert_eq!(tab.tab, "t3.tab");
    let model: ModelResult = serde_json::from_value(json!({"seq": 41, "workspaces": []})).unwrap();
    assert_eq!(model.seq, 41);
}

#[test]
fn a_change_carries_its_seq() {
    let got: Event = serde_json::from_value(json!({"event": "model.changed",
        "change": {"seq": 42, "op": "split", "target": "t1.pane", "pane": "t2.pane", "dir": "row"}}))
    .unwrap();
    let Event::ModelChanged { change } = got else {
        panic!("{got:?}")
    };
    assert_eq!(change.seq, 42);
    assert_eq!(change.target.as_deref(), Some("t1.pane"));
    assert_eq!(change.dir.as_deref(), Some("row"));
}
