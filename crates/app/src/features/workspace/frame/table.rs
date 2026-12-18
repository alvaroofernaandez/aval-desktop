//! The agent's `table` panel beside the panes (#15): read-only, sortable by
//! any header. It sends nothing to core and never joins the decision queue.

use std::collections::HashMap;
use std::ops::Range;

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::panels::Pin;
use aval_desktop_core::panels::table::{Dir, Table, cell_text};
use aval_desktop_protocol::types::UiListed;
use gpui::{
    ClickEvent, Context, Div, FocusHandle, FontWeight, KeyDownEvent, Role, ScrollStrategy,
    SharedString, Stateful, UniformListScrollHandle, Window, div, prelude::*, px, uniform_list,
};

use super::FrameView;
use crate::features::workspace::titlebar::Tip;
use crate::theme::colors::Colors;
use crate::theme::palette;

const WIDTH: f32 = 460.;
const HEAD: f32 = 28.;
const ROW: f32 = 26.;
/// Rows shown before the list scrolls.
const VISIBLE: usize = 10;
/// A cell longer than this is cut, and its tooltip holds the whole text.
const CUT: usize = 40;
/// A pinned row's label is cut here.
const PIN_LABEL: usize = 60;
const MONO: &str = "JetBrains Mono";

#[derive(Default)]
pub(super) struct Slot {
    tables: Vec<Table>,
    /// Closed tables by id and the rev closed: hidden in this window until a
    /// newer rev, never answered.
    closed: HashMap<String, u64>,
    /// The header the arrow keys are on.
    cursor: usize,
    scroll: UniformListScrollHandle,
    focus: Option<FocusHandle>,
}

impl Slot {
    fn shown(&self) -> Option<&Table> {
        self.tables
            .iter()
            .find(|t| self.closed.get(&t.id).is_none_or(|&rev| t.rev > rev))
    }

    fn shown_mut(&mut self) -> Option<&mut Table> {
        let closed = &self.closed;
        self.tables
            .iter_mut()
            .find(|t| closed.get(&t.id).is_none_or(|&rev| t.rev > rev))
    }
}

impl FrameView {
    /// A `table` panel from `ui.shown` or `ui.ls`: a higher rev replaces it.
    pub(super) fn on_table(&mut self, ui: &UiListed, cx: &mut Context<Self>) {
        let slot = &mut self.table;
        match slot.tables.iter_mut().find(|t| t.id == ui.id) {
            Some(table) => {
                if !table.show(ui.rev, &ui.payload) {
                    return;
                }
            }
            None => match Table::from_payload(&ui.id, ui.rev, &ui.payload) {
                Some(table) => slot.tables.push(table),
                None => return,
            },
        }
        cx.notify();
    }

    /// The pin of the row shown at position `at`, in the sorted order.
    pub fn table_row_pin(&self, at: usize) -> Option<Pin> {
        let table = self.table.shown()?;
        let row = *table.order().get(at)?;
        Some(Pin::row(&table.row_label(row, PIN_LABEL)))
    }

    /// The pin of the whole table.
    pub fn table_pin(&self) -> Option<Pin> {
        let table = self.table.shown()?;
        let rows = table.rows.len().to_string();
        let label = table
            .title
            .clone()
            .unwrap_or_else(|| t_with("pins.table", &[("rows", &rows)]));
        Some(Pin::table(&label))
    }

    /// "Fijar": keeps the pin under the repo of the focused terminal.
    fn table_pinned(&mut self, pin: Option<Pin>, cx: &mut Context<Self>) {
        if let (Some(pin), Some(root)) = (pin, self.focused_root()) {
            self.pins.held.add(&root, pin);
            cx.notify();
        }
    }

    /// The table drawn now.
    pub fn table(&self) -> Option<&Table> {
        self.table.shown()
    }

    /// A header was chosen, by click or Enter.
    pub fn table_sort(&mut self, col: usize, cx: &mut Context<Self>) {
        let Some(table) = self.table.shown_mut() else {
            return;
        };
        table.cycle(col);
        self.table.cursor = col;
        cx.notify();
    }

    /// Left or Right moves between headers, Enter sorts the one under the
    /// cursor. False for any other key: cells are never edited.
    pub fn table_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(columns) = self.table.shown().map(|t| t.columns.len()) else {
            return false;
        };
        let at = self.table.cursor.min(columns.saturating_sub(1));
        match key {
            "left" => self.table.cursor = at.saturating_sub(1),
            "right" => self.table.cursor = (at + 1).min(columns.saturating_sub(1)),
            "enter" if columns > 0 => return self.table_enter(at, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn table_enter(&mut self, col: usize, cx: &mut Context<Self>) -> bool {
        self.table_sort(col, cx);
        true
    }

    /// "Cerrar": hides the table in this window, sends nothing.
    pub fn table_close(&mut self, cx: &mut Context<Self>) {
        if let Some(table) = self.table.shown() {
            let (id, rev) = (table.id.clone(), table.rev);
            self.table.closed.insert(id, rev);
            cx.notify();
        }
    }

    /// Scrolls the list so row `at` is at the top (the bench's scroll).
    pub fn table_scroll_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.table.scroll.scroll_to_item(at, ScrollStrategy::Top);
        cx.notify();
    }

    /// The header the arrow keys are on.
    pub fn table_cursor(&self) -> usize {
        self.table.cursor
    }

    /// The card beside the panes, while a table is open.
    pub(super) fn table_card(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let c = palette(self.theme, window.appearance()).colors;
        let focus = self
            .table
            .focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        let scroll = self.table.scroll.clone();
        let cursor = self.table.cursor;
        let table = self.table.shown()?;
        let sorted = table.sorted();
        let n = table.rows.len();
        let heads = table.columns.iter().enumerate().map(|(i, name)| {
            let on = sorted.filter(|s| s.0 == i);
            let mark = match on {
                Some((_, Dir::Asc)) => " ▲",
                Some((_, Dir::Desc)) => " ▼",
                None => "",
            };
            let label = t_with("table.sort", &[("name", name)]);
            let focus = focus.clone();
            div()
                .id(SharedString::from(format!("table-head-{i}")))
                .role(Role::ColumnHeader)
                .aria_label(SharedString::from(label))
                .flex_1()
                .min_w(px(0.))
                .h(px(22.))
                .px(px(4.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .overflow_hidden()
                .whitespace_nowrap()
                .cursor_pointer()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if on.is_some() { c.fg } else { c.muted })
                .when(focus.is_focused(window) && i == cursor, |d| {
                    d.border_1().border_color(c.strong)
                })
                .child(format!("{name}{mark}"))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    window.focus(&focus, cx);
                    this.table_sort(i, cx);
                }))
        });
        let body = if n == 0 {
            div()
                .h(px(ROW))
                .flex()
                .items_center()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(t("table.empty"))
                .into_any_element()
        } else {
            uniform_list(
                "table-rows",
                n,
                cx.processor(move |this, range: Range<usize>, _, cx| {
                    let Some(table) = this.table.shown() else {
                        return Vec::new();
                    };
                    let order = table.order();
                    range
                        .filter_map(|at| order.get(at).map(|&row| (at, row)))
                        .map(|(at, row)| data_row(table, at, row, c, cx))
                        .collect()
                }),
            )
            .track_scroll(&scroll)
            .h(px(ROW * n.min(VISIBLE) as f32))
            .into_any_element()
        };
        let title = table.title.clone().map(|title| {
            div()
                .h(px(24.))
                .font_weight(FontWeight::MEDIUM)
                .child(title)
        });
        Some(
            div()
                .id("table")
                .role(Role::Table)
                .aria_label(SharedString::from(table.title.clone().unwrap_or_default()))
                .track_focus(&focus)
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                    if !ev.keystroke.modifiers.modified() && this.table_key(&ev.keystroke.key, cx) {
                        cx.stop_propagation();
                    }
                }))
                .w(px(WIDTH))
                .flex_none()
                .self_start()
                .flex()
                .flex_col()
                .px(px(16.))
                .py(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(c.strong)
                .bg(c.panel)
                .text_size(px(13.))
                .text_color(c.fg)
                .children(title)
                .child(
                    div()
                        .id("table-head")
                        .role(Role::Row)
                        .h(px(HEAD))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .border_b_1()
                        .border_color(c.border)
                        .children(heads),
                )
                .child(body)
                .child(
                    div()
                        .h(px(32.))
                        .mt(px(4.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(c.muted)
                                .child(t("table.readonly")),
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .id("table-pin")
                                .role(Role::Button)
                                .aria_label(SharedString::from(t("table.pin_table")))
                                .h(px(32.))
                                .px(px(14.))
                                .rounded(px(8.))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .font_weight(FontWeight::MEDIUM)
                                .border_1()
                                .border_color(c.border)
                                .child(t("table.pin"))
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    let pin = this.table_pin();
                                    this.table_pinned(pin, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("table-close")
                                .role(Role::Button)
                                .h(px(32.))
                                .px(px(14.))
                                .rounded(px(8.))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .font_weight(FontWeight::MEDIUM)
                                .border_1()
                                .border_color(c.border)
                                .child(t("table.close"))
                                .on_click(
                                    cx.listener(|this, _: &ClickEvent, _, cx| this.table_close(cx)),
                                ),
                        ),
                ),
        )
    }
}

/// One visible row: cells as text, long ones cut with the whole text on hover.
fn data_row(
    table: &Table,
    at: usize,
    row: usize,
    c: &'static Colors,
    cx: &mut Context<FrameView>,
) -> Stateful<Div> {
    let cells = table.columns.iter().enumerate().map(|(i, _)| {
        let value = table.rows[row].get(i).cloned().unwrap_or_default();
        let full = cell_text(&value, usize::MAX);
        let cut = cell_text(&value, CUT);
        div()
            .id(SharedString::from(format!("table-cell-{at}-{i}")))
            .role(Role::Cell)
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .font_family(MONO)
            .text_size(px(12.))
            .when(cut != full, |d| {
                let tip = SharedString::from(full.clone());
                d.tooltip(move |_, cx| cx.new(|_| Tip::new(tip.clone(), c)).into())
            })
            .child(cut)
    });
    div()
        .id(SharedString::from(format!("table-row-{at}")))
        .role(Role::Row)
        .h(px(ROW))
        .flex()
        .items_center()
        .gap(px(12.))
        .group("table-row")
        .children(cells)
        .child(
            div()
                .id(SharedString::from(format!("table-pin-{at}")))
                .role(Role::Button)
                .aria_label(SharedString::from(t_with(
                    "table.pin_row",
                    &[("name", &table.row_label(row, PIN_LABEL))],
                )))
                .h(px(22.))
                .px(px(6.))
                .flex()
                .items_center()
                .flex_none()
                .rounded(px(6.))
                .border_1()
                .border_color(c.border)
                .bg(c.raised)
                .text_size(px(12.))
                .cursor_pointer()
                .opacity(0.)
                .group_hover("table-row", |s| s.opacity(1.))
                .child(t("table.pin"))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let pin = this.table_row_pin(at);
                    this.table_pinned(pin, cx);
                })),
        )
}
