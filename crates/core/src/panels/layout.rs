//! Layered layout of a flowchart (#18): ranks by longest path, order inside a
//! rank by the mean position of the predecessors, then plain coordinates.
//! Pure: sizes come from `Metrics`, not from a font.

use super::{Direction, Graph, Node, Shape};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// An edge as a polyline from the border of one node to the border of the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub points: Vec<Point>,
    /// Where the edge label is centred.
    pub label_at: Point,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// One box per `Graph::nodes`, same order.
    pub nodes: Vec<Rect>,
    /// One route per `Graph::edges`, same order.
    pub routes: Vec<Route>,
    pub width: f32,
    pub height: f32,
}

/// The measures a node box is built from, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub char_w: f32,
    pub line_h: f32,
    pub pad_x: f32,
    pub pad_y: f32,
    /// Space between two ranks and between two nodes of a rank.
    pub rank_gap: f32,
    pub node_gap: f32,
}

/// The box of a node: its label on one line plus the padding; a decision is
/// drawn as a diamond, which needs half as much again around the text.
fn size(node: &Node, m: &Metrics) -> (f32, f32) {
    let chars = node.label.chars().count() as f32;
    let (w, h) = (chars * m.char_w + 2.0 * m.pad_x, m.line_h + 2.0 * m.pad_y);
    match node.shape {
        Shape::Decision => (w * 1.5, h * 1.5),
        Shape::Rect | Shape::Round => (w, h),
    }
}

/// The edges a rank can follow: no self-loop, no edge that closes a cycle.
fn forward_edges(graph: &Graph) -> Vec<(usize, usize)> {
    let n = graph.nodes.len();
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for e in graph.edges.iter().filter(|e| e.from != e.to) {
        out[e.from].push(e.to);
    }
    // 0 unseen, 1 on the DFS path, 2 done. An edge to a node on the path closes a cycle.
    let mut state = vec![0u8; n];
    let mut back = std::collections::HashSet::new();
    for root in 0..n {
        if state[root] != 0 {
            continue;
        }
        state[root] = 1;
        let mut stack = vec![(root, 0usize)];
        while let Some(&(v, k)) = stack.last() {
            if let Some(&w) = out[v].get(k) {
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
                match state[w] {
                    0 => {
                        state[w] = 1;
                        stack.push((w, 0));
                    }
                    1 => {
                        back.insert((v, w));
                    }
                    _ => {}
                }
            } else {
                state[v] = 2;
                stack.pop();
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    graph
        .edges
        .iter()
        .map(|e| (e.from, e.to))
        .filter(|p| p.0 != p.1 && !back.contains(p) && seen.insert(*p))
        .collect()
}

/// Longest-path rank of every node over the forward edges.
fn ranks(n: usize, edges: &[(usize, usize)]) -> Vec<usize> {
    let mut indeg = vec![0usize; n];
    for &(_, to) in edges {
        indeg[to] += 1;
    }
    let mut rank = vec![0usize; n];
    let mut ready: Vec<usize> = (0..n).filter(|&v| indeg[v] == 0).collect();
    while let Some(v) = ready.pop() {
        for &(from, to) in edges {
            if from == v {
                rank[to] = rank[to].max(rank[v] + 1);
                indeg[to] -= 1;
                if indeg[to] == 0 {
                    ready.push(to);
                }
            }
        }
    }
    rank
}

/// Nodes of each rank, ordered by the mean position of their predecessors.
fn orders(rank: &[usize], edges: &[(usize, usize)]) -> Vec<Vec<usize>> {
    let depth = rank.iter().max().map_or(0, |m| m + 1);
    let mut rows: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for (v, &r) in rank.iter().enumerate() {
        rows[r].push(v);
    }
    let mut at = vec![0f32; rank.len()];
    for row in &rows {
        for (k, &v) in row.iter().enumerate() {
            at[v] = k as f32;
        }
    }
    for row in rows.iter_mut().skip(1) {
        let key = |v: usize| {
            let preds: Vec<f32> = edges.iter().filter(|e| e.1 == v).map(|e| at[e.0]).collect();
            if preds.is_empty() {
                at[v]
            } else {
                preds.iter().sum::<f32>() / preds.len() as f32
            }
        };
        let mut keyed: Vec<(f32, usize)> = row.iter().map(|&v| (key(v), v)).collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
        *row = keyed.into_iter().map(|(_, v)| v).collect();
        for (k, &v) in row.iter().enumerate() {
            at[v] = k as f32;
        }
    }
    rows
}

/// Where the ray from the centre of `r` towards `to` leaves the box.
fn border(r: &Rect, to: Point) -> Point {
    let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let (dx, dy) = (to.x - cx, to.y - cy);
    let (hw, hh) = (r.w / 2.0, r.h / 2.0);
    if dx == 0.0 && dy == 0.0 {
        return Point { x: cx, y: cy };
    }
    if dx.abs() * hh >= dy.abs() * hw {
        let t = hw / dx.abs();
        Point {
            x: cx + hw.copysign(dx),
            y: cy + dy * t,
        }
    } else {
        let t = hh / dy.abs();
        Point {
            x: cx + dx * t,
            y: cy + hh.copysign(dy),
        }
    }
}

fn centre(r: &Rect) -> Point {
    Point {
        x: r.x + r.w / 2.0,
        y: r.y + r.h / 2.0,
    }
}

pub fn layout(graph: &Graph, m: &Metrics) -> Layout {
    let edges = forward_edges(graph);
    let rank = ranks(graph.nodes.len(), &edges);
    let rows = orders(&rank, &edges);
    let horizontal = matches!(graph.direction, Direction::LeftRight | Direction::RightLeft);
    let reversed = matches!(graph.direction, Direction::BottomUp | Direction::RightLeft);
    let sizes: Vec<(f32, f32)> = graph.nodes.iter().map(|n| size(n, m)).collect();
    // (extent along the ranks, extent across them)
    let ext = |v: usize| {
        let (w, h) = sizes[v];
        if horizontal { (w, h) } else { (h, w) }
    };
    let across = |row: &[usize]| {
        row.iter().map(|&v| ext(v).1).sum::<f32>() + m.node_gap * row.len().saturating_sub(1) as f32
    };
    let widest = rows.iter().map(|r| across(r)).fold(0.0, f32::max);
    let mut main_start = 0.0;
    let mut pos = vec![(0.0f32, 0.0f32); graph.nodes.len()];
    for row in &rows {
        let band = row.iter().map(|&v| ext(v).0).fold(0.0, f32::max);
        let mut cross = (widest - across(row)) / 2.0;
        for &v in row {
            let (main_ext, cross_ext) = ext(v);
            pos[v] = (main_start + (band - main_ext) / 2.0, cross);
            cross += cross_ext + m.node_gap;
        }
        main_start += band + m.rank_gap;
    }
    let total_main = (main_start - m.rank_gap).max(0.0);
    let nodes: Vec<Rect> = (0..graph.nodes.len())
        .map(|v| {
            let (w, h) = sizes[v];
            let (mut main, cross) = pos[v];
            if reversed {
                main = total_main - main - ext(v).0;
            }
            if horizontal {
                Rect {
                    x: main,
                    y: cross,
                    w,
                    h,
                }
            } else {
                Rect {
                    x: cross,
                    y: main,
                    w,
                    h,
                }
            }
        })
        .collect();
    let routes = graph
        .edges
        .iter()
        .map(|e| route(&nodes[e.from], &nodes[e.to], e.from == e.to))
        .collect();
    let (width, height) = nodes.iter().fold((0.0f32, 0.0f32), |(w, h), r| {
        (w.max(r.x + r.w), h.max(r.y + r.h))
    });
    Layout {
        nodes,
        routes,
        width,
        height,
    }
}

fn route(from: &Rect, to: &Rect, looped: bool) -> Route {
    if looped {
        let x = from.x + from.w;
        let points = vec![
            Point {
                x,
                y: from.y + from.h / 4.0,
            },
            Point {
                x,
                y: from.y + from.h * 3.0 / 4.0,
            },
        ];
        let label_at = Point {
            x,
            y: from.y + from.h / 2.0,
        };
        return Route { points, label_at };
    }
    let a = border(from, centre(to));
    let b = border(to, centre(from));
    let label_at = Point {
        x: (a.x + b.x) / 2.0,
        y: (a.y + b.y) / 2.0,
    };
    Route {
        points: vec![a, b],
        label_at,
    }
}
