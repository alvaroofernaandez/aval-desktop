//! Keys (#8): which action a keystroke runs, the leader island and the palette.

pub mod island;
pub mod palette;
pub mod state;

use gpui::{Div, FontWeight, div, prelude::*, px};

use crate::theme::colors::Colors;

/// A key cap, as the boards draw them: `muted` unless `strong`.
pub fn kbd(text: impl Into<String>, strong: bool, c: &Colors) -> Div {
    div()
        .min_w(px(20.))
        .h(px(20.))
        .px(px(5.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(c.border)
        .bg(c.hover)
        .text_color(if strong { c.fg } else { c.muted })
        .font_family("JetBrains Mono")
        .font_weight(FontWeight::NORMAL)
        .text_size(px(11.))
        .line_height(px(11.))
        .child(text.into())
}

/// A binding such as `⌘⇧D` or `⌃Espacio a s` as key caps: a word stays in one
/// cap, a run of modifier glyphs and a key splits into one cap each.
pub fn caps(binding: &str, c: &Colors) -> Vec<Div> {
    binding
        .split_whitespace()
        .flat_map(|token| {
            let word = token.chars().any(char::is_lowercase) && token.chars().count() > 1;
            let parts: Vec<String> = if word {
                vec![token.to_string()]
            } else {
                token.chars().map(String::from).collect()
            };
            parts.into_iter().map(|p| kbd(p, false, c))
        })
        .collect()
}
