//! Mermaid flowchart parser (#18): what a source becomes, and what it never
//! becomes (an error).

use aval_desktop_core::panels::{
    Block, Direction, Edge, EdgeKind, Graph, Node, Outcome, Shape, blocks, parse,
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
