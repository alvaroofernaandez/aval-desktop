//! The board as the Kanban canvas draws it: header with tabs and the sync
//! line, then four columns of cards. It draws a `Session` and the agents
//! `Roster` the window hands it; it asks the window to sync or close.

use aval_desktop_core::agents::Roster;
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::kanban::{
    CardView, Column, ColumnView, MovePlan, Tab, issue_column, neighbor,
};
use aval_desktop_core::settings::Theme;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, KeyDownEvent, Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::session::{Notice, Session};
use crate::theme::colors::Colors;
use crate::theme::palette;

/// What the view asks of its owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KanbanEvent {
    /// Esc.
    Close,
    /// "Sincronizar con GitHub".
    Sync,
    /// "Mover y actualizar": the window writes the plan to GitHub.
    Write(MovePlan),
}

/// What a card carries while it is dragged.
#[derive(Clone, Copy)]
struct Drag {
    number: u32,
}

/// The card under the pointer while it is dragged.
struct Ghost(String, &'static Colors);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(self.1.strong)
            .bg(self.1.raised)
            .text_color(self.1.fg)
            .text_size(px(12.))
            .child(SharedString::from(self.0.clone()))
    }
}

impl EventEmitter<KanbanEvent> for KanbanView {}

pub struct KanbanView {
    pub session: Session,
    pub roster: Roster,
    pub theme: Theme,
    /// The clock the sync line and the ages read, in epoch seconds.
    pub now: u64,
    /// The issue card the keys are on, and the column ← / → chose for it.
    cursor: Option<u32>,
    staged: Option<Column>,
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
            cursor: None,
            staged: None,
            focus: cx.focus_handle(),
        }
    }

    /// The issue cards in the order the board draws them.
    fn numbers(&self) -> Vec<u32> {
        let columns = self
            .session
            .board
            .columns(Tab::Issues, &self.roster, self.now);
        columns
            .iter()
            .flat_map(|c| c.cards.iter().filter_map(|card| card.number))
            .collect()
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = ev.keystroke.key.as_str();
        cx.stop_propagation();
        if self.session.pending().is_some() {
            match key {
                "escape" => self.session.cancel(),
                "enter" => self.confirm(cx),
                _ => {}
            }
            cx.notify();
            return;
        }
        let issues = self.session.tab == Tab::Issues;
        match key {
            "escape" => cx.emit(KanbanEvent::Close),
            "down" | "up" if issues => {
                let numbers = self.numbers();
                let at = self
                    .cursor
                    .and_then(|n| numbers.iter().position(|x| *x == n));
                let next = match (at, key) {
                    (None, _) => 0,
                    (Some(i), "down") => (i + 1).min(numbers.len().saturating_sub(1)),
                    (Some(i), _) => i.saturating_sub(1),
                };
                self.cursor = numbers.get(next).copied();
                self.staged = None;
            }
            "left" | "right" if issues => {
                let delta = if key == "left" { -1 } else { 1 };
                let from = self.staged.or_else(|| self.column_of(self.cursor?));
                self.staged = from.and_then(|from| neighbor(from, delta)).or(self.staged);
            }
            "enter" if issues => {
                if let (Some(number), Some(to)) = (self.cursor, self.staged.take()) {
                    self.session.request(number, to);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    fn column_of(&self, number: u32) -> Option<Column> {
        let issue = self
            .session
            .board
            .issues
            .iter()
            .find(|i| i.number == number)?;
        Some(issue_column(issue))
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(plan) = self.session.confirm() {
            cx.emit(KanbanEvent::Write(plan));
        }
    }

    /// A card was dropped on a column: the same request as the keys make.
    pub fn dropped(&mut self, number: u32, to: Column, cx: &mut Context<Self>) {
        self.cursor = Some(number);
        self.staged = None;
        self.session.request(number, to);
        cx.notify();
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
            .children(self.session.notice().map(|n| result(n, c)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .p(px(12.))
                    .flex()
                    .gap(px(12.))
                    .children(
                        columns
                            .into_iter()
                            .map(|col| self.column_view(col, placeholders, c, cx))
                            .collect::<Vec<_>>(),
                    ),
            )
            .children(self.session.pending().map(|plan| modal(plan, c, cx)))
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

/// A muted row while the first load runs.
fn placeholder(c: &'static Colors) -> Div {
    div().h(px(56.)).rounded(px(8.)).bg(c.raised)
}

impl KanbanView {
    fn column_view(
        &self,
        col: ColumnView,
        placeholders: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let empty = col.cards.is_empty() && !placeholders;
        let target = col.column;
        let staged = self.staged == Some(target);
        let movable = self.session.tab == Tab::Issues;
        let mut cards = Vec::new();
        for card in col.cards {
            cards.push(self.card(card, target, movable, c, cx));
        }
        let mut view = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(4.))
            .rounded(px(8.))
            .border_1()
            .border_color(if staged { c.strong } else { c.panel })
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
                    .child(SharedString::from(cards.len().to_string())),
            )
            .children(
                placeholders
                    .then(|| (0..2).map(|_| placeholder(c)))
                    .into_iter()
                    .flatten(),
            )
            .children(cards)
            .children(empty.then(|| {
                div()
                    .px(px(4.))
                    .text_color(c.muted)
                    .child(SharedString::from(t("kanban.empty")))
            }));
        if movable {
            let view_entity = cx.entity();
            view = view.on_drop::<Drag>(move |drag, _, cx| {
                let number = drag.number;
                view_entity.update(cx, |this, cx| this.dropped(number, target, cx));
            });
        }
        view
    }

    fn card(
        &self,
        card: CardView,
        column: Column,
        movable: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let number = card.number;
        let head = match number {
            Some(n) => format!("#{n} {}", card.title),
            None => card.title.clone(),
        };
        let on = number.is_some() && self.cursor == number;
        let el = div()
            .id(SharedString::from(format!("kanban-card-{}", head)))
            .px(px(10.))
            .py(px(8.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(px(8.))
            .border_1()
            .border_color(if on {
                c.strong
            } else if card.waiting {
                c.warn
            } else {
                c.border
            })
            .bg(c.raised)
            .child(SharedString::from(head.clone()))
            .children(card.tests.map(|tests| {
                div()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(SharedString::from(t_with(
                        "run.tests.packages",
                        &[
                            ("passed", &tests.passed.to_string()),
                            ("total", &tests.total.to_string()),
                        ],
                    )))
            }))
            .children(card.status.map(|text| {
                div()
                    .text_size(px(11.))
                    .text_color(if card.waiting { c.warn } else { c.muted })
                    .child(SharedString::from(text))
            }));
        match number.filter(|_| movable && column != Column::Done) {
            Some(n) => el
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.cursor = Some(n);
                    this.staged = None;
                    cx.notify();
                }))
                .on_drag(Drag { number: n }, move |_, _, _, cx| {
                    cx.new(|_| Ghost(head.clone(), c))
                })
                .into_any_element(),
            None => el.into_any_element(),
        }
    }
}

/// The confirm: what changes on GitHub, and nothing is written until
/// "Mover y actualizar".
fn modal(plan: &MovePlan, c: &'static Colors, cx: &mut Context<KanbanView>) -> impl IntoElement {
    let line = |text: String| {
        div()
            .font_family("JetBrains Mono")
            .text_color(if text.starts_with('-') { c.fail } else { c.ok })
            .child(SharedString::from(text))
    };
    // No `features::scrim` here: a click on this scrim does not take the keys (#220 guard test).
    div()
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(c.scrim)
        .child(
            div()
                .id("kanban-confirm")
                .role(Role::Dialog)
                .aria_label(SharedString::from(plan.title()))
                .w(px(440.))
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .rounded(px(12.))
                .border_1()
                .border_color(c.strong)
                .bg(c.panel)
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(plan.title())),
                )
                .child(div().text_color(c.muted).child(t("kanban.move.body")))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .children(plan.lines().into_iter().map(line)),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("kanban-cancel")
                                .role(Role::Button)
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(c.strong)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.session.cancel();
                                    cx.notify();
                                }))
                                .child(format!(
                                    "{} ({})",
                                    t("kanban.move.cancel"),
                                    t("kanban.move.esc")
                                )),
                        )
                        .child(
                            div()
                                .id("kanban-confirm-go")
                                .role(Role::Button)
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(8.))
                                .bg(c.fg)
                                .text_color(c.panel)
                                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.confirm(cx);
                                    cx.notify();
                                }))
                                .child(t("kanban.move.confirm")),
                        ),
                ),
        )
}

/// The line a finished move leaves, and the `gh` error of a failed one.
fn result(n: &Notice, c: &'static Colors) -> impl IntoElement {
    let text = match &n.detail {
        Some(line) => format!("{}: {line}", n.text),
        None => n.text.clone(),
    };
    div()
        .mx(px(12.))
        .mt(px(8.))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(8.))
        .bg(if n.ok { c.ok_bg } else { c.fail_bg })
        .text_color(if n.ok { c.ok } else { c.fail })
        .child(SharedString::from(text))
}
