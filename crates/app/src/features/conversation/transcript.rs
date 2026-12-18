//! The transcript as Transcript.dc.html draws it: 680 px column, the user's
//! bubble on the right, thought, step and group lines, the answer, the turn
//! footer, notices, receipts and command cards. Markdown and edit cards come later.

use aval_desktop_core::conversation::turn::{duration, group_elapsed, group_summary, kind_key};
use aval_desktop_core::conversation::{Footer, Item, Line, Step, StepKind, StepState, Transcript};
use aval_desktop_core::i18n::t;
use gpui::{AnyElement, Div, IntoElement, Role, SharedString, Stateful, div, prelude::*, px};

use super::{command_card, edit_card, notice};
use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;
use crate::theme::led::{LedSize, LedState, led};

/// The column the board draws (also the permission card's width).
pub const COLUMN: f32 = 680.;
const MONO: &str = "JetBrains Mono";

fn icon(kind: StepKind) -> Icon {
    match kind {
        StepKind::Read => Icon::FileText,
        StepKind::Search | StepKind::Fetch => Icon::Search,
        StepKind::Execute => Icon::SquareTerminal,
        StepKind::Think => Icon::Sparkle,
        _ => Icon::Bot,
    }
}

/// The accessible name of a step: its kind, then its title.
pub fn step_label(step: &Step) -> String {
    let kind =
        aval_desktop_core::i18n::t(&format!("conversation.kind.{}", kind_key(step.call.kind)));
    format!("{kind}: {}", step.call.title)
}

/// `now` is the session clock in ms; `open` gives the click that opens a terminal
/// in the workspace, or none when it cannot.
pub fn view(
    transcript: &Transcript,
    now: u64,
    open: impl Fn(&str) -> Option<OnAnswer>,
    reduce: bool,
    c: &'static Colors,
) -> Stateful<Div> {
    div()
        .id("log")
        .role(Role::Log)
        .aria_label(SharedString::from(t("conversation.log")))
        .w(px(COLUMN))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(16.))
        .children(transcript.lines().into_iter().map(|line| match line {
            Line::Item(Item::Command(card)) => {
                command_card::view(card, now, open(&card.terminal), reduce, c)
            }
            Line::Item(item) => item_view(item, reduce, c),
            Line::Group(steps) => group(&steps, c),
            Line::Edit(step) => match &step.edit {
                Some(card) => edit_card::view(card, c),
                None => step_row(step, c),
            },
        }))
}

fn row(c: &'static Colors) -> Div {
    div()
        .min_h(px(28.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(c.muted)
}

fn item_view(item: &Item, reduce: bool, c: &'static Colors) -> AnyElement {
    match item {
        Item::User(text) => div()
            .flex()
            .flex_col()
            .items_end()
            .child(
                div()
                    .max_w(px(560.))
                    .py(px(10.))
                    .px(px(14.))
                    .rounded_tl(px(16.))
                    .rounded_tr(px(16.))
                    .rounded_bl(px(16.))
                    .rounded_br(px(6.))
                    .bg(c.raised)
                    .border_1()
                    .border_color(c.border)
                    .text_size(px(14.))
                    .line_height(px(22.))
                    .text_color(c.fg)
                    .child(text.clone()),
            )
            .into_any_element(),
        Item::Thought { started, ended, .. } => {
            let label = aval_desktop_core::conversation::turn::thought_label(*started, *ended);
            match ended {
                None => row(c)
                    .child(led(LedState::Thinking, LedSize::Sm, c, reduce))
                    .child(label)
                    .into_any_element(),
                Some(_) => row(c).italic().child(label).into_any_element(),
            }
        }
        Item::Step(step) => step_row(step, c),
        // `view` draws it: the card needs the clock and the workspace.
        Item::Command(_) => div().into_any_element(),
        Item::Answer(answer) => div()
            .text_size(px(14.))
            .line_height(px(22.))
            .text_color(c.fg)
            .child(answer.text.clone())
            .into_any_element(),
        Item::Footer(f) => footer(f, c),
        Item::Notice(n) => notice::view(n, c).into_any_element(),
        Item::Receipt(choice) => row(c)
            .child(Icon::Check.view(14.).text_color(c.ok))
            .child(choice.receipt())
            .into_any_element(),
    }
}

fn step_row(step: &Step, c: &'static Colors) -> AnyElement {
    let failed = step.call.state == StepState::Failed;
    row(c)
        .id(SharedString::from(format!("step-{}", step.call.id)))
        .role(Role::ListItem)
        .aria_label(SharedString::from(step_label(step)))
        .when(failed, |d| d.text_color(c.fail))
        .child(icon(step.call.kind).view(14.))
        .child(step.call.title.clone())
        .when_some(step.ended, |d, end| {
            d.child(mono(duration(end.saturating_sub(step.started)), c))
        })
        .into_any_element()
}

fn mono(text: String, c: &'static Colors) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(12.))
        .text_color(c.muted)
        .child(text)
}

fn group(steps: &[&Step], c: &'static Colors) -> AnyElement {
    row(c)
        .child(icon(steps[0].call.kind).view(14.))
        .child(group_summary(steps))
        .child(mono(duration(group_elapsed(steps)), c))
        .into_any_element()
}

fn footer(f: &Footer, c: &'static Colors) -> AnyElement {
    row(c)
        .child(div().text_color(c.fg).child(f.title()))
        .when(f.files > 0, |d| {
            d.child(
                div()
                    .font_family(MONO)
                    .text_size(px(12.))
                    .text_color(c.ok)
                    .child(format!("+{}", f.added)),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(12.))
                    .text_color(c.fail)
                    .child(format!("−{}", f.removed)),
            )
        })
        .child(mono(duration(f.elapsed_ms), c))
        .into_any_element()
}
