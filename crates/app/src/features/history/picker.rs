//! The picker (History board): search, the two groups, the footer, and the
//! delete question over it. The state and the keys are core's `Picker`; this
//! view maps keystrokes to it and draws what it says.

use aval_desktop_core::composer::picker::find;
use aval_desktop_core::history::picker::{Action, Mode, Picker};
use aval_desktop_core::history::{Listing, Record, can_resume, list, project_name};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Theme;
use gpui::{
    AnyElement, App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::delete_modal;
use super::row::{self, Row};
use crate::assets::Icon;
use crate::features::keys::kbd;
use crate::features::scrim::scrim;
use crate::features::settings::field;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// The History board: 680×560, 120 from the top.
pub const WIDTH: f32 = 680.;
pub const HEIGHT_BOX: f32 = 560.;
const TOP: f32 = 120.;
const HEAD: f32 = 28.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PickerEvent {
    Close,
    Resume(Record),
    NewWith(String),
    Rename { id: String, title: String },
    Delete(String),
}

pub struct PickerView {
    pub state: Picker,
    records: Vec<Record>,
    workspace: String,
    now: i64,
    offset: i32,
    hover: Option<usize>,
    theme: Theme,
    focus: FocusHandle,
}

impl EventEmitter<PickerEvent> for PickerView {}

impl Focusable for PickerView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PickerView {
    pub fn new(
        records: Vec<Record>,
        workspace: &str,
        (now, offset): (i64, i32),
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        PickerView {
            state: Picker::new(),
            records,
            workspace: workspace.to_string(),
            now,
            offset,
            hover: None,
            theme,
            focus: cx.focus_handle(),
        }
    }

    /// The records changed (a rename, a delete, a search result).
    pub fn set_records(&mut self, records: Vec<Record>, cx: &mut Context<Self>) {
        self.records = records;
        cx.notify();
    }

    pub fn set_hover(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        self.hover = at;
        cx.notify();
    }

    fn listing(&self) -> Listing {
        list(
            &self.records,
            &self.state.query,
            &self.workspace,
            self.state.pages,
        )
    }

    /// The record under `at` in drawing order.
    fn record_at(&self, listing: &Listing, at: usize) -> Option<&Record> {
        listing.order().get(at).map(|h| &self.records[h.index])
    }

    /// Runs what a key or a click asked for.
    fn emit(&mut self, action: Action, cx: &mut Context<Self>) {
        let ev = match action {
            Action::None | Action::LoadMore => None,
            Action::Close => Some(PickerEvent::Close),
            Action::Resume(id) => self
                .records
                .iter()
                .find(|r| r.id == id)
                .cloned()
                .map(PickerEvent::Resume),
            Action::NewWith(text) => Some(PickerEvent::NewWith(text)),
            Action::Rename { id, title } => Some(PickerEvent::Rename { id, title }),
            Action::Delete(id) => Some(PickerEvent::Delete(id)),
        };
        if let Some(ev) = ev {
            cx.emit(ev);
        }
        cx.notify();
    }

    fn enter(&mut self, cx: &mut Context<Self>) {
        let listing = self.listing();
        let selected = self.record_at(&listing, self.state.selected).cloned();
        let action = self.state.enter(selected.as_ref());
        self.emit(action, cx);
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let rows = self.listing().order().len();
        match ks.key.as_str() {
            "up" | "left" => self.state.move_by(-1, rows),
            "down" | "right" | "tab" => self.state.move_by(1, rows),
            "backspace" => self.state.erase(),
            "enter" => return self.enter(cx),
            "escape" => {
                let action = self.state.escape();
                return self.emit(action, cx);
            }
            _ => {
                let m = &ks.modifiers;
                match ks.key_char.as_deref() {
                    Some(text)
                        if !(m.control || m.platform || m.function)
                            && !text.chars().any(char::is_control) =>
                    {
                        self.state.input(text)
                    }
                    _ => return,
                }
            }
        }
        cx.notify();
    }

    fn open_row(&mut self, at: usize, cx: &mut Context<Self>) {
        self.state.selected = at;
        self.enter(cx);
    }

    fn rename_row(&mut self, at: usize, cx: &mut Context<Self>) {
        let listing = self.listing();
        if let Some(r) = self.record_at(&listing, at).cloned() {
            self.state.start_rename(&r);
        }
        cx.notify();
    }

    fn delete_row(&mut self, at: usize, cx: &mut Context<Self>) {
        let listing = self.listing();
        if let Some(r) = self.record_at(&listing, at).cloned() {
            self.state.ask_delete(&r);
        }
        cx.notify();
    }
}

impl Render for PickerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.theme, window.appearance());
        let (c, light) = (p.colors, p.is_light());
        let listing = self.listing();
        let order = listing.order();
        let selected_record = order
            .get(self.state.selected)
            .map(|h| &self.records[h.index]);
        let editing = match &self.state.mode {
            Mode::Rename { id, text } => Some((id.as_str(), text.as_str())),
            _ => None,
        };
        let mut items: Vec<AnyElement> = Vec::new();
        let groups = [(&listing.here, false), (&listing.other, true)];
        let mut at = 0;
        for (hits, other) in groups {
            if hits.is_empty() {
                continue;
            }
            items.push(head(other, &self.workspace, c).into_any_element());
            for hit in hits {
                let record = &self.records[hit.index];
                let me = at;
                let row = Row {
                    record,
                    parts: &hit.parts,
                    selected: me == self.state.selected,
                    hovered: self.hover == Some(me),
                    editing: editing.filter(|(id, _)| *id == record.id).map(|(_, t)| t),
                    other,
                    now: self.now,
                    offset: self.offset,
                    light,
                };
                let this = cx.entity();
                let (a, b, d, h) = (this.clone(), this.clone(), this.clone(), this);
                items.push(row::view(
                    me,
                    &row,
                    c,
                    move |_, cx| a.update(cx, |v, cx| v.open_row(me, cx)),
                    move |_, cx| b.update(cx, |v, cx| v.rename_row(me, cx)),
                    move |_, cx| d.update(cx, |v, cx| v.delete_row(me, cx)),
                ));
                let _ = &h;
                at += 1;
            }
        }
        let searching = listing.searching;
        let none = listing.total == 0;
        let banner = searching
            .then_some(selected_record)
            .flatten()
            .filter(|r| !can_resume(&r.agent))
            .map(|r| find(&r.agent).map_or(r.agent.as_str(), |a| a.name));
        let focus = self.focus.clone();
        let modal = match &self.state.mode {
            Mode::Delete { id, focus: button } => {
                let this = cx.entity();
                self.records.iter().find(|r| &r.id == id).map(|r| {
                    delete_modal::view(
                        r,
                        *button,
                        (self.now, self.offset),
                        c,
                        move |which, _, cx| {
                            this.update(cx, |v, cx| {
                                if let Mode::Delete { focus, .. } = &mut v.state.mode {
                                    *focus = which;
                                }
                                v.enter(cx)
                            })
                        },
                    )
                })
            }
            _ => None,
        };
        scrim(&focus)
            .flex()
            .justify_center()
            .pt(px(TOP))
            .bg(c.scrim)
            .child(
                div()
                    .id("history")
                    .occlude()
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
                    .role(Role::Dialog)
                    .aria_label(SharedString::from(t("history.title")))
                    .w(px(WIDTH))
                    .h(px(HEIGHT_BOX))
                    .flex()
                    .flex_col()
                    .rounded(px(16.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.raised)
                    .text_size(px(12.))
                    .text_color(c.fg)
                    .overflow_hidden()
                    .child(search(&self.state.query, &focus, window, c))
                    .child(
                        div()
                            .id("history-list")
                            .role(Role::ListBox)
                            .aria_label(SharedString::from(t("history.title")))
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .px(px(6.))
                            .py(px(4.))
                            .flex()
                            .flex_col()
                            .children(items)
                            .children(banner.map(|agent| banner_row(agent, c)))
                            .when(none, |d| d.child(empty(&self.state.query, c, cx))),
                    )
                    .child(footer(&listing, &self.state, selected_record, c, cx)),
            )
            .children(modal)
    }
}

fn head(other: bool, workspace: &str, c: &Colors) -> Div {
    let (title, sub) = if other {
        (t("history.group.other"), t("history.group.other.sub"))
    } else {
        (project_name(workspace).to_string(), t("history.group.here"))
    };
    div()
        .h(px(HEAD))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .text_color(c.muted)
        .child(div().font_weight(FontWeight::MEDIUM).child(title))
        .child(sub)
        .when(other, |d| d.child(Icon::ExternalLink.view(12.)))
}

fn search(query: &str, focus: &FocusHandle, window: &Window, c: &Colors) -> Div {
    div()
        .h(px(56.))
        .flex_none()
        .px(px(16.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(c.border)
        .child(Icon::History.view(18.).text_color(c.muted))
        .child(
            div()
                .flex_1()
                .h_full()
                .text_size(px(15.))
                .child(field::line(
                    "history-search",
                    query,
                    &t("history.search"),
                    focus,
                    window,
                    c,
                )),
        )
}

fn banner_row(agent: &str, c: &Colors) -> impl IntoElement {
    div()
        .mx(px(6.))
        .mt(px(6.))
        .h(px(40.))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .bg(c.warn_bg)
        .id("history-banner")
        .role(Role::Note)
        .child(Icon::TriangleAlert.view(14.).text_color(c.warn))
        .child(t_with("history.no_resume.banner", &[("agent", agent)]))
}

fn empty(query: &str, c: &Colors, cx: &mut Context<PickerView>) -> impl IntoElement {
    let this = cx.entity();
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .text_center()
        .id("history-empty")
        .role(Role::Status)
        .child(
            div()
                .size(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(12.))
                .border_1()
                .border_color(c.border)
                .bg(c.hover)
                .text_color(c.muted)
                .child(Icon::Search.view(22.)),
        )
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t_with("history.empty.title", &[("query", query)])),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(c.muted)
                .child(t("history.empty.body")),
        )
        .child(
            div()
                .id("history-clear")
                .role(gpui::Role::Button)
                .h(px(28.))
                .px(px(12.))
                .mt(px(4.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .font_weight(FontWeight::MEDIUM)
                .on_click(move |_, _, cx| {
                    this.update(cx, |v, cx| {
                        v.state.query.clear();
                        cx.notify()
                    })
                })
                .child(t("history.search.clear")),
        )
}

fn footer(
    listing: &Listing,
    state: &Picker,
    selected: Option<&Record>,
    c: &Colors,
    cx: &mut Context<PickerView>,
) -> Div {
    let hint = |key: &str, text: String| {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(kbd(key.to_string(), false, c))
            .child(div().text_color(c.muted).child(text))
    };
    let hints: Vec<Div> = match &state.mode {
        Mode::Rename { .. } => vec![
            hint("↵", t("history.foot.save")),
            hint("Esc", t("history.foot.cancel")),
        ],
        _ if listing.total == 0 => vec![hint("Esc", t("history.foot.close"))],
        _ if selected.is_some_and(|r| !can_resume(&r.agent)) => {
            vec![hint("↵", t("history.foot.new"))]
        }
        _ => vec![hint("↵", t("history.foot.resume"))],
    };
    let this = cx.entity();
    div()
        .h(px(44.))
        .flex_none()
        .pl(px(16.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(16.))
        .border_t_1()
        .border_color(c.border)
        .children(hints)
        .child(div().flex_1())
        .child(
            div()
                .font_family("JetBrains Mono")
                .text_size(px(11.))
                .text_color(c.muted)
                .child(if listing.total == 0 && listing.searching {
                    t_with("history.count.results.other", &[("n", "0")])
                } else {
                    listing.count_label()
                }),
        )
        .when(listing.more(), |d| {
            d.child(
                div()
                    .id("history-more")
                    .role(Role::Button)
                    .h(px(28.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.border)
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(move |_, _, cx| {
                        this.update(cx, |v, cx| {
                            v.state.load_more();
                            cx.notify()
                        })
                    })
                    .child(t("history.load_more")),
            )
        })
}
