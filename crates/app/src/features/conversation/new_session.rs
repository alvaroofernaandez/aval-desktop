//! The new conversation screen (SessionNew): the LED at rest, the question,
//! where the agent works and three suggestions. The composer is the session's.

use aval_desktop_core::i18n::{t, t_with};
use gpui::{FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;
use crate::theme::led::{LedSize, LedState, led};

const MONO: &str = "JetBrains Mono";
const SUGGESTIONS: [(Icon, &str); 3] = [
    (Icon::MessageSquare, "conversation.new.suggestion.1"),
    (Icon::Search, "conversation.new.suggestion.2"),
    (Icon::FileText, "conversation.new.suggestion.3"),
];

/// While the agent loads a past conversation: its title, and where it ran.
pub fn resuming(
    title: &str,
    agent: &str,
    folder: &str,
    reduce: bool,
    c: &'static Colors,
) -> impl IntoElement {
    let text = t_with("conversation.resuming", &[("title", title)]);
    div()
        .id("resuming")
        .role(Role::Status)
        .aria_label(SharedString::from(text.clone()))
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .text_color(c.fg)
        .child(led(LedState::Thinking, LedSize::Lg, c, reduce))
        .child(
            div()
                .mt(px(8.))
                .max_w(px(480.))
                .truncate()
                .text_size(px(15.))
                .line_height(px(22.))
                .child(text),
        )
        .child(place(agent, folder, c))
}

/// "Claude Code in ~/code/aval".
fn place(agent: &str, folder: &str, c: &Colors) -> impl IntoElement {
    div()
        .font_family(MONO)
        .text_size(px(12.))
        .text_color(c.muted)
        .child(t_with(
            "conversation.new.where",
            &[("agent", agent), ("folder", folder)],
        ))
}

/// `on_pick` gets the text of the suggestion the person clicks.
pub fn view(
    agent: &str,
    folder: &str,
    reduce: bool,
    c: &'static Colors,
    on_pick: impl Fn(String) -> OnAnswer,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .text_color(c.fg)
        .child(led(LedState::Idle, LedSize::Lg, c, reduce))
        .child(
            div()
                .mt(px(8.))
                .text_size(px(20.))
                .line_height(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("conversation.new.title")),
        )
        .child(place(agent, folder, c))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(c.muted)
                .child(t("conversation.new.hint")),
        )
        .child(
            div()
                .w(px(480.))
                .mt(px(10.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .children(SUGGESTIONS.into_iter().enumerate().map(|(i, (icon, key))| {
                    let text = t(key);
                    div()
                        .id(("suggestion", i))
                        .role(Role::Button)
                        .aria_label(SharedString::from(text.clone()))
                        .h(px(40.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(12.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(c.border)
                        .text_size(px(13.))
                        .hover(|d| d.bg(c.hover))
                        .on_click(on_pick(text.clone()))
                        .child(icon.view(16.).text_color(c.muted))
                        .child(div().flex_1().child(text))
                        .child(Icon::ArrowRight.view(14.).text_color(c.muted))
                })),
        )
}
