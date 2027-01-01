//! The command card (Transcript board, "Tarjeta de comando"): the command and its
//! folder, the last lines of output, and a footer with the state and the time.
//! "Abrir en la terminal" shows only when the workspace holds that terminal.

use std::time::Duration;

use aval_desktop_core::conversation::Command;
use aval_desktop_core::conversation::command::Phase;
use aval_desktop_core::i18n::t;
use gpui::{AnyElement, Div, IntoElement, Role, SharedString, Transformation, div, prelude::*, px};

use crate::assets::{Icon, IconView};
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";
const LINE: f32 = 18.;
/// The board's turn of the spinner (800 ms).
const SPIN: Duration = Duration::from_millis(800);

/// Something works: it turns, or stays still under reduced motion.
pub(super) fn spinner(size: f32, reduce: bool, c: &Colors) -> IconView {
    let spin = Icon::LoaderCircle.view(size).text_color(c.fg);
    match reduce {
        true => spin,
        false => spin.with_timed_transformation(gpui::TimedTransformation::rotation(
            SPIN,
            Transformation::default(),
        )),
    }
}

/// `cwd` with the home folder as `~`.
fn tilde(cwd: &str) -> String {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() && cwd.starts_with(&home) => {
            format!("~{}", &cwd[home.len()..])
        }
        _ => cwd.to_string(),
    }
}

fn mono(text: String, size: f32, c: &'static Colors) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(size))
        .line_height(px(16.))
        .flex_none()
        .text_color(c.muted)
        .child(text)
}

/// `now` is the clock of the transcript, in ms; `open` is the click that focuses
/// the terminal, or none when the workspace cannot.
pub fn view(
    card: &Command,
    now: u64,
    open: Option<OnAnswer>,
    reduce: bool,
    c: &'static Colors,
) -> AnyElement {
    let lines = card.lines();
    let label = SharedString::from(t("conversation.command.output"));
    let header = div()
        .h(px(33.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(10.))
        .pr(px(4.))
        .border_b_1()
        .border_color(c.border)
        .bg(c.raised)
        .text_size(px(12.))
        .child(Icon::SquareTerminal.view(14.).text_color(c.muted))
        .child(
            div()
                .font_family(MONO)
                .text_color(c.fg)
                .child(card.command.clone()),
        )
        .child(div().text_color(c.muted).child(tilde(&card.cwd)))
        .child(div().flex_1())
        .children(open.map(|on| {
            let name = SharedString::from(t("conversation.command.open"));
            div()
                .id(SharedString::from(format!("open-{}", card.terminal)))
                .role(Role::Button)
                .aria_label(name.clone())
                .h(px(28.))
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(8.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|d| d.bg(c.hover))
                .text_color(c.fg)
                .on_click(on)
                .child(Icon::ExternalLink.view(14.).text_color(c.muted))
                .child(name)
        }));
    let output = div()
        .id(SharedString::from(format!("output-{}", card.terminal)))
        .role(Role::Terminal)
        .aria_label(label)
        .h(px(lines.len().max(1) as f32 * LINE + 16.))
        .flex_none()
        .flex()
        .flex_col()
        .overflow_hidden()
        .px(px(12.))
        .py(px(8.))
        .bg(c.panel)
        .font_family(MONO)
        .text_size(px(12.))
        .line_height(px(LINE))
        .text_color(c.fg)
        .children(lines.into_iter().map(|l| {
            div()
                .h(px(LINE))
                .flex_none()
                .whitespace_nowrap()
                .overflow_hidden()
                .child(l)
        }));
    let state = match card.phase() {
        Phase::Working => spinner(14., reduce, c),
        Phase::Done => Icon::Check.view(14.).text_color(c.ok),
        Phase::Failed => Icon::CircleX.view(14.).text_color(c.fail),
        Phase::Stopped => Icon::CircleX.view(14.).text_color(c.muted),
    };
    let footer = div()
        .h(px(29.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .border_t_1()
        .border_color(c.border)
        .bg(c.raised)
        .text_size(px(12.))
        .child(state)
        .child(card.status())
        .child(mono(card.seconds(now), 12., c))
        .children(card.exit_text().map(|text| mono(text, 12., c).ml_auto()));
    div()
        .id(SharedString::from(format!("command-{}", card.terminal)))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(10.))
        .border_1()
        .border_color(c.border)
        .text_color(c.fg)
        .child(header)
        .child(output)
        .child(footer)
        .into_any_element()
}
