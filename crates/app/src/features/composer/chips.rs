//! The chips row inside the box: the agent, the mode, and the context and cost
//! only when the agent reported usage.

use gpui::{IntoElement, Role, SharedString, div, prelude::*, px};

use super::picker_menu::brand_of;
use crate::assets::Icon;
use crate::brand::{Tone, mark};
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;

/// What the row draws; `None` hides a chip.
pub struct Chips {
    pub agent: String,
    pub agent_id: String,
    pub mode: Option<String>,
    pub context: Option<String>,
    pub cost: Option<String>,
    pub light: bool,
}

pub struct On {
    pub agent: OnAnswer,
    pub mode: OnAnswer,
}

fn chip(c: &'static Colors) -> gpui::Div {
    div()
        .h(px(28.))
        .px(px(8.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(c.fg)
}

pub fn view(s: Chips, c: &'static Colors, on: On) -> impl IntoElement {
    let logo = brand_of(&s.agent_id).map(|b| mark(b, Tone::Brand, s.light, 12.));
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            chip(c)
                .id("chip-agent")
                .role(Role::Button)
                .aria_label(SharedString::from(s.agent.clone()))
                .on_click(on.agent)
                .children(logo)
                .child(SharedString::from(s.agent))
                .child(Icon::ChevronDown.view(12.).text_color(c.muted)),
        )
        .children(s.mode.map(|m| {
            chip(c)
                .id("chip-mode")
                .role(Role::Button)
                .on_click(on.mode)
                .child(SharedString::from(m))
        }))
        .children(
            [s.context, s.cost]
                .into_iter()
                .flatten()
                .map(|t| chip(c).text_color(c.muted).child(SharedString::from(t))),
        )
}
