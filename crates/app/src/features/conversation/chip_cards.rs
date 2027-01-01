//! The cards the chips open (#42, design/canvas/SessionChips.dc.html): one at a
//! time, over its chip.

use aval_desktop_core::conversation::chips::Job;
use aval_desktop_core::conversation::command::Phase;
use aval_desktop_core::i18n::t;
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, IntoElement, Role, SharedString, div,
    prelude::*, px,
};

use super::command_card::spinner;
use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;
use crate::theme::motion::{MOTION, POP_RISE};

const MONO: &str = "JetBrains Mono";
/// The chip and the 8 px between it and its card.
const LIFT: f32 = 36.;
/// A longer list scrolls: eight processes.
const MAX_LIST: f32 = 320.;

/// One process: its row, its start as "14:31", and what shows its output if anything can.
pub struct Process {
    pub job: Job,
    pub at: String,
    pub open: Option<OnAnswer>,
}

/// "Procesos en segundo plano", newest first.
pub fn processes(rows: Vec<Process>, reduce: bool, c: &'static Colors) -> AnyElement {
    let rows = rows.into_iter().enumerate();
    card(
        460.,
        t("conversation.chips.processes.title"),
        t("conversation.chips.processes.subtitle"),
        rows.map(|(i, p)| process(i, p, reduce, c).into_any_element())
            .collect(),
        reduce,
        c,
    )
}

fn card(
    width: f32,
    title: String,
    subtitle: String,
    rows: Vec<AnyElement>,
    reduce: bool,
    c: &'static Colors,
) -> AnyElement {
    let title = SharedString::from(title);
    div()
        .id("chip-card")
        .role(Role::Dialog)
        .aria_label(title.clone())
        .absolute()
        .occlude()
        .w(px(width))
        .p(px(6.))
        .flex()
        .flex_col()
        .rounded(px(12.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .shadow_lg()
        .text_color(c.fg)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::NORMAL)
        .child(
            div()
                .h(px(44.))
                .flex_none()
                .px(px(8.))
                .pt(px(4.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(div().text_color(c.muted).child(subtitle)),
        )
        .child(
            div()
                .id("chip-card-rows")
                .max_h(px(MAX_LIST))
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .children(rows),
        )
        .with_animation(
            "chip-card-pop",
            Animation::new(MOTION.pop.duration(false)),
            move |card, t| {
                let t = if reduce {
                    1.
                } else {
                    MOTION.pop.easing.apply(t)
                };
                card.opacity(t.min(1.))
                    .bottom(px(LIFT - POP_RISE * (1. - t)))
            },
        )
        .into_any_element()
}

fn process(i: usize, p: Process, reduce: bool, c: &'static Colors) -> impl IntoElement {
    let job = p.job;
    let (sign, color) = match job.phase {
        Phase::Working => (spinner(14., reduce, c), c.muted),
        Phase::Done => (Icon::Check.view(14.).text_color(c.ok), c.ok),
        Phase::Failed => (Icon::X.view(14.).text_color(c.fail), c.fail),
        Phase::Stopped => (Icon::X.view(14.).text_color(c.muted), c.muted),
    };
    let row = div()
        .id(("chip-card-process", i))
        .aria_label(SharedString::from(job.aria(p.open.is_some())))
        .group("chip-card-row")
        .h(px(40.))
        .flex_none()
        .px(px(8.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(sign)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(MONO)
                .child(SharedString::from(job.command)),
        )
        .child(
            div()
                .font_family(MONO)
                .text_size(px(11.))
                .text_color(c.muted)
                .child(SharedString::from(p.at)),
        )
        .child(
            div()
                .w(px(128.))
                .flex_none()
                .flex()
                .justify_end()
                .items_baseline()
                .gap(px(6.))
                .whitespace_nowrap()
                .child(div().text_color(color).child(SharedString::from(job.state)))
                .children(job.code.map(|code| {
                    div()
                        .font_family(MONO)
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .text_color(c.muted)
                        .child(SharedString::from(code))
                })),
        )
        .child(
            div()
                .size(px(12.))
                .flex_none()
                .opacity(0.)
                .when(p.open.is_some(), |d| {
                    d.group_hover("chip-card-row", |s| s.opacity(1.))
                })
                .child(Icon::ArrowRight.view(12.)),
        );
    match p.open {
        Some(open) => row
            .role(Role::Button)
            .cursor_pointer()
            .hover(|d| d.bg(c.hover))
            .on_click(open),
        None => row.role(Role::ListItem),
    }
}
