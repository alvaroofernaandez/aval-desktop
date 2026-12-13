//! The bell menu: the 380 px panel of notices, unread first, then
//! "Anteriores" (Inbox board).

use aval_desktop_core::inbox::{Kind, MenuView, Row};
use aval_desktop_core::settings::Theme;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    Render, Role, SharedString, Window, div, prelude::*, px,
};

use crate::theme::colors::Colors;
use crate::theme::palette;

/// The board's panel width and its tallest height, in px.
pub const WIDTH: f32 = 380.;
pub const MAX_HEIGHT: f32 = 420.;
/// Where the board hangs the panel: 40 px from the top, 8 px from the right.
pub const ANCHOR_TOP: f32 = 40.;
pub const ANCHOR_RIGHT: f32 = 8.;
const HEAD: f32 = 44.;
const SECTION: f32 = 28.;
const FOOT: f32 = 36.;
const GLYPH: f32 = 22.;

pub enum MenuEvent {
    /// The row of this notice was picked (click or enter).
    Open(u64),
    MarkAll,
    Dismissed,
}

pub struct MenuPanel {
    view: MenuView,
    selected: usize,
    theme: Theme,
    focus: FocusHandle,
}

impl EventEmitter<MenuEvent> for MenuPanel {}

impl Focusable for MenuPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl MenuPanel {
    pub fn new(view: MenuView, theme: Theme, cx: &mut Context<Self>) -> Self {
        MenuPanel {
            view,
            selected: 0,
            theme,
            focus: cx.focus_handle(),
        }
    }

    /// The list changed under an open menu (marked read, a new notice).
    pub fn set_view(&mut self, view: MenuView, cx: &mut Context<Self>) {
        let last = view.fresh.len() + view.older.len();
        self.selected = self.selected.min(last.saturating_sub(1));
        self.view = view;
        cx.notify();
    }

    fn rows(&self) -> impl Iterator<Item = &Row> {
        self.view.fresh.iter().chain(&self.view.older)
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let last = self.rows().count().saturating_sub(1);
        match event.keystroke.key.as_str() {
            "escape" => cx.emit(MenuEvent::Dismissed),
            "down" => self.selected = (self.selected + 1).min(last),
            "up" => self.selected = self.selected.saturating_sub(1),
            "enter" => {
                if let Some(row) = self.rows().nth(self.selected) {
                    cx.emit(MenuEvent::Open(row.id));
                }
            }
            _ => return,
        }
        cx.notify();
    }
}

impl Render for MenuPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let v = &self.view;
        let fresh = v.fresh.len();
        let row_at = |i: usize, r: &Row, cx: &mut Context<Self>| {
            let id = r.id;
            notice(r, i == self.selected, c)
                .id(("notice", i))
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(MenuEvent::Open(id))))
        };
        let fresh_rows: Vec<_> = v
            .fresh
            .iter()
            .enumerate()
            .map(|(i, r)| row_at(i, r, cx))
            .collect();
        let older_rows: Vec<_> = v
            .older
            .iter()
            .enumerate()
            .map(|(i, r)| row_at(fresh + i, r, cx))
            .collect();
        div()
            .id("inbox")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .role(Role::Dialog)
            .aria_label(SharedString::from(v.title.clone()))
            .w(px(WIDTH))
            .max_h(px(MAX_HEIGHT))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .text_color(c.fg)
            .text_size(px(12.))
            .font_family("Inter")
            .child(head(v, c, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .children(fresh_rows)
                    .when(!older_rows.is_empty(), |d| {
                        d.child(
                            div()
                                .h(px(SECTION))
                                .flex()
                                .items_end()
                                .px(px(16.))
                                .pb(px(6.))
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c.muted)
                                .child(v.previous.clone()),
                        )
                    })
                    .children(older_rows)
                    .children(v.empty.clone().map(|text| {
                        div()
                            .h(px(SECTION * 2.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(c.muted)
                            .child(text)
                    })),
            )
            .child(
                div()
                    .h(px(FOOT))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px(px(16.))
                    .border_t_1()
                    .border_color(c.border)
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(v.footer.clone()),
            )
    }
}

fn head(v: &MenuView, c: &'static Colors, cx: &mut Context<MenuPanel>) -> impl IntoElement {
    div()
        .h(px(HEAD))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(16.))
        .pr(px(8.))
        .border_b_1()
        .border_color(c.border)
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(v.title.clone()),
        )
        .child(div().text_color(c.muted).child(v.unread.clone()))
        .child(div().flex_1())
        .child(
            div()
                .id("mark-all")
                .h(px(24.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .hover(|d| d.bg(c.hover))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(MenuEvent::MarkAll)))
                .child(v.mark_all.clone()),
        )
}

/// The glyph in the row's square and its colour: waiting, failed, done.
fn badge(kind: Kind, c: &Colors) -> (&'static str, gpui::Rgba) {
    match kind {
        Kind::Blocked | Kind::Panel => ("!", c.warn),
        Kind::Error => ("×", c.fail),
        Kind::Done | Kind::Connected => ("√", c.ok),
    }
}

/// One notice: the unread dot, the glyph, title and detail, the age.
fn notice(r: &Row, selected: bool, c: &'static Colors) -> gpui::Div {
    let (glyph, tint) = badge(r.kind, c);
    let title_color = if r.unread { c.fg } else { c.muted };
    let weight = if r.unread {
        FontWeight::MEDIUM
    } else {
        FontWeight::NORMAL
    };
    div()
        .relative()
        .w_full()
        .flex()
        .items_start()
        .gap(px(10.))
        .py(px(9.))
        .pl(px(16.))
        .pr(px(10.))
        .when(selected, |d| d.bg(c.hover))
        .when(r.unread, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(6.))
                    .top(px(17.))
                    .size(px(6.))
                    .rounded(px(3.))
                    .bg(c.fg),
            )
        })
        .child(
            div()
                .size(px(GLYPH))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .border_1()
                .border_color(c.border)
                .bg(c.hover)
                .text_color(tint)
                .font_family("JetBrains Mono")
                .font_weight(FontWeight::SEMIBOLD)
                .child(glyph),
        )
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .text_size(px(12.5))
                        .line_height(px(17.))
                        .font_weight(weight)
                        .text_color(title_color)
                        .child(r.title.clone())
                        .children(r.times.clone().map(|times| {
                            div()
                                .h(px(16.))
                                .px(px(5.))
                                .flex()
                                .items_center()
                                .rounded(px(6.))
                                .border_1()
                                .border_color(c.border)
                                .text_size(px(11.))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(c.muted)
                                .child(times)
                        })),
                )
                .children(r.sub.clone().map(|sub| {
                    div()
                        .overflow_hidden()
                        .text_size(px(11.))
                        .line_height(px(15.))
                        .text_color(c.muted)
                        .child(sub)
                })),
        )
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(17.))
                .text_color(c.muted)
                .child(r.age.clone()),
        )
}
