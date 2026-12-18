//! The docked decision card: it sits over the bottom of the pane whose agent
//! is blocked (DecisionQueue board). Pending it asks; after an answer it is a
//! receipt; if the agent left `blocked` it says it was already answered.

use aval_desktop_core::decisions::{AnswerButton, CardView, Choice, Face};
use gpui::{
    AnyElement, App, ClickEvent, Div, FontWeight, IntoElement, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::assets::Icon;
use crate::features::workspace::titlebar::{Control, unavailable};
use crate::theme::colors::Colors;
use crate::theme::led::{LedSize, LedState, led};

/// The card's widest size in px; narrower panes take their width less the margin.
pub const MAX_WIDTH: f32 = 680.;
/// The gap between the card and the pane's edges.
pub const MARGIN: f32 = 16.;
/// The warn bar on the card's left edge.
const BAR: f32 = 3.;

/// What a click on an answer button does.
pub type OnAnswer = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The card in its dock: centred, at most `MAX_WIDTH` wide.
pub fn dock(
    view: &CardView,
    reduce: bool,
    c: &'static Colors,
    press: impl Fn(Choice) -> OnAnswer,
) -> Div {
    dock_with(view, None, reduce, c, press)
}

/// The card in its dock with `body` (an agent form's fields) over the buttons.
pub fn dock_with(
    view: &CardView,
    body: Option<AnyElement>,
    reduce: bool,
    c: &'static Colors,
    press: impl Fn(Choice) -> OnAnswer,
) -> Div {
    div()
        .absolute()
        .left(px(MARGIN))
        .right(px(MARGIN))
        .bottom(px(MARGIN))
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(MAX_WIDTH))
                .child(card_with(view, body, reduce, c, press)),
        )
}

pub fn card(
    view: &CardView,
    reduce: bool,
    c: &'static Colors,
    press: impl Fn(Choice) -> OnAnswer,
) -> AnyElement {
    card_with(view, None, reduce, c, press)
}

fn card_with(
    view: &CardView,
    body: Option<AnyElement>,
    reduce: bool,
    c: &'static Colors,
    press: impl Fn(Choice) -> OnAnswer,
) -> AnyElement {
    match view.face {
        Face::Pending => pending(view, body, reduce, c, press).into_any_element(),
        Face::Receipt { ok } => receipt(view, ok, c).into_any_element(),
        Face::Stale => receipt_row(view, Icon::TriangleAlert, c.warn, c).into_any_element(),
    }
}

fn pending(
    view: &CardView,
    body: Option<AnyElement>,
    reduce: bool,
    c: &'static Colors,
    press: impl Fn(Choice) -> OnAnswer,
) -> Div {
    let right = view.status.clone().unwrap_or_else(|| view.age.clone());
    div()
        .relative()
        .overflow_hidden()
        .flex()
        .flex_col()
        .gap(px(8.))
        .py(px(14.))
        .px(px(16.))
        .rounded(px(12.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .text_color(c.fg)
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(px(BAR))
                .bg(c.warn),
        )
        .child(
            div()
                .h(px(24.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(led(LedState::Waiting, LedSize::Sm, c, reduce))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label(view.agent.clone())),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(c.muted)
                        .child(label(view.led.clone())),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(12.))
                        .child(label(right)),
                ),
        )
        .child(
            div()
                .text_size(px(14.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(view.headline.clone()),
        )
        .children(view.why.clone().map(|why| {
            div()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(c.muted)
                .child(why)
        }))
        .children(view.tool_label.clone().map(|text| {
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .text_color(c.muted)
                .child(text)
        }))
        .children(view.tool.clone().map(|tool| {
            div()
                .py(px(8.))
                .px(px(12.))
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .bg(c.panel)
                .font_family("JetBrains Mono")
                .text_size(px(12.))
                .line_height(px(18.))
                .child(
                    div()
                        .flex()
                        .gap(px(0.))
                        .child(div().text_color(c.muted).child("$ "))
                        .child(tool),
                )
        }))
        .children(view.risk.clone().map(|risk| {
            div()
                .flex()
                .items_start()
                .gap(px(6.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(c.warn)
                .child(Icon::TriangleAlert.view(14.).mt(px(3.)).text_color(c.warn))
                .child(risk)
        }))
        .children(body)
        .children(view.note.clone().map(|note| {
            div()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(c.muted)
                .child(note)
        }))
        .child(
            div()
                .pt(px(4.))
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .children(view.buttons.iter().enumerate().map(|(i, b)| {
                    let ring = view.focus == Some(b.choice);
                    button(i, b, ring, press(b.choice), c)
                })),
        )
}

/// `ring`: the button has the focus, drawn as the board's 2 px outline 2 px out.
fn button(
    i: usize,
    b: &AnswerButton,
    ring: bool,
    on: OnAnswer,
    c: &'static Colors,
) -> impl IntoElement {
    let primary = b.choice == Choice::Once;
    let outlined = b.choice == Choice::Deny;
    let base = div()
        .id(("answer", i))
        .role(Role::Button)
        .aria_label(SharedString::from(b.label.clone()))
        .h(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .px(px(12.))
        .rounded(px(8.))
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(FontWeight::MEDIUM)
        .when(primary, |d| d.bg(c.fg).text_color(c.panel))
        .when(outlined, |d| d.border_1().border_color(c.border))
        .when(b.enabled, |d| d.on_click(on))
        .when(ring, |d| {
            d.relative().child(
                div()
                    .absolute()
                    .top(px(-4.))
                    .bottom(px(-4.))
                    .left(px(-4.))
                    .right(px(-4.))
                    .rounded(px(12.))
                    .border_2()
                    .border_color(c.fg),
            )
        })
        .child(label(b.label.clone()));
    let control = Control {
        enabled: b.enabled,
        tip: b.tip.clone(),
    };
    unavailable(base, &control, c)
}

/// A receipt: the check or the cross, and what was decided.
fn receipt(view: &CardView, ok: bool, c: &'static Colors) -> impl IntoElement {
    let (icon, tone) = if ok {
        (Icon::Check, c.ok)
    } else {
        (Icon::X, c.fail)
    };
    receipt_row(view, icon, tone, c)
}

fn receipt_row(
    view: &CardView,
    icon: Icon,
    tone: gpui::Rgba,
    c: &'static Colors,
) -> impl IntoElement {
    div()
        .id("receipt")
        .role(Role::Status)
        .h(px(28.))
        .flex()
        .items_center()
        .gap(px(8.))
        .text_size(px(13.))
        .line_height(px(20.))
        .text_color(c.fg)
        .child(icon.view(14.).text_color(tone))
        .child(label(view.line.clone().unwrap_or_default()))
}

/// A line of text one pixel down: GPUI rounds a centred half pixel toward
/// zero where Chrome rounds it down the page, so text sits 1 px high.
fn label(text: impl Into<SharedString>) -> Div {
    div().relative().top(px(1.)).child(text.into())
}
