//! What one helper was asked, its steps and how it ended, beside the conversation
//! (#39, design/canvas/Subagents.dc.html, scene `activity`).

use aval_desktop_core::conversation::helpers::{Activity, HelperState};
use aval_desktop_core::conversation::{Step, StepState};
use aval_desktop_core::i18n::t;
use gpui::{
    AnyElement, Div, FontWeight, IntoElement, Role, SharedString, Stateful, div, prelude::*, px,
};

use super::transcript::{icon, step_label};
use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;
use crate::theme::led::{LedSize, LedState, led};
use crate::theme::motion::pulse;

pub const WIDTH: f32 = 260.;

/// `now` is the session clock in ms, `at` the clock of what pulses.
pub fn view(
    activity: &Activity,
    now: u64,
    at: Option<u64>,
    back: OnAnswer,
    reduce: bool,
    c: &'static Colors,
) -> Stateful<Div> {
    let helper = &activity.helper;
    let name = SharedString::from(helper.name.clone());
    let sign = match helper.state {
        HelperState::Working => LedState::Tool,
        HelperState::WaitsForYou => LedState::Waiting,
        HelperState::Done => LedState::Done,
        HelperState::Failed => LedState::Error,
        HelperState::Pending | HelperState::Stopped => LedState::Idle,
    };
    div()
        .id("helper-activity")
        .role(Role::Complementary)
        .aria_label(name.clone())
        .w(px(WIDTH))
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .border_l_1()
        .border_color(c.border)
        .text_size(px(12.))
        .line_height(px(18.))
        .child(
            div()
                .h(px(36.))
                .flex_none()
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .id("helper-activity-back")
                        .role(Role::Button)
                        .aria_label(t("conversation.helper.activity.back"))
                        .size(px(28.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .hover(|d| d.bg(c.hover))
                        .on_click(back)
                        .child(Icon::ChevronLeft.view(16.).text_color(c.muted)),
                )
                .child(led(sign, LedSize::Sm, c, reduce))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family("JetBrains Mono")
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                ),
        )
        .child(
            div()
                .h(px(24.))
                .flex_none()
                .px(px(12.))
                .flex()
                .items_center()
                .text_color(c.muted)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(SharedString::from(activity.meta(now))),
                ),
        )
        .child(
            div()
                .id("helper-activity-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(12.))
                .py(px(10.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .children(activity.prompt.map(|prompt| {
                    section("conversation.helper.activity.prompt", c).child(text(prompt))
                }))
                .child(steps(activity, at, c))
                .children(result(activity, c)),
        )
}

fn section(title: &str, c: &'static Colors) -> Div {
    div().flex_none().flex().flex_col().gap(px(6.)).child(
        div()
            .text_size(px(11.))
            .line_height(px(16.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(c.muted)
            .child(t(title)),
    )
}

fn text(text: &str) -> Div {
    div().w_full().child(SharedString::from(text.to_string()))
}

fn steps(activity: &Activity, at: Option<u64>, c: &'static Colors) -> Div {
    let section = section("conversation.helper.activity.steps", c);
    if activity.steps.is_empty() {
        let none = t("conversation.helper.activity.none");
        return section.child(text(&none).text_color(c.muted));
    }
    section.children(activity.steps.iter().map(|s| step(s, at, c)))
}

fn step(step: &Step, at: Option<u64>, c: &'static Colors) -> AnyElement {
    let color = match step.call.state {
        StepState::Working => c.fg,
        StepState::Failed => c.fail,
        _ => c.muted,
    };
    let sign = icon(step.call.kind).view(12.).text_color(color);
    div()
        .id(SharedString::from(format!("activity-{}", step.call.id)))
        .role(Role::ListItem)
        .aria_label(SharedString::from(step_label(step)))
        .h(px(20.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_color(color)
        .child(
            div()
                .flex_none()
                .when(step.call.state == StepState::Working, |d| {
                    d.opacity(pulse(at))
                })
                .child(sign),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(step.call.title.clone())),
        )
        .into_any_element()
}

/// Nothing when it ended without one: the agent did not say.
fn result(activity: &Activity, c: &'static Colors) -> Option<Div> {
    let title = "conversation.helper.activity.result";
    match activity.result {
        Some(result) => Some(section(title, c).child(text(result))),
        None if activity.helper.state.running() => {
            let wait = t("conversation.helper.activity.wait");
            Some(section(title, c).child(text(&wait).text_color(c.muted)))
        }
        None => None,
    }
}
