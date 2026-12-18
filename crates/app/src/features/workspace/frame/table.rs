//! The agent's `table` panel beside the panes (#15): read-only, sortable by
//! any header. It sends nothing to core and never joins the decision queue.

use std::collections::HashMap;

use aval_desktop_core::panels::table::Table;
use aval_desktop_protocol::types::UiListed;
use gpui::Context;

use super::FrameView;

#[derive(Default)]
pub(super) struct Slot {
    tables: Vec<Table>,
    /// Closed tables by id and the rev closed: hidden in this window until a
    /// newer rev, never answered.
    closed: HashMap<String, u64>,
    /// The header the arrow keys are on.
    cursor: usize,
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

    /// The header the arrow keys are on.
    pub fn table_cursor(&self) -> usize {
        self.table.cursor
    }
}
