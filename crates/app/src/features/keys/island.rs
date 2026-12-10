//! The leader island: bottom centre, the cells of the current level.

use aval_desktop_core::i18n::t;
use aval_desktop_core::keys::{Cell, Context, Leader};
use gpui::{Div, FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use super::kbd;
use crate::assets::Icon;
use crate::theme::colors::Colors;

/// The Leader board: 4 columns of 156 px, 28 px rows, 20 px from the edge.
const COLUMNS: f32 = 4.;
const CELL_W: f32 = 156.;
const GAP_X: f32 = 8.;
const PAD_X: f32 = 16.;
const BOTTOM: f32 = 20.;

/// The island over a full-size layer; `lead` is the leader chord as the palette shows it.
pub fn island(leader: &Leader, ctx: &Context, lead: &str, c: &Colors) -> Div {
    island_of(leader, &leader.cells(ctx), lead, c)
}

/// The island drawing `cells`: the visual check shows every cell enabled, as the board does.
pub fn island_of(leader: &Leader, cells: &[Cell], lead: &str, c: &Colors) -> Div {
    let level = leader.level();
    let width = COLUMNS * CELL_W + (COLUMNS - 1.) * GAP_X + 2. * PAD_X + 2.;
    let hint = |key: &str, text: &str| {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(kbd(t(key), false, c))
            .child(div().text_color(c.muted).child(text.to_string()))
    };
    let header = div()
        .h(px(20.))
        .pt(px(1.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(kbd(lead.to_string(), true, c))
        .children(level.map(|l| kbd(l.to_string(), true, c)))
        .child(
            div()
                .ml(px(4.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t(&leader.title_key())),
        )
        .child(div().flex_1())
        .children(level.map(|_| {
            div()
                .mr(px(12.))
                .child(hint("keys.glyph.back", &t("keys.leader.back")))
        }))
        .child(hint("keys.glyph.esc", &t("keys.leader.cancel")));
    let grid = div()
        .flex()
        .flex_wrap()
        .gap_x(px(GAP_X))
        .gap_y(px(6.))
        .children(cells.iter().map(|cell| cell_view(cell, c)));
    div()
        .absolute()
        .size_full()
        .flex()
        .items_end()
        .justify_center()
        .pb(px(BOTTOM))
        .child(
            div()
                .id("leader")
                .role(Role::Group)
                .aria_label(SharedString::from(t("keys.leader.title")))
                .w(px(width))
                .px(px(PAD_X))
                .py(px(12.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .rounded(px(18.))
                .border_1()
                .border_color(c.border)
                .bg(c.raised)
                .text_size(px(12.))
                .text_color(c.fg)
                .child(header)
                .child(grid),
        )
}

fn cell_view(cell: &Cell, c: &Colors) -> impl IntoElement {
    let text = if cell.enabled { c.fg } else { c.muted };
    div()
        .w(px(CELL_W))
        .h(px(28.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(kbd(cell.key.to_string(), cell.enabled, c))
        .child(
            div()
                .relative()
                .top(px(-1.))
                .line_height(px(16.))
                .text_color(text)
                .when(cell.group, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(t(&cell.label)),
        )
        .when(cell.group, |d| {
            d.child(Icon::ChevronRight.view(12.).text_color(c.muted))
        })
}
