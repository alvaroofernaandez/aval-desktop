//! The cards the chips open (#42, design/canvas/SessionChips.dc.html): one at a
//! time, over its chip.

use std::path::Path;

use aval_desktop_core::conversation::changed::{Group, Row};
use aval_desktop_core::conversation::chips::Job;
use aval_desktop_core::conversation::command::Phase;
use aval_desktop_core::conversation::helpers::{Helper, HelperState, summary};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    Animation, AnimationExt, AnyElement, Div, FontWeight, IntoElement, Role, ScrollHandle,
    SharedString, Stateful, div, prelude::*, px,
};

use super::command_card::spinner;
use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;
use crate::theme::motion::{MOTION, POP_RISE, pulse};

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
    let rows = rows.map(|(i, p)| process(i, p, reduce, c).into_any_element());
    let parts = Parts {
        width: 460.,
        title: t("conversation.chips.processes.title"),
        total: None,
        subtitle: t("conversation.chips.processes.subtitle"),
        list: None,
        rows: rows.collect(),
        footer: None,
    };
    card(parts, reduce, c)
}

/// "Cambios en esta conversación", by copy of the project. `at` is when the agent
/// finished, as "14:32"; `open` shows the review of a file, or of everything.
pub fn changes(
    groups: &[Group],
    at: Option<String>,
    reduce: bool,
    c: &'static Colors,
    open: impl Fn(Option<&Path>) -> OnAnswer,
) -> AnyElement {
    let files = || groups.iter().flat_map(|g| &g.rows);
    let (added, removed) = files().fold((0, 0), |(a, r), f| (a + f.added, r + f.removed));
    let n = files().count();
    let key = match n {
        1 => "conversation.chips.changes.files.one",
        _ => "conversation.chips.changes.files.other",
    };
    let count = t_with(key, &[("n", &n.to_string())]);
    let subtitle = match at {
        Some(at) => t_with(
            "conversation.chips.changes.updated",
            &[("files", &count), ("time", &at)],
        ),
        None => count,
    };
    let mut rows = Vec::new();
    for group in groups {
        rows.push(head(group, c).into_any_element());
        for row in &group.rows {
            let id = rows.len();
            rows.push(file(id, row, open(Some(&row.file)), c).into_any_element());
        }
    }
    let parts = Parts {
        width: 440.,
        title: t("conversation.chips.changes.title"),
        total: Some(
            mono(12., 16.)
                .flex()
                .gap(px(7.))
                .child(div().text_color(c.ok).child(format!("+{added}")))
                .child(div().text_color(c.fail).child(format!("−{removed}")))
                .into_any_element(),
        ),
        subtitle,
        list: None,
        rows,
        footer: Some(footer(open(None), c).into_any_element()),
    };
    card(parts, reduce, c)
}

/// The helpers of this turn, with the row Enter opens and how far they are scrolled;
/// `open` shows the activity of the one with that id.
pub fn helpers(
    helpers: &[Helper],
    (chosen, scroll): (Option<usize>, &ScrollHandle),
    at: Option<u64>,
    reduce: bool,
    c: &'static Colors,
    open: impl Fn(&str) -> OnAnswer,
) -> AnyElement {
    let rows = helpers
        .iter()
        .enumerate()
        .map(|(i, h)| helper(i, h, chosen == Some(i), at, open(&h.id), c).into_any_element());
    let parts = Parts {
        width: 440.,
        title: t("conversation.chips.helpers"),
        total: None,
        subtitle: summary(helpers),
        list: Some(scroll),
        rows: rows.collect(),
        footer: None,
    };
    card(parts, reduce, c)
}

fn helper(
    i: usize,
    h: &Helper,
    chosen: bool,
    at: Option<u64>,
    open: OnAnswer,
    c: &'static Colors,
) -> impl IntoElement {
    let (dot, line) = match h.state {
        HelperState::Working => (c.fg, c.muted),
        HelperState::WaitsForYou => (c.warn, c.warn),
        HelperState::Done => (c.ok, c.muted),
        HelperState::Failed => (c.fail, c.fail),
        HelperState::Pending | HelperState::Stopped => (c.muted, c.muted),
    };
    let says = h.line();
    div()
        .id(("chip-card-helper", i))
        .role(Role::ListBoxOption)
        .aria_selected(chosen)
        .aria_label(SharedString::from(format!("{}. {says}", h.name)))
        .h(px(48.))
        .flex_none()
        .px(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .map(|d| match chosen {
            true => d.bg(c.sel),
            false => d.hover(|d| d.bg(c.hover)),
        })
        .on_click(open)
        .flex()
        .flex_col()
        .justify_center()
        .gap(px(2.))
        .child(
            div()
                .h(px(18.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .size(px(7.))
                        .flex_none()
                        .rounded_full()
                        .bg(dot)
                        .when(h.state == HelperState::Working, |d| d.opacity(pulse(at))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(h.name.clone())),
                ),
        )
        .child(
            div()
                .pl(px(15.))
                .truncate()
                .text_color(line)
                .child(SharedString::from(says)),
        )
}

pub(super) fn mono(size: f32, line: f32) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(size))
        .line_height(px(line))
}

fn head(group: &Group, c: &'static Colors) -> impl IntoElement {
    div()
        .h(px(28.))
        .flex_none()
        .px(px(8.))
        .pb(px(6.))
        .flex()
        .items_end()
        .gap(px(6.))
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(c.muted)
        .child(
            mono(11., 14.)
                .min_w_0()
                .truncate()
                .child(SharedString::from(group.name.clone())),
        )
        .child(
            div()
                .flex_none()
                .child(SharedString::from(format!("· {}", group.place))),
        )
}

fn file(id: usize, row: &Row, open: OnAnswer, c: &'static Colors) -> impl IntoElement {
    let count = |text: String, color| mono(12., 16.).flex_none().text_color(color).child(text);
    div()
        .id(("chip-card-file", id))
        .role(Role::Button)
        .aria_label(SharedString::from(row.aria()))
        .group("chip-card-row")
        .h(px(32.))
        .flex_none()
        .px(px(8.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .hover(|d| d.bg(c.hover))
        .on_click(open)
        .child(Icon::FileDiff.view(14.).text_color(c.muted))
        .child(
            // A long folder is cut, never the name.
            mono(12., 16.)
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(c.muted)
                        .child(SharedString::from(row.dir.clone())),
                )
                .child(
                    div()
                        .flex_none()
                        .child(SharedString::from(row.name.clone())),
                ),
        )
        .child(count(format!("+{}", row.added), c.ok))
        .child(
            count(format!("−{}", row.removed), c.fail)
                .min_w(px(28.))
                .text_right(),
        )
        .child(arrow(true))
}

/// Says on hover that the row opens something.
fn arrow(opens: bool) -> Div {
    div()
        .size(px(12.))
        .flex_none()
        .opacity(0.)
        .when(opens, |d| d.group_hover("chip-card-row", |s| s.opacity(1.)))
        .child(Icon::ArrowRight.view(12.))
}

fn footer(open: OnAnswer, c: &'static Colors) -> impl IntoElement {
    div()
        .flex_none()
        .mt(px(6.))
        .mx(px(-6.))
        .border_t_1()
        .border_color(c.border)
        .child(
            div()
                .h(px(40.))
                .pt(px(6.))
                .pl(px(14.))
                .pr(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .whitespace_nowrap()
                .child(
                    div()
                        .text_color(c.muted)
                        .child(t("conversation.chips.changes.hint")),
                )
                .child(
                    div()
                        .id("chip-card-all")
                        .role(Role::Button)
                        .aria_label(t("conversation.chips.changes.all"))
                        .h(px(28.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(px(8.))
                        .border_1()
                        .border_color(c.border)
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .hover(|d| d.bg(c.hover))
                        .on_click(open)
                        .child(t("conversation.chips.changes.all")),
                ),
        )
}

struct Parts<'a> {
    width: f32,
    title: String,
    /// At the end of the title's line.
    total: Option<AnyElement>,
    subtitle: String,
    /// The scroll of rows the arrows choose from.
    list: Option<&'a ScrollHandle>,
    rows: Vec<AnyElement>,
    footer: Option<AnyElement>,
}

/// The panel a card is drawn on.
pub(super) fn shell(
    title: impl Into<SharedString>,
    width: f32,
    pad: f32,
    c: &'static Colors,
) -> Stateful<Div> {
    div()
        .id("chip-card")
        .role(Role::Dialog)
        .aria_label(title.into())
        .absolute()
        .occlude()
        .w(px(width))
        .p(px(pad))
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
}

/// Shows `card` with its bottom `lift` px over the bottom of its parent.
pub(super) fn pop(card: Stateful<Div>, lift: f32, reduce: bool) -> AnyElement {
    card.with_animation(
        "chip-card-pop",
        Animation::new(MOTION.pop.duration(false)),
        move |card, t| {
            let t = if reduce {
                1.
            } else {
                MOTION.pop.easing.apply(t)
            };
            card.opacity(t.min(1.))
                .bottom(px(lift - POP_RISE * (1. - t)))
        },
    )
    .into_any_element()
}

fn card(parts: Parts, reduce: bool, c: &'static Colors) -> AnyElement {
    let title = SharedString::from(parts.title);
    let card = shell(title.clone(), parts.width, 6., c)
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
                        .flex()
                        .justify_between()
                        .items_baseline()
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .children(parts.total),
                )
                .child(div().text_color(c.muted).child(parts.subtitle)),
        )
        .child(
            div()
                .id("chip-card-rows")
                .max_h(px(MAX_LIST))
                .flex()
                .flex_col()
                .overflow_y_scroll()
                .when_some(parts.list, |d, scroll| {
                    d.role(Role::ListBox).track_scroll(scroll)
                })
                .children(parts.rows),
        )
        .children(parts.footer);
    pop(card, LIFT, reduce)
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
        .child(arrow(p.open.is_some()));
    match p.open {
        Some(open) => row
            .role(Role::Button)
            .cursor_pointer()
            .hover(|d| d.bg(c.hover))
            .on_click(open),
        None => row.role(Role::ListItem),
    }
}
