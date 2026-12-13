//! The board as the Kanban canvas draws it: header with tabs and the sync
//! line, then four columns of cards. It draws a `Session` and the agents
//! `Roster` the window hands it; it asks the window to sync or close.

use aval_desktop_core::agents::Roster;
use aval_desktop_core::i18n::t;
use aval_desktop_core::kanban::{CardView, ColumnView, Tab};
use aval_desktop_core::settings::Theme;
use gpui::{
    App, ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::session::Session;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// What the view asks of its owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KanbanEvent {
    /// Esc.
    Close,
    /// "Sincronizar con GitHub".
    Sync,
}

impl EventEmitter<KanbanEvent> for KanbanView {}

pub struct KanbanView {
    pub session: Session,
    pub roster: Roster,
    pub theme: Theme,
    /// The clock the sync line and the ages read, in epoch seconds.
    pub now: u64,
    focus: FocusHandle,
}

impl Focusable for KanbanView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl KanbanView {
    pub fn new(session: Session, theme: Theme, now: u64, cx: &mut Context<Self>) -> Self {
        KanbanView {
            session,
            roster: Roster::default(),
            theme,
            now,
            focus: cx.focus_handle(),
        }
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        if ev.keystroke.key == "escape" {
            cx.stop_propagation();
            cx.emit(KanbanEvent::Close);
        }
    }

    fn pick(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.session.tab = tab;
        cx.notify();
    }
}

impl Render for KanbanView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let tab = self.session.tab;
        let columns = self.session.board.columns(tab, &self.roster, self.now);
        let placeholders = self.session.is_loading() && self.session.board.count(tab) == 0;
        let line = self.session.error();
        div()
            .id("kanban")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .role(Role::Group)
            .aria_label(SharedString::from(t("kanban.title")))
            .size_full()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .border_1()
            .border_color(c.strong)
            .bg(c.panel)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(12.))
            .overflow_hidden()
            .child(self.header(c, cx))
            .children(line.map(|text| notice(text, c)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(12.))
                    .flex()
                    .gap(px(12.))
                    .children(columns.into_iter().map(|col| column(col, placeholders, c))),
            )
    }
}

impl KanbanView {
    fn header(&self, c: &'static Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let board = &self.session.board;
        let tab = |which: Tab, key: &str, id: &'static str, cx: &mut Context<Self>| {
            let on = self.session.tab == which;
            div()
                .id(id)
                .role(Role::Tab)
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .bg(if on { c.sel } else { c.panel })
                .hover(|s| s.bg(c.hover))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(which, cx)))
                .child(SharedString::from(t(key)))
                .child(
                    div()
                        .text_color(c.muted)
                        .child(SharedString::from(board.count(which).to_string())),
                )
        };
        let sync = self.session.is_loading();
        div()
            .h(px(48.))
            .flex_none()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(c.border)
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("kanban.title")),
            )
            .child(tab(Tab::Issues, "kanban.tab.issues", "kanban-issues", cx))
            .child(tab(Tab::Tasks, "kanban.tab.tasks", "kanban-tasks", cx))
            .child(div().flex_1())
            .children(
                self.session
                    .synced(self.now)
                    .map(|text| div().text_color(c.muted).child(SharedString::from(text))),
            )
            .child(
                div()
                    .id("kanban-sync")
                    .role(Role::Button)
                    .h(px(28.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.strong)
                    .text_color(if sync { c.muted } else { c.fg })
                    .hover(|s| s.bg(c.hover))
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(KanbanEvent::Sync)))
                    .child(t("kanban.sync")),
            )
    }
}

fn notice(text: String, c: &'static Colors) -> impl IntoElement {
    div()
        .mx(px(12.))
        .mt(px(8.))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(c.warn_bg)
        .text_color(c.warn)
        .child(SharedString::from(text))
}

fn column(col: ColumnView, placeholders: bool, c: &'static Colors) -> Div {
    let empty = col.cards.is_empty() && !placeholders;
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .h(px(24.))
                .px(px(4.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.muted)
                .child(SharedString::from(col.title))
                .child(SharedString::from(col.cards.len().to_string())),
        )
        .children(
            placeholders
                .then(|| (0..2).map(|_| placeholder(c)))
                .into_iter()
                .flatten(),
        )
        .children(col.cards.into_iter().map(|card| card_view(card, c)))
        .children(empty.then(|| {
            div()
                .px(px(4.))
                .text_color(c.muted)
                .child(SharedString::from(t("kanban.empty")))
        }))
}

/// A muted row while the first load runs.
fn placeholder(c: &'static Colors) -> Div {
    div().h(px(56.)).rounded(px(8.)).bg(c.raised)
}

fn card_view(card: CardView, c: &'static Colors) -> Div {
    let head = match card.number {
        Some(n) => format!("#{n} {}", card.title),
        None => card.title,
    };
    div()
        .px(px(10.))
        .py(px(8.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(8.))
        .border_1()
        .border_color(if card.waiting { c.warn } else { c.border })
        .bg(c.raised)
        .child(SharedString::from(head))
        .children(card.status.map(|text| {
            div()
                .text_size(px(11.))
                .text_color(if card.waiting { c.warn } else { c.muted })
                .child(SharedString::from(text))
        }))
}
