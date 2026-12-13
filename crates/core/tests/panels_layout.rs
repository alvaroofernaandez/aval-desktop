//! Layered layout of a flowchart (#18).

use aval_desktop_core::panels::{Layout, Metrics, Outcome, Rect, layout, parse};

const M: Metrics = Metrics {
    char_w: 8.0,
    line_h: 16.0,
    pad_x: 10.0,
    pad_y: 6.0,
    rank_gap: 40.0,
    node_gap: 20.0,
};

fn laid(source: &str) -> Layout {
    match parse(source) {
        Outcome::Flowchart(g) => layout(&g, &M),
        other => panic!("expected a flowchart, got {other:?}"),
    }
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

#[test]
fn layout_places_lr_left_to_right() {
    let l = laid("flowchart LR\nA-->B-->C");
    let [a, b, c] = [l.nodes[0], l.nodes[1], l.nodes[2]];
    assert!(a.x + a.w < b.x && b.x + b.w < c.x, "{a:?} {b:?} {c:?}");
    assert_eq!(a.y + a.h / 2.0, b.y + b.h / 2.0, "same row");
}

#[test]
fn layout_places_td_top_to_bottom() {
    let l = laid("flowchart TD\nA-->B-->C");
    let [a, b, c] = [l.nodes[0], l.nodes[1], l.nodes[2]];
    assert!(a.y + a.h < b.y && b.y + b.h < c.y);
    assert_eq!(a.x + a.w / 2.0, b.x + b.w / 2.0, "same column");
}

#[test]
fn rl_and_bt_run_the_other_way() {
    let l = laid("flowchart RL\nA-->B");
    assert!(l.nodes[1].x + l.nodes[1].w < l.nodes[0].x);
    let l = laid("flowchart BT\nA-->B");
    assert!(l.nodes[1].y + l.nodes[1].h < l.nodes[0].y);
}

#[test]
fn nodes_of_one_rank_do_not_overlap() {
    let l = laid("flowchart TD\nA-->B\nA-->C\nA-->D");
    for i in 1..4 {
        for j in i + 1..4 {
            assert!(!overlap(&l.nodes[i], &l.nodes[j]), "{i} and {j}");
        }
    }
    assert_eq!(l.nodes[1].y, l.nodes[2].y, "same rank");
}

#[test]
fn a_node_box_grows_with_its_label() {
    let l = laid("flowchart LR\nA[x] --> B[a much longer label]");
    assert_eq!(l.nodes[0].w, 8.0 + 20.0);
    assert_eq!(l.nodes[0].h, 16.0 + 12.0);
    assert!(l.nodes[1].w > l.nodes[0].w);
}

#[test]
fn a_cycle_still_gets_a_layout() {
    let l = laid("flowchart LR\nA-->B-->C-->A");
    let [a, b, c] = [l.nodes[0], l.nodes[1], l.nodes[2]];
    assert!(a.x < b.x && b.x < c.x, "the back edge does not rank");
    assert_eq!(l.routes.len(), 3);
}

#[test]
fn a_node_with_no_edges_sits_in_the_first_rank() {
    let l = laid("flowchart LR\nA-->B\nZ");
    assert_eq!(l.nodes[2].x, l.nodes[0].x);
    assert!(!overlap(&l.nodes[2], &l.nodes[0]));
}

#[test]
fn a_route_runs_border_to_border() {
    let l = laid("flowchart LR\nA-->|go|B");
    let (a, b) = (l.nodes[0], l.nodes[1]);
    let pts = &l.routes[0].points;
    assert_eq!(pts.first().unwrap().x, a.x + a.w);
    assert_eq!(pts.last().unwrap().x, b.x);
    let mid = l.routes[0].label_at;
    assert!(mid.x > a.x + a.w && mid.x < b.x);
}

#[test]
fn the_size_holds_every_node() {
    let l = laid("flowchart TD\nA-->B\nA-->C\nC-->D");
    for n in &l.nodes {
        assert!(n.x >= 0.0 && n.y >= 0.0);
        assert!(n.x + n.w <= l.width && n.y + n.h <= l.height, "{n:?}");
    }
}

#[test]
fn a_decision_box_is_roomier_than_a_rectangle_with_the_same_label() {
    let l = laid("flowchart LR\nA[same] --> B{same}");
    assert!(l.nodes[1].w > l.nodes[0].w, "{:?}", l.nodes);
    assert!(l.nodes[1].h > l.nodes[0].h, "{:?}", l.nodes);
}
