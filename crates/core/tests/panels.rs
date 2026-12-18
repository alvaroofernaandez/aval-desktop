//! Mermaid flowchart parser (#18): what a source becomes, and what it never
//! becomes (an error).

use aval_desktop_core::panels::{
    Block, Direction, Edge, EdgeKind, Graph, Node, Outcome, Shape, blocks, is_diagram_doc, parse,
};

fn graph(source: &str) -> Graph {
    match parse(source) {
        Outcome::Flowchart(g) => g,
        other => panic!("expected a flowchart, got {other:?}"),
    }
}

fn node(id: &str, label: &str, shape: Shape) -> Node {
    Node {
        id: id.into(),
        label: label.into(),
        shape,
    }
}

#[test]
fn parses_flowchart_nodes_and_labelled_edges() {
    let g = graph("flowchart LR\n  A[Start] -->|go| B(Mid)\n  B --> C{Ok?}\n");
    assert_eq!(g.direction, Direction::LeftRight);
    assert_eq!(
        g.nodes,
        vec![
            node("A", "Start", Shape::Rect),
            node("B", "Mid", Shape::Round),
            node("C", "Ok?", Shape::Decision),
        ]
    );
    assert_eq!(
        g.edges,
        vec![
            Edge {
                from: 0,
                to: 1,
                kind: EdgeKind::Arrow,
                label: Some("go".into())
            },
            Edge {
                from: 1,
                to: 2,
                kind: EdgeKind::Arrow,
                label: None
            },
        ]
    );
}

#[test]
fn reads_every_direction_and_the_graph_keyword() {
    assert_eq!(graph("graph TD\nA-->B").direction, Direction::TopDown);
    assert_eq!(graph("graph TB\nA-->B").direction, Direction::TopDown);
    assert_eq!(graph("flowchart BT\nA-->B").direction, Direction::BottomUp);
    assert_eq!(graph("flowchart RL\nA-->B").direction, Direction::RightLeft);
    assert_eq!(graph("flowchart\nA-->B").direction, Direction::TopDown);
}

#[test]
fn reads_the_four_edge_forms_and_chains() {
    let g = graph("flowchart TD\nA --> B --- C -.-> D ==> E");
    let kinds: Vec<_> = g.edges.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        vec![
            EdgeKind::Arrow,
            EdgeKind::Line,
            EdgeKind::Dotted,
            EdgeKind::Thick
        ]
    );
    assert_eq!(g.nodes.len(), 5);
}

#[test]
fn a_node_keeps_one_slot_and_takes_the_label_given_later() {
    let g = graph("flowchart TD\nA --> B\nA[Alpha] --> B");
    assert_eq!(g.nodes.len(), 2);
    assert_eq!(g.nodes[0].label, "Alpha");
    assert_eq!(g.edges.len(), 2);
}

#[test]
fn quoted_labels_may_hold_brackets_and_spaces() {
    let g = graph("flowchart TD\nA[\"app · vistas (UI)\"] --> B");
    assert_eq!(g.nodes[0].label, "app · vistas (UI)");
}

#[test]
fn comments_blank_lines_and_style_lines_are_skipped() {
    let g = graph("flowchart TD\n%% note\n\nA --> B\nstyle A fill:#fff\nclassDef x fill:#000\n");
    assert_eq!(g.edges.len(), 1);
}

#[test]
fn unsupported_type_is_reported_not_raised() {
    assert_eq!(parse("sequenceDiagram\nA->>B: hi"), Outcome::Unsupported);
    assert_eq!(parse("classDiagram\nclass A"), Outcome::Unsupported);
    assert_eq!(
        parse("flowchart TD\nsubgraph s\nA-->B\nend"),
        Outcome::Unsupported
    );
}

#[test]
fn syntax_error_is_reported() {
    assert_eq!(parse(""), Outcome::Syntax);
    assert_eq!(parse("flowchart TD\nA[open --> B"), Outcome::Syntax);
    assert_eq!(parse("flowchart TD\nA -->"), Outcome::Syntax);
    assert_eq!(parse("flowchart TD\nA --> |x"), Outcome::Syntax);
    assert_eq!(parse("flowchart XX\nA-->B"), Outcome::Syntax);
    assert_eq!(parse("flowchart TD\n???"), Outcome::Syntax);
}

#[test]
fn finds_mermaid_fences_with_their_lines() {
    let md = "# T\n\n```mermaid\nflowchart TD\nA-->B\n```\ntext\n```rust\nfn x() {}\n```\n~~~mermaid\ngraph LR\nC-->D\n~~~\n";
    assert_eq!(
        blocks(md),
        vec![
            Block {
                first_line: 3,
                last_line: 6,
                source: "flowchart TD\nA-->B".into()
            },
            Block {
                first_line: 11,
                last_line: 14,
                source: "graph LR\nC-->D".into()
            },
        ]
    );
}

#[test]
fn an_unclosed_fence_runs_to_the_end_of_the_file() {
    let b = blocks("```mermaid\nflowchart TD\nA-->B");
    assert_eq!(b.len(), 1);
    assert_eq!(b[0].last_line, 3);
    assert_eq!(b[0].source, "flowchart TD\nA-->B");
}

use aval_desktop_core::panels::{Pin, PinKind, Pins};

fn link(label: &str) -> Pin {
    Pin::link(label, "/w/a/src/x.rs", 7)
}

#[test]
fn a_pin_stays_until_it_is_removed() {
    let mut pins = Pins::default();
    assert!(pins.add("/w/a", link("src/x.rs:7")));
    assert!(pins.add("/w/a", Pin::line("error: boom")));
    assert!(
        !pins.add("/w/a", link("src/x.rs:7")),
        "the same pin twice is one"
    );
    let labels: Vec<&str> = pins.list("/w/a").iter().map(|p| p.label.as_str()).collect();
    assert_eq!(labels, ["src/x.rs:7", "error: boom"]);
    assert!(pins.remove("/w/a", PinKind::Link, "src/x.rs:7"));
    assert!(!pins.remove("/w/a", PinKind::Link, "src/x.rs:7"));
    assert_eq!(pins.list("/w/a").len(), 1);
}

#[test]
fn pins_round_trip_per_repo() {
    let mut pins = Pins::default();
    pins.add("/w/a", link("a.rs:1"));
    pins.add("/w/b", Pin::line("other"));
    pins.add("/w/b", Pin::row("rejects_version_2 · 0,64 s"));
    pins.add("/w/b", Pin::table("tabla · 8 filas · 3,74 s"));
    let back = Pins::from_json(Some(&pins.to_json()));
    assert!(back.invalid.is_none());
    assert_eq!(back.pins, pins);
    assert_eq!(back.pins.list("/w/a").len(), 1);
    assert_eq!(back.pins.list("/w/b").len(), 3);
    assert!(back.pins.list("/w/c").is_empty());
    let kinds: Vec<PinKind> = back.pins.list("/w/b").iter().map(|p| p.kind).collect();
    assert_eq!(kinds, [PinKind::Line, PinKind::Row, PinKind::Table]);
}

#[test]
fn a_link_pin_keeps_what_opens_it() {
    let pin = link("src/x.rs:7");
    assert_eq!(
        (pin.path.as_deref(), pin.line),
        (Some("/w/a/src/x.rs"), Some(7))
    );
    let line = Pin::line("text");
    assert_eq!((line.path, line.line), (None, None));
}

#[test]
fn invalid_pins_file_is_empty() {
    for text in [
        "",
        "not json",
        "[1,2]",
        "{\"roots\": 3}",
        "{\"roots\":{\"/a\":[{\"kind\":\"nope\"}]}}",
    ] {
        let loaded = Pins::from_json(Some(text));
        assert!(loaded.pins.list("/a").is_empty(), "{text}");
        assert!(loaded.invalid.is_some(), "{text}");
    }
    let missing = Pins::from_json(None);
    assert!(missing.invalid.is_none());
    assert_eq!(missing.pins, Pins::default());
}

#[test]
fn a_markdown_file_with_a_mermaid_block_is_a_diagram_doc() {
    let flow = "# Doc\n\n```mermaid\nflowchart LR\nA --> B\n```\n";
    assert!(is_diagram_doc("docs/architecture.md", flow));
    assert!(is_diagram_doc("/w/NOTES.Markdown", flow));
    assert!(!is_diagram_doc(
        "docs/architecture.md",
        "# Doc\n\n```rust\nfn a() {}\n```\n"
    ));
    assert!(!is_diagram_doc("src/main.rs", flow), "only Markdown files");
    assert!(!is_diagram_doc("docs/md", flow), "no extension");
}
