//! The chips over the message box (#42, design/canvas/SessionChips.dc.html): what the
//! conversation keeps track of, each only when it has something.

use aval_desktop_core::conversation::chips::{Chip, Kind};
use aval_desktop_core::i18n::t;
use gpui::{AnyElement, FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use super::command_card::spinner;
use crate::assets::Icon;
use crate::features::decisions::card::OnAnswer;
use crate::theme::colors::Colors;
use crate::theme::motion::pulse;

/// The board draws three dots at most, whatever the number of helpers.
const DOTS: usize = 3;

/// The row; `on` is what a click on a chip does, `card` the open one with its chip,
/// and `at` the clock of the pulse.
pub fn row(
    chips: &[Chip],
    card: Option<(Kind, AnyElement)>,
    at: Option<u64>,
    reduce: bool,
    c: &'static Colors,
    on: impl Fn(Kind) -> Option<OnAnswer>,
) -> impl IntoElement {
    let (open, mut card) = card.unzip();
    div()
        .id("session-chips")
        .role(Role::Toolbar)
        .aria_label(SharedString::from(t("conversation.chips.row")))
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .children(chips.iter().enumerate().map(|(i, chip)| {
            let shown = open == Some(chip.kind);
            let (fg, count, border, bg) = match chip.failed {
                true => (c.fail, c.fail, c.fail_bg, c.fail_bg),
                false if shown => (c.fg, c.muted, c.strong, c.sel),
                false => (c.fg, c.muted, c.border, c.panel),
            };
            let view = div()
                .id(("session-chip", chip.kind as usize))
                .aria_label(SharedString::from(chip.aria()))
                .h(px(28.))
                .flex_none()
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(14.))
                .border_1()
                .border_color(border)
                .bg(bg)
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .child(sign(chip, at, reduce, c))
                .child(SharedString::from(chip.label()))
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .font_weight(FontWeight::NORMAL)
                        .text_color(count)
                        .child(SharedString::from(chip.text())),
                );
            let view = match on(chip.kind) {
                Some(on) => view
                    .role(Role::Button)
                    .when(chip.kind != Kind::Tasks, |d| d.aria_expanded(shown))
                    .cursor_pointer()
                    .when(!shown, |d| d.hover(|d| d.bg(c.hover)))
                    .on_click(on),
                None => view.role(Role::Status),
            };
            // The board's card starts left of its chip; over the first one there is no room.
            let left = match chip.kind {
                Kind::Processes if i > 0 => -18.,
                Kind::Changes if i > 0 => -43.,
                _ => 0.,
            };
            let card = card.take_if(|_| shown);
            div()
                .relative()
                .flex_none()
                .child(view)
                .children(card.map(|card| div().absolute().bottom_0().left(px(left)).child(card)))
        }))
}

fn sign(chip: &Chip, at: Option<u64>, reduce: bool, c: &'static Colors) -> AnyElement {
    match chip.kind {
        Kind::Helpers => div()
            .flex()
            .gap(px(3.))
            .children((0..chip.count.of.min(DOTS)).map(|i| {
                let dot = div().size(px(6.)).rounded_full();
                match i < chip.count.n {
                    true => dot.bg(c.fg).opacity(pulse(at)),
                    false => dot.bg(c.ok),
                }
            }))
            .into_any_element(),
        Kind::Processes if chip.failed => Icon::X.view(12.).text_color(c.fail).into_any_element(),
        Kind::Processes => spinner(12., reduce, c).into_any_element(),
        Kind::Changes => Icon::FileDiff.view(12.).into_any_element(),
        Kind::Tasks => Icon::ListChecks.view(12.).into_any_element(),
    }
}
