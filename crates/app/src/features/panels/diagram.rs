//! The Mermaid view of a Markdown file (Mermaid board): each fenced block is
//! drawn with native strokes in the theme colours, with its code one key away.
//! Read only; the file is read again every second and redrawn when it changed.
//! Enter asks the owner to open the file in the editor, Esc to close the view.

use std::path::PathBuf;
use std::time::Duration;

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::panels::{
    Block, EdgeKind, Layout, Metrics, Outcome, Point, Rect, Shape, blocks, layout, parse,
};
use aval_desktop_core::settings::Theme;
use gpui::{
    App, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, PathBuilder, Render, Rgba, Window, canvas, div, point, prelude::*, px,
};

use crate::theme::colors::Colors;
use crate::theme::palette;

/// Node boxes: the UI font at 13 px is about 7 px a character.
const METRICS: Metrics = Metrics {
    char_w: 7.,
    line_h: 18.,
    pad_x: 14.,
    pad_y: 8.,
    rank_gap: 48.,
    node_gap: 24.,
};
const ARROW: f32 = 8.;
const POLL: Duration = Duration::from_secs(1);

struct Diagram {
    block: Block,
    /// `None` for a block shown as text with a note.
    drawing: Option<(aval_desktop_core::panels::Graph, Layout)>,
    note: Option<&'static str>,
}

fn read(markdown: &str) -> Vec<Diagram> {
    blocks(markdown)
        .into_iter()
        .map(|block| match parse(&block.source) {
            Outcome::Flowchart(graph) => {
                let placed = layout(&graph, &METRICS);
                Diagram {
                    block,
                    drawing: Some((graph, placed)),
                    note: None,
                }
            }
            Outcome::Unsupported => Diagram {
                block,
                drawing: None,
                note: Some("panels.mermaid.unsupported"),
            },
            Outcome::Syntax => Diagram {
                block,
                drawing: None,
                note: Some("panels.mermaid.syntax"),
            },
        })
        .collect()
}

/// What the view asks its owner for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagramEvent {
    /// Esc: the view is done.
    Close,
    /// Enter: open the file in the editor at `line` (1-based), the first block.
    Edit { path: PathBuf, line: u32 },
}

impl EventEmitter<DiagramEvent> for DiagramView {}

pub struct DiagramView {
    path: PathBuf,
    text: String,
    diagrams: Vec<Diagram>,
    show_code: bool,
    theme: Theme,
    focus: FocusHandle,
}

impl Focusable for DiagramView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DiagramView {
    pub fn new(path: PathBuf, theme: Theme, cx: &mut Context<Self>) -> Self {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                if this.update(cx, |view, cx| view.refresh(cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        DiagramView {
            diagrams: read(&text),
            path,
            text,
            show_code: true,
            theme,
            focus: cx.focus_handle(),
        }
    }

    /// The owner calls this when it shows the view, so `s` and `y` reach it.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus, cx);
    }

    /// The file shown.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Blocks found in the file.
    pub fn blocks(&self) -> usize {
        self.diagrams.len()
    }

    /// Blocks drawn as a diagram (not shown as text with a note).
    pub fn drawn(&self) -> usize {
        self.diagrams.iter().filter(|d| d.drawing.is_some()).count()
    }

    pub fn code_shown(&self) -> bool {
        self.show_code
    }

    /// Reads the file again; true when the drawing changed.
    pub fn refresh(&mut self, cx: &mut Context<Self>) -> bool {
        let Ok(text) = std::fs::read_to_string(&self.path) else {
            return false;
        };
        if text == self.text {
            return false;
        }
        self.diagrams = read(&text);
        self.text = text;
        cx.notify();
        true
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let m = event.keystroke.modifiers;
        if m.platform || m.control || m.alt {
            return;
        }
        match event.keystroke.key.as_str() {
            "s" => self.show_code = !self.show_code,
            "y" => {
                let code: Vec<&str> = self.diagrams.iter().map(|d| &*d.block.source).collect();
                cx.write_to_clipboard(ClipboardItem::new_string(code.join("\n\n")));
            }
            "escape" => return cx.emit(DiagramEvent::Close),
            "enter" => {
                let first = self.diagrams.first().map_or(1, |d| d.block.first_line);
                return cx.emit(DiagramEvent::Edit {
                    path: self.path.clone(),
                    line: u32::try_from(first).unwrap_or(1),
                });
            }
            _ => return,
        }
        cx.notify();
    }
}

fn at(origin: gpui::Point<gpui::Pixels>, p: Point) -> gpui::Point<gpui::Pixels> {
    point(origin.x + px(p.x), origin.y + px(p.y))
}

fn stroke(window: &mut Window, builder: PathBuilder, color: Rgba) {
    if let Ok(path) = builder.build() {
        window.paint_path(path, color);
    }
}

/// Edges, arrow heads and decision diamonds, in the ink of the theme.
fn strokes(
    graph: &aval_desktop_core::panels::Graph,
    placed: &Layout,
    c: &Colors,
) -> impl IntoElement {
    let kinds: Vec<EdgeKind> = graph.edges.iter().map(|e| e.kind).collect();
    let routes = placed.routes.clone();
    let diamonds: Vec<Rect> = graph
        .nodes
        .iter()
        .zip(&placed.nodes)
        .filter(|(n, _)| n.shape == Shape::Decision)
        .map(|(_, r)| *r)
        .collect();
    let (ink, edge) = (c.fg, c.muted);
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let o = bounds.origin;
            for r in &diamonds {
                let (cx, cy) = (r.x + r.w / 2., r.y + r.h / 2.);
                let mut b = PathBuilder::stroke(px(1.));
                b.move_to(at(o, Point { x: cx, y: r.y }));
                for p in [(r.x + r.w, cy), (cx, r.y + r.h), (r.x, cy), (cx, r.y)] {
                    b.line_to(at(o, Point { x: p.0, y: p.1 }));
                }
                stroke(window, b, ink);
            }
            for (route, kind) in routes.iter().zip(&kinds) {
                let width = if *kind == EdgeKind::Thick { 2.5 } else { 1. };
                let mut b = PathBuilder::stroke(px(width));
                if *kind == EdgeKind::Dotted {
                    b = b.dash_array(&[px(4.), px(3.)]);
                }
                let Some((first, rest)) = route.points.split_first() else {
                    continue;
                };
                b.move_to(at(o, *first));
                for p in rest {
                    b.line_to(at(o, *p));
                }
                stroke(window, b, edge);
                if *kind == EdgeKind::Line || route.points.len() < 2 {
                    continue;
                }
                let (from, to) = (
                    route.points[route.points.len() - 2],
                    route.points[route.points.len() - 1],
                );
                let angle = (to.y - from.y).atan2(to.x - from.x);
                let mut head = PathBuilder::stroke(px(width));
                for side in [2.6f32, -2.6] {
                    head.move_to(at(o, to));
                    let a = angle + side;
                    head.line_to(at(
                        o,
                        Point {
                            x: to.x + ARROW * a.cos(),
                            y: to.y + ARROW * a.sin(),
                        },
                    ));
                }
                stroke(window, head, edge);
            }
        },
    )
    .absolute()
    .size_full()
}

fn drawing(graph: &aval_desktop_core::panels::Graph, placed: &Layout, c: &Colors) -> gpui::Div {
    let mut area = div()
        .relative()
        .w(px(placed.width))
        .h(px(placed.height))
        .child(strokes(graph, placed, c));
    for (node, r) in graph.nodes.iter().zip(&placed.nodes) {
        let mut b = div()
            .absolute()
            .left(px(r.x))
            .top(px(r.y))
            .w(px(r.w))
            .h(px(r.h))
            .flex()
            .items_center()
            .justify_center()
            .text_color(c.fg)
            .child(node.label.clone());
        b = match node.shape {
            Shape::Rect => b.border_1().border_color(c.strong).rounded(px(4.)),
            Shape::Round => b.border_1().border_color(c.strong).rounded(px(r.h / 2.)),
            Shape::Decision => b,
        };
        area = area.child(b);
    }
    for (edge, route) in graph.edges.iter().zip(&placed.routes) {
        let Some(label) = edge.label.as_ref() else {
            continue;
        };
        let w = label.chars().count() as f32 * METRICS.char_w + 8.;
        area = area.child(
            div()
                .absolute()
                .left(px(route.label_at.x - w / 2.))
                .top(px(route.label_at.y - METRICS.line_h / 2.))
                .w(px(w))
                .h(px(METRICS.line_h))
                .flex()
                .justify_center()
                .bg(c.panel)
                .text_size(px(12.))
                .text_color(c.muted)
                .child(label.clone()),
        );
    }
    area
}

fn code(block: &Block, c: &Colors) -> gpui::Div {
    let (first, last) = (block.first_line.to_string(), block.last_line.to_string());
    div()
        .border_t_1()
        .border_color(c.border)
        .p(px(12.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(div().text_size(px(12.)).text_color(c.muted).child(t_with(
            "panels.mermaid.code_head",
            &[("first", &first), ("last", &last)],
        )))
        .child(
            div()
                .font_family("JetBrains Mono")
                .text_size(px(12.))
                .text_color(c.fg)
                .child(block.source.clone()),
        )
}

fn key_hint(label: String, key: &str, c: &Colors) -> gpui::Div {
    div()
        .flex()
        .gap(px(6.))
        .text_color(c.muted)
        .child(label)
        .child(
            div()
                .font_family("JetBrains Mono")
                .text_color(c.fg)
                .child(key.to_string()),
        )
}

impl Render for DiagramView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let toggle = t(if self.show_code {
            "panels.mermaid.hide_code"
        } else {
            "panels.mermaid.show_code"
        });
        let path = self.path.display().to_string();
        let mut body = div().flex().flex_col().gap(px(12.));
        for d in &self.diagrams {
            let mut panel = div().flex().flex_col();
            let text_only = d.drawing.is_none();
            if let Some((graph, placed)) = &d.drawing {
                panel = panel
                    .child(
                        div()
                            .p(px(12.))
                            .overflow_hidden()
                            .child(drawing(graph, placed, c)),
                    )
                    .child(
                        div()
                            .px(px(12.))
                            .pb(px(8.))
                            .text_size(px(12.))
                            .text_color(c.muted)
                            .child(t("panels.mermaid.note")),
                    );
            }
            if let Some(note) = d.note {
                panel = panel.child(div().p(px(12.)).text_color(c.muted).child(t(note)));
            }
            if self.show_code || text_only {
                panel = panel.child(code(&d.block, c));
            }
            body = body.child(
                div()
                    .border_1()
                    .border_color(c.border)
                    .rounded(px(12.))
                    .bg(c.panel)
                    .child(panel),
            );
        }
        div()
            .id("mermaid")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .size_full()
            .overflow_y_scroll()
            .bg(c.win)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(13.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t("panels.mermaid.title")),
                    )
                    .child(div().flex_1())
                    .child(key_hint(toggle, "s", c))
                    .child(key_hint(t("panels.mermaid.copy_code"), "y", c)),
            )
            .child(body)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(t_with("panels.mermaid.footer", &[("path", &path)])),
            )
            .child(
                div()
                    .flex()
                    .gap(px(16.))
                    .text_size(px(12.))
                    .child(key_hint(
                        t("panels.mermaid.edit_hint"),
                        &t("panels.mermaid.enter_key"),
                        c,
                    ))
                    .child(key_hint(
                        t("panels.mermaid.close_hint"),
                        &t("keys.glyph.esc"),
                        c,
                    )),
            )
    }
}
