//! The chips row inside the box: the agent and the mode at the left, the context and
//! the cost at the right, only when the agent reported usage.

use aval_desktop_core::conversation::chips::Level;
use gpui::{FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use super::picker_menu::brand_of;
use super::ring;
use crate::assets::Icon;
use crate::brand::{Tone, mark};
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;

/// What the row draws; `None` hides a chip.
pub struct Chips {
    pub agent: String,
    pub agent_id: String,
    pub mode: Option<String>,
    /// How full the conversation is, 0 to 100.
    pub context: Option<(u32, Level)>,
    /// The ring's card shows.
    pub context_open: bool,
    pub cost: Option<String>,
    pub light: bool,
}

pub struct On {
    pub agent: OnAnswer,
    pub mode: OnAnswer,
    pub context: OnAnswer,
}

fn chip() -> gpui::Div {
    div()
        .h(px(28.))
        .px(px(8.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .line_height(px(16.))
}

/// The chips at the left; `open` marks the agent's while its menu is up.
pub fn view(
    s: &Chips,
    open: bool,
    c: &'static Colors,
    agent: OnAnswer,
    mode: OnAnswer,
) -> impl IntoElement {
    let logo = brand_of(&s.agent_id).map(|b| mark(b, Tone::Brand, s.light, 12.));
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            chip()
                .id("chip-agent")
                .role(Role::Button)
                .aria_label(SharedString::from(s.agent.clone()))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.fg)
                .when(open, |d| d.bg(c.sel))
                .on_click(agent)
                .children(logo)
                .child(SharedString::from(s.agent.clone()))
                .child(Icon::ChevronDown.view(12.).text_color(c.muted)),
        )
        .children(s.mode.clone().map(|m| {
            chip()
                .id("chip-mode")
                .role(Role::Button)
                .text_color(c.muted)
                .on_click(mode)
                .child(Icon::Shield.view(14.))
                .child(SharedString::from(m))
        }))
}

/// The context and the cost, beside Enviar.
pub fn usage(s: &Chips, c: &'static Colors, context: OnAnswer) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .font_family("JetBrains Mono")
        .text_color(c.muted)
        .text_size(px(12.))
        .children(
            s.context
                .map(|(n, level)| ring::view(n, level, s.context_open, c, context)),
        )
        .children(s.cost.clone().map(SharedString::from))
}
