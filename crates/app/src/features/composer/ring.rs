//! The context ring beside the cost: how full the conversation is, in the colour of
//! relay's thresholds.

use std::f32::consts::TAU;

use aval_desktop_core::conversation::chips::Level;
use aval_desktop_core::i18n::t_with;
use gpui::{
    IntoElement, LineCap, PathBuilder, PathStyle, Rgba, Role, SharedString, StrokeOptions, canvas,
    div, point, prelude::*, px,
};

use crate::theme::colors::Colors;

const SIZE: f32 = 16.;
const RADIUS: f32 = 6.;
const STROKE: f32 = 2.;

/// The part that is full, clockwise from the top; nothing at 0 %.
fn arc(pct: u32, ink: Rgba) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let at = |step: u32| {
                let a = TAU * step as f32 / 100.;
                let c = bounds.center();
                point(c.x + px(RADIUS * a.sin()), c.y - px(RADIUS * a.cos()))
            };
            let round = StrokeOptions {
                line_width: STROKE,
                line_cap: LineCap::Round,
                ..Default::default()
            };
            let mut path = PathBuilder::default().with_style(PathStyle::Stroke(round));
            path.move_to(at(0));
            (1..=pct).for_each(|step| path.line_to(at(step)));
            if pct > 0
                && let Ok(path) = path.build()
            {
                window.paint_path(path, ink);
            }
        },
    )
    .absolute()
    .size_full()
}

pub fn view(pct: u32, level: Level, c: &'static Colors) -> impl IntoElement {
    let (ink, text) = match level {
        Level::Normal => (c.fg, c.muted),
        Level::Warn => (c.warn, c.warn),
        Level::Full => (c.fail, c.fail),
    };
    let n = pct.to_string();
    let track = div()
        .absolute()
        .inset(px(SIZE / 2. - RADIUS - STROKE / 2.))
        .rounded_full()
        .border(px(STROKE))
        .border_color(c.border);
    div()
        .id("chip-context")
        .role(Role::Meter)
        .aria_label(SharedString::from(t_with(
            "conversation.chips.context",
            &[("n", &n)],
        )))
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(text)
        .child(
            div()
                .relative()
                .size(px(SIZE))
                .child(track)
                .child(arc(pct, ink)),
        )
        .child(SharedString::from(t_with(
            "composer.chip.context",
            &[("n", &n)],
        )))
}
