//! An answer as formatted text (Transcript board, "Respuesta del agente"):
//! paragraphs with bold and inline code, fenced code blocks, lists. Links read
//! as their label. Syntax colours, the path and the copy actions come later.

use aval_desktop_core::conversation::markdown::{Block, Span};
use gpui::{
    AnyElement, Font, FontWeight, IntoElement, SharedString, StyledText, TextRun, div, font,
    prelude::*, px,
};

use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";
const BODY: &str = "Inter";

/// The spans as one wrapping text: runs carry the weight, family and background.
/// A run cannot change the size, so inline code is 14 px where the board has 13.
fn text(spans: &[Span], c: &'static Colors) -> StyledText {
    let mut out = String::new();
    let mut runs = Vec::new();
    for span in spans {
        let (s, face, bg) = match span {
            Span::Text(s) => (s, font(BODY), None),
            Span::Bold(s) => (
                s,
                Font {
                    weight: FontWeight::SEMIBOLD,
                    ..font(BODY)
                },
                None,
            ),
            Span::Code(s) => (s, font(MONO), Some(c.sel.into())),
        };
        out.push_str(s);
        runs.push(TextRun {
            len: s.len(),
            font: face,
            color: c.fg.into(),
            background_color: bg,
            underline: None,
            strikethrough: None,
        });
    }
    StyledText::new(out).with_runs(runs)
}

fn block(b: &Block, c: &'static Colors) -> AnyElement {
    match b {
        Block::Paragraph(spans) => div().child(text(spans, c)).into_any_element(),
        Block::List { ordered, items } => div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .children(items.iter().enumerate().map(|(i, item)| {
                let mark = if *ordered {
                    format!("{}.", i + 1)
                } else {
                    "•".into()
                };
                div()
                    .flex()
                    .gap(px(8.))
                    .child(div().w(px(20.)).flex_none().text_color(c.muted).child(mark))
                    .child(div().flex_1().child(text(item, c)))
            }))
            .into_any_element(),
        Block::Code { lang, text } => {
            let header = lang.as_ref().map(|lang| {
                div()
                    .h(px(33.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(10.))
                    .border_b_1()
                    .border_color(c.border)
                    .child(
                        div()
                            .h(px(20.))
                            .px(px(8.))
                            .flex()
                            .items_center()
                            .rounded(px(10.))
                            .bg(c.sel)
                            .text_size(px(12.))
                            .child(SharedString::from(label(lang))),
                    )
            });
            div()
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(10.))
                .border_1()
                .border_color(c.border)
                .children(header)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .py(px(10.))
                        .px(px(14.))
                        .bg(c.raised)
                        .font_family(MONO)
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .children(text.lines().map(|l| {
                            div()
                                .h(px(20.))
                                .flex_none()
                                .whitespace_nowrap()
                                .child(l.to_string())
                        })),
                )
                .into_any_element()
        }
    }
}

/// "rust" as "Rust".
fn label(lang: &str) -> String {
    let mut chars = lang.chars();
    chars
        .next()
        .map(|f| f.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

pub fn view(blocks: &[Block], c: &'static Colors) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .text_size(px(14.))
        .line_height(px(22.))
        .text_color(c.fg)
        .children(blocks.iter().map(|b| block(b, c)))
        .into_any_element()
}
