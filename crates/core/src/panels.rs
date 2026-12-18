//! Mermaid diagrams in a document panel (#18): finds fenced `mermaid` blocks
//! in Markdown and reads a flowchart into a `Graph`. Pure: no drawing, no I/O.
//! Pins: references the person keeps in the "Fijados" bar (#16).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    TopDown,
    BottomUp,
    LeftRight,
    RightLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rect,
    Round,
    Decision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    /// `-->`
    Arrow,
    /// `---`
    Line,
    /// `-.->`
    Dotted,
    /// `==>`
    Thick,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub shape: Shape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    /// Indexes into `Graph::nodes`.
    pub from: usize,
    pub to: usize,
    pub kind: EdgeKind,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    pub direction: Direction,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

/// What a Mermaid source is. Never an error: the view shows the code with a
/// note for the last two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Flowchart(Graph),
    /// A diagram type the app does not draw yet.
    Unsupported,
    /// The source could not be read.
    Syntax,
}

/// A fenced `mermaid` block of a Markdown file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// 1-based line of the opening fence and of the closing one.
    pub first_line: usize,
    pub last_line: usize,
    /// The text between the fences.
    pub source: String,
}

/// An opening or closing code fence: its character, run length and info string.
fn fence(line: &str) -> Option<(char, usize, &str)> {
    let t = line.trim_start();
    let c = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let run = t.chars().take_while(|&x| x == c).count();
    (run >= 3).then(|| (c, run, t[run..].trim()))
}

/// The fenced `mermaid` blocks of a Markdown text, in order. A fence of another
/// language hides what it holds, so a Mermaid example inside it is not a block.
pub fn blocks(markdown: &str) -> Vec<Block> {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let Some((c, run, info)) = fence(lines[i]) else {
            i += 1;
            continue;
        };
        let close = (i + 1..lines.len()).find(|&j| {
            fence(lines[j]).is_some_and(|(d, n, rest)| d == c && n >= run && rest.is_empty())
        });
        let end = close.unwrap_or(lines.len() - 1);
        if info.split_whitespace().next() == Some("mermaid") {
            let body_end = close.unwrap_or(lines.len());
            out.push(Block {
                first_line: i + 1,
                last_line: end + 1,
                source: lines[i + 1..body_end].join("\n"),
            });
        }
        i = end + 1;
    }
    out
}

/// A Markdown file (`.md` or `.markdown`) with at least one `mermaid` block:
/// a link to it opens the diagram view instead of the editor.
pub fn is_diagram_doc(path: &str, text: &str) -> bool {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str());
    let markdown =
        ext.is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
    markdown && !blocks(text).is_empty()
}

/// Reads a Mermaid source: a flowchart becomes a `Graph`; another diagram type
/// is `Unsupported`; anything unreadable is `Syntax`. Never fails otherwise.
pub fn parse(source: &str) -> Outcome {
    let mut lines = source
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("%%"));
    let Some(header) = lines.next() else {
        return Outcome::Syntax;
    };
    let mut words = header.split_whitespace();
    let kind = words.next().unwrap_or_default();
    if kind != "flowchart" && kind != "graph" {
        let named = kind.starts_with(|c: char| c.is_ascii_alphabetic());
        return if named {
            Outcome::Unsupported
        } else {
            Outcome::Syntax
        };
    }
    let direction = match (words.next(), words.next()) {
        (None | Some("TD" | "TB"), None) => Direction::TopDown,
        (Some("BT"), None) => Direction::BottomUp,
        (Some("LR"), None) => Direction::LeftRight,
        (Some("RL"), None) => Direction::RightLeft,
        _ => return Outcome::Syntax,
    };
    let mut graph = Graph {
        direction,
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    for line in lines {
        let first = line.split_whitespace().next().unwrap_or_default();
        match first {
            "subgraph" | "end" => return Outcome::Unsupported,
            "style" | "classDef" | "class" | "linkStyle" | "click" => continue,
            _ => {}
        }
        if statement(line, &mut graph).is_none() {
            return Outcome::Syntax;
        }
    }
    Outcome::Flowchart(graph)
}

/// One line: `node (edge node)*`. `None` is a syntax error.
fn statement(line: &str, graph: &mut Graph) -> Option<()> {
    let mut cur = Cursor {
        chars: line.chars().collect(),
        at: 0,
    };
    let mut from = cur.node(graph)?;
    loop {
        cur.skip_space();
        cur.eat(';');
        cur.skip_space();
        if cur.done() {
            return Some(());
        }
        let kind = cur.operator()?;
        cur.skip_space();
        let label = if cur.eat('|') {
            let text = cur.until('|')?;
            Some(text.trim().to_string()).filter(|t| !t.is_empty())
        } else {
            None
        };
        let to = cur.node(graph)?;
        graph.edges.push(Edge {
            from,
            to,
            kind,
            label,
        });
        from = to;
    }
}

struct Cursor {
    chars: Vec<char>,
    at: usize,
}

impl Cursor {
    fn done(&self) -> bool {
        self.at >= self.chars.len()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        let hit = self.peek() == Some(c);
        self.at += usize::from(hit);
        hit
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    fn starts_with(&self, s: &str) -> bool {
        s.chars()
            .enumerate()
            .all(|(k, c)| self.chars.get(self.at + k) == Some(&c))
    }

    /// The text up to `close` (consumed), or `None` when it never comes.
    fn until(&mut self, close: char) -> Option<String> {
        let len = self.chars[self.at..].iter().position(|&c| c == close)?;
        let text = self.chars[self.at..self.at + len].iter().collect();
        self.at += len + 1;
        Some(text)
    }

    fn operator(&mut self) -> Option<EdgeKind> {
        let (op, kind) = [
            ("-.->", EdgeKind::Dotted),
            ("-->", EdgeKind::Arrow),
            ("---", EdgeKind::Line),
            ("==>", EdgeKind::Thick),
        ]
        .into_iter()
        .find(|(op, _)| self.starts_with(op))?;
        self.at += op.len();
        Some(kind)
    }

    /// `id`, `id[text]`, `id(text)` or `id{text}`; the text may be quoted.
    fn node(&mut self, graph: &mut Graph) -> Option<usize> {
        self.skip_space();
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.at += 1;
        }
        if self.at == start {
            return None;
        }
        let id: String = self.chars[start..self.at].iter().collect();
        let shaped = match self.peek() {
            Some('[') => Some((Shape::Rect, ']')),
            Some('(') => Some((Shape::Round, ')')),
            Some('{') => Some((Shape::Decision, '}')),
            _ => None,
        };
        let shaped = match shaped {
            Some((shape, close)) => {
                self.at += 1;
                let text = if self.eat('"') {
                    let text = self.until('"')?;
                    self.eat(close).then_some(text)?
                } else {
                    self.until(close)?
                };
                Some((shape, text.trim().to_string()))
            }
            None => None,
        };
        Some(graph.node(id, shaped))
    }
}

impl Graph {
    /// The slot of `id`; a shape and label given now replace the earlier ones.
    fn node(&mut self, id: String, shaped: Option<(Shape, String)>) -> usize {
        let at = match self.nodes.iter().position(|n| n.id == id) {
            Some(at) => at,
            None => {
                self.nodes.push(Node {
                    label: id.clone(),
                    id,
                    shape: Shape::Rect,
                });
                self.nodes.len() - 1
            }
        };
        if let Some((shape, label)) = shaped {
            let n = &mut self.nodes[at];
            n.shape = shape;
            if !label.is_empty() {
                n.label = label;
            }
        }
        at
    }
}

mod layout;
pub mod table;
pub use layout::{Layout, Metrics, Point, Rect, Route, layout};

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PinKind {
    Link,
    Line,
    Row,
    Table,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    pub kind: PinKind,
    pub label: String,
    pub path: Option<String>,
    pub line: Option<u32>,
}

impl Pin {
    pub fn link(label: &str, path: &str, line: u32) -> Pin {
        Pin {
            kind: PinKind::Link,
            label: label.into(),
            path: Some(path.into()),
            line: Some(line),
        }
    }
    pub fn line(label: &str) -> Pin {
        Pin {
            kind: PinKind::Line,
            label: label.into(),
            path: None,
            line: None,
        }
    }
    pub fn row(label: &str) -> Pin {
        Pin {
            kind: PinKind::Row,
            label: label.into(),
            path: None,
            line: None,
        }
    }
    pub fn table(label: &str) -> Pin {
        Pin {
            kind: PinKind::Table,
            label: label.into(),
            path: None,
            line: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pins {
    #[serde(default)]
    roots: BTreeMap<String, Vec<Pin>>,
}

pub struct Loaded {
    pub pins: Pins,
    pub invalid: Option<String>,
}

impl Pins {
    /// Pins `pin` under repo `root`; false when it is already there.
    pub fn add(&mut self, root: &str, pin: Pin) -> bool {
        let list = self.roots.entry(root.to_string()).or_default();
        if list
            .iter()
            .any(|p| p.kind == pin.kind && p.label == pin.label)
        {
            return false;
        }
        list.push(pin);
        true
    }

    /// "Quitar": false when there was no such pin.
    pub fn remove(&mut self, root: &str, kind: PinKind, label: &str) -> bool {
        let Some(list) = self.roots.get_mut(root) else {
            return false;
        };
        let before = list.len();
        list.retain(|p| !(p.kind == kind && p.label == label));
        let removed = list.len() != before;
        if list.is_empty() {
            self.roots.remove(root);
        }
        removed
    }

    /// The pins of `root`, oldest first.
    pub fn list(&self, root: &str) -> &[Pin] {
        self.roots.get(root).map_or(&[], Vec::as_slice)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// `None` is a missing file. An invalid one gives no pins and says why, so
    /// the app leaves the file as it is.
    pub fn from_json(text: Option<&str>) -> Loaded {
        let Some(text) = text else {
            return Loaded {
                pins: Pins::default(),
                invalid: None,
            };
        };
        match serde_json::from_str::<Pins>(text) {
            Ok(pins) => Loaded {
                pins,
                invalid: None,
            },
            Err(why) => Loaded {
                pins: Pins::default(),
                invalid: Some(why.to_string()),
            },
        }
    }
}
