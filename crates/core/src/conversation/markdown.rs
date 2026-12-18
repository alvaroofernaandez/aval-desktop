//! The markdown an answer may hold: paragraphs, bold, inline code, fenced code,
//! lists and links (read as their label). Pure; the text may still be arriving.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Span {
    Text(String),
    Bold(String),
    Code(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Paragraph(Vec<Span>),
    Code {
        lang: Option<String>,
        text: String,
    },
    List {
        ordered: bool,
        items: Vec<Vec<Span>>,
    },
}

/// The marker of a list item and the text after it: `- `, `* ` or `1. `.
fn item(line: &str) -> Option<(bool, &str)> {
    let line = line.trim_start();
    if let Some(rest) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
        return Some((false, rest));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let rest = line[digits..].strip_prefix(". ")?;
    (digits > 0).then_some((true, rest))
}

/// What is open while the lines go by: a paragraph or a list, never both.
#[derive(Default)]
struct Open {
    paragraph: Vec<String>,
    list: Option<(bool, Vec<String>)>,
}

impl Open {
    fn close(&mut self, blocks: &mut Vec<Block>) {
        if !self.paragraph.is_empty() {
            blocks.push(Block::Paragraph(spans(&self.paragraph.join(" "))));
            self.paragraph.clear();
        }
        if let Some((ordered, items)) = self.list.take() {
            let items = items.iter().map(|i| spans(i)).collect();
            blocks.push(Block::List { ordered, items });
        }
    }
}

pub fn parse(src: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut open = Open::default();
    let mut lines = src.lines();
    while let Some(line) = lines.next() {
        let trimmed = line.trim();
        if let Some(info) = trimmed.strip_prefix("```") {
            open.close(&mut blocks);
            let body: Vec<&str> = lines.by_ref().take_while(|l| l.trim() != "```").collect();
            blocks.push(Block::Code {
                lang: info.split_whitespace().next().map(str::to_string),
                text: body.join("\n"),
            });
        } else if trimmed.is_empty() {
            open.close(&mut blocks);
        } else if let Some((ordered, rest)) = item(line) {
            match &mut open.list {
                Some((o, items)) if *o == ordered => items.push(rest.into()),
                _ => {
                    open.close(&mut blocks);
                    open.list = Some((ordered, vec![rest.into()]));
                }
            }
        } else if let (Some((_, items)), true) = (&mut open.list, line.starts_with(' ')) {
            if let Some(last) = items.last_mut() {
                last.push(' ');
                last.push_str(trimmed);
            }
        } else {
            if open.list.is_some() {
                open.close(&mut blocks);
            }
            open.paragraph.push(trimmed.into());
        }
    }
    open.close(&mut blocks);
    blocks
}

/// Inline marks: `code`, **bold** and [label](url), which reads as its label.
/// A mark that never closes stays as typed.
fn spans(text: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let mut plain = String::new();
    let mut rest = text;
    let push = |out: &mut Vec<Span>, plain: &mut String| {
        if !plain.is_empty() {
            out.push(Span::Text(std::mem::take(plain)));
        }
    };
    // `rest` only shrinks, so a mark that found no closer once never will: [code, bold, link].
    let mut dead = [false; 3];
    while let Some(c) = rest.chars().next() {
        let marked = if let (Some(r), false) = (rest.strip_prefix('`'), dead[0]) {
            let m = r
                .split_once('`')
                .map(|(code, r)| (Span::Code(code.into()), r));
            dead[0] = m.is_none();
            m
        } else if let (Some(r), false) = (rest.strip_prefix("**"), dead[1]) {
            let m = r.split_once("**").map(|(b, r)| (Span::Bold(b.into()), r));
            dead[1] = m.is_none();
            m
        } else if let (Some(r), false) = (rest.strip_prefix('['), dead[2]) {
            let m = r
                .split_once("](")
                .and_then(|(label, r)| Some((label, r.split_once(')')?.1)))
                .map(|(label, r)| (Span::Text(label.into()), r));
            dead[2] = m.is_none();
            m
        } else {
            None
        };
        match marked {
            // A link label joins the text around it.
            Some((Span::Text(label), r)) => {
                plain.push_str(&label);
                rest = r;
            }
            Some((span, r)) => {
                push(&mut out, &mut plain);
                out.push(span);
                rest = r;
            }
            None => {
                plain.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    push(&mut out, &mut plain);
    out
}

/// An answer and its blocks, parsed when a chunk arrives and not on every frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub blocks: Vec<Block>,
}

impl Answer {
    pub fn push(&mut self, chunk: &str) {
        self.text.push_str(chunk);
        self.blocks = parse(&self.text);
    }
}

impl From<&str> for Answer {
    fn from(text: &str) -> Self {
        let mut a = Answer::default();
        a.push(text);
        a
    }
}
