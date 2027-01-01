//! The picker (History board): search, the two groups, the footer, and the
//! delete question over it. The state and the keys are core's `Picker`; this
//! view maps keystrokes to it and draws what it says.

use std::time::Duration;

use aval_desktop_core::composer::picker::find;
use aval_desktop_core::history::picker::{Action, Mode, Picker};
use aval_desktop_core::history::{Listing, Record, Store, can_resume, list, project_name};
use aval_desktop_core::hub_memory::DEBOUNCE_MS;
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Theme;
use gpui::{
    AnyElement, App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Role, ScrollHandle, SharedString, Window, div, prelude::*, px,
};

use super::delete_modal;
use super::read::{Found, Search};
use super::row::{self, Row};
use crate::assets::Icon;
use crate::features::keys::kbd;
use crate::features::scrim::scrim;
use crate::features::settings::field;
use crate::theme::colors::Colors;
use crate::theme::motion::{Clock, MOTION};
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
    Rename { record: Record, title: String },
    Delete(String),
}

pub struct PickerView {
    pub state: Picker,
    /// The desktop's own records and the ids it deleted.
    store: Store,
    /// What core answered to the last search.
    found: Vec<Record>,
    /// Both, as they are listed.
    records: Vec<Record>,
    search: Search,
    /// Core is being asked, or will be after the pause in typing.
    loading: bool,
    /// The last read failed; the desktop's own rows still show.
    failed: bool,
    /// Core has not answered yet: its rows are still to come under the desktop's.
    first: bool,
    /// Core left rows out of its last answer, which ended at `oldest`.
    more: bool,
    oldest: Option<String>,
    /// The page being read: the sessions before this one, or the first page.
    before: Option<String>,
    /// Counts every query change; an answer to an older one is dropped.
    seq: u64,
    /// One read at a time: core's first one can take tens of seconds, and the others
    /// would wait behind it, each on a thread. `again` asks once more when it ends.
    busy: bool,
    again: bool,
    scroll: ScrollHandle,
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
    /// Lists `store` at once and asks core for the rest through `search`.
    pub fn new(
        store: Store,
        search: Search,
        workspace: &str,
        (now, offset): (i64, i32),
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = PickerView {
            state: Picker::new(),
            records: store.merged(Vec::new()),
            store,
            found: Vec::new(),
            search,
            loading: false,
            failed: false,
            first: true,
            more: false,
            oldest: None,
            before: None,
            seq: 0,
            busy: false,
            again: false,
            scroll: ScrollHandle::new(),
            workspace: workspace.to_string(),
            now,
            offset,
            hover: None,
            theme,
            focus: cx.focus_handle(),
        };
        view.ask(cx);
        view
    }

    /// The desktop's records changed (a rename, a delete).
    pub fn set_store(&mut self, store: Store, cx: &mut Context<Self>) {
        self.store = store;
        self.merge();
        cx.notify();
    }

    /// The titles in drawing order, for the tests.
    pub fn titles(&self) -> Vec<String> {
        let listing = self.listing();
        let order = listing.order();
        order
            .iter()
            .map(|h| self.records[h.index].title.clone())
            .collect()
    }

    /// `(loading, failed)`, for the tests.
    pub fn reading(&self) -> (bool, bool) {
        (self.loading, self.failed)
    }

    /// Lists the records again, with the selection on the row it was on.
    fn merge(&mut self) {
        let on = (self.state.selected > 0)
            .then(|| self.record_at(&self.listing(), self.state.selected))
            .flatten()
            .map(|r| r.id.clone());
        self.records = self.store.merged(self.found.clone());
        let rows = self.listing();
        let order = rows.order();
        self.state.selected = on
            .and_then(|id| order.iter().position(|h| self.records[h.index].id == id))
            .unwrap_or(0);
    }

    /// The query changed: asks core once typing has paused; a newer change cancels it.
    fn query_changed(&mut self, cx: &mut Context<Self>) {
        self.seq += 1;
        let seq = self.seq;
        (self.loading, self.failed, self.again) = (true, false, false);
        (self.more, self.before) = (false, None);
        // They matched the query before this one.
        self.found.iter_mut().for_each(|r| r.matched = false);
        self.merge();
        self.scroll.scroll_to_item(0);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |v, cx| {
                if v.seq == seq {
                    v.ask(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Asks core for what the query says, or for the sessions before `self.before`.
    fn ask(&mut self, cx: &mut Context<Self>) {
        (self.loading, self.failed) = (true, false);
        cx.notify();
        if self.busy {
            self.again = true;
            return;
        }
        self.busy = true;
        let (seq, search) = (self.seq, self.search.clone());
        let (query, before) = (self.state.query.trim().to_string(), self.before.clone());
        cx.spawn(async move |this, cx| {
            let out = cx
                .background_spawn(async move { search(&query, before.as_deref()) })
                .await;
            let _ = this.update(cx, |v, cx| v.answered(seq, out, cx));
        })
        .detach();
    }

    fn answered(&mut self, seq: u64, out: Result<Option<Found>, String>, cx: &mut Context<Self>) {
        self.busy = false;
        if std::mem::take(&mut self.again) {
            return self.ask(cx);
        }
        if seq != self.seq {
            return;
        }
        (self.loading, self.first) = (false, false);
        match out {
            Ok(page) => {
                let page = page.unwrap_or_default();
                if self.before.is_none() {
                    self.found.clear();
                }
                for row in page.rows {
                    if !self.found.iter().any(|r| r.id == row.id) {
                        self.found.push(row);
                    }
                }
                (self.more, self.oldest) = (page.more, page.oldest);
                self.merge();
            }
            Err(err) => {
                tracing::warn!("history.search: {err}");
                self.failed = true;
            }
        }
        cx.notify();
    }

    /// "Cargar anteriores": draws the next page, and asks core for it when none is loaded.
    pub fn load_more(&mut self, cx: &mut Context<Self>) {
        let listing = self.listing();
        if listing.shown == listing.total {
            if self.loading || !listing.more() {
                return;
            }
            self.before = self.oldest.clone();
            self.ask(cx);
        }
        self.state.load_more();
        cx.notify();
    }

    /// "Reintentar": asks again for what failed.
    pub fn retry(&mut self, cx: &mut Context<Self>) {
        self.ask(cx);
    }

    /// Typed `text`.
    pub fn type_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let before = self.state.query.clone();
        self.state.input(text);
        self.after_edit(&before, cx);
    }

    fn after_edit(&mut self, before: &str, cx: &mut Context<Self>) {
        if self.state.query != before {
            return self.query_changed(cx);
        }
        cx.notify();
    }

    /// The footer's count, for the tests.
    pub fn count(&self) -> String {
        self.listing().count_label()
    }

    /// How far the list is scrolled, for the tests.
    pub fn scrolled(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    /// The row under the mouse, for the tests.
    pub fn hovered(&self) -> Option<usize> {
        self.hover
    }

    /// The mouse entered or left a row. Leaving counts only for the row that
    /// has it: the next row may have taken it already.
    pub fn hover_row(&mut self, at: usize, over: bool, cx: &mut Context<Self>) {
        if over {
            self.hover = Some(at);
        } else if self.hover == Some(at) {
            self.hover = None;
        }
        cx.notify();
    }

    fn listing(&self) -> Listing {
        let mut listing = list(
            &self.records,
            &self.state.query,
            &self.workspace,
            self.state.pages,
        );
        listing.unread = self.more;
        listing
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
            Action::Rename { id, title } => self
                .records
                .iter()
                .find(|r| r.id == id)
                .cloned()
                .map(|record| PickerEvent::Rename { record, title }),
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
        if self.state.mode == Mode::List && selected.is_none() && self.loading {
            // Core may still find one: this is not the time to start a new conversation.
            return;
        }
        let action = self.state.enter(selected.as_ref());
        self.emit(action, cx);
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let rows = self.listing().order().len();
        let query = self.state.query.clone();
        match ks.key.as_str() {
            "up" | "left" => self.move_by(-1, rows),
            "down" | "right" | "tab" => self.move_by(1, rows),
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
        self.after_edit(&query, cx);
    }

    /// Moves the selection, and the list with it.
    fn move_by(&mut self, delta: i32, rows: usize) {
        self.state.move_by(delta, rows);
        let (at, here) = (self.state.selected, self.listing().here.len());
        // Each group has a heading over its rows.
        let heads = usize::from(here > 0) + usize::from(at >= here);
        self.scroll
            .scroll_to_item(if at == 0 { 0 } else { at + heads });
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
                    deleting: matches!(&self.state.mode, Mode::Delete { id, .. } if *id == record.id),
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
                    move |over, cx| h.update(cx, |v, cx| v.hover_row(me, over, cx)),
                    move |_, cx| a.update(cx, |v, cx| v.open_row(me, cx)),
                    move |_, cx| b.update(cx, |v, cx| v.rename_row(me, cx)),
                    move |_, cx| d.update(cx, |v, cx| v.delete_row(me, cx)),
                ));
                at += 1;
            }
        }
        let searching = listing.searching;
        let none = listing.total == 0;
        let waiting = self.loading && (none || self.first);
        let pulse = waiting.then(|| Clock::sample(cx)).flatten();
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
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .px(px(6.))
                            .py(px(4.))
                            .flex()
                            .flex_col()
                            .children(items)
                            .children(banner.map(|agent| banner_row(agent, c)))
                            .when(waiting, |d| d.child(skeleton(pulse, c)))
                            .when(self.failed, |d| d.child(failed_row(c, cx)))
                            .when(none && !self.loading && !self.failed, |d| {
                                d.child(empty(&self.state.query, c, cx))
                            }),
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

/// Three rows to come while core reads; they pulse unless motion is reduced.
fn skeleton(at: Option<u64>, c: &Colors) -> impl IntoElement {
    let cycle = MOTION.shimmer.ms;
    let phase = at.map_or(0.5, |t| (t % cycle) as f32 / cycle as f32);
    let bar = |w: f32| div().w(px(w)).h(px(10.)).rounded(px(4.)).bg(c.hover);
    div()
        .id("history-loading")
        .role(Role::Status)
        .aria_label(SharedString::from(t("history.loading")))
        .flex_none()
        .opacity(0.5 + (phase - 0.5).abs())
        .children([300., 220., 260.].map(|w| {
            div()
                .h(px(row::HEIGHT))
                .px(px(12.))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(8.))
                .child(bar(w))
                .child(bar(w / 2.))
        }))
}

fn failed_row(c: &Colors, cx: &mut Context<PickerView>) -> impl IntoElement {
    div()
        .id("history-failed")
        .role(Role::Status)
        .mx(px(6.))
        .my(px(6.))
        .h(px(40.))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(8.))
        .bg(c.warn_bg)
        .child(Icon::TriangleAlert.view(14.).text_color(c.warn))
        .child(div().flex_1().child(t("history.failed")))
        .child(
            div()
                .id("history-retry")
                .role(Role::Button)
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .font_weight(FontWeight::MEDIUM)
                .on_click(cx.listener(|v, _, _, cx| v.retry(cx)))
                .child(t("hub.retry")),
        )
}

fn empty(query: &str, c: &Colors, cx: &mut Context<PickerView>) -> impl IntoElement {
    let searching = !query.trim().is_empty();
    let title = if searching {
        t_with("history.empty.title", &[("query", query)])
    } else {
        t("history.empty.none")
    };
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
                .child(title),
        )
        .when(searching, |d| {
            d.child(
                div()
                    .max_w(px(460.))
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(c.muted)
                    .child(t("history.empty.body")),
            )
        })
        .when(searching, |d| {
            d.child(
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
                            (v.state.selected, v.state.pages) = (0, 1);
                            v.query_changed(cx)
                        })
                    })
                    .child(t("history.search.clear")),
            )
        })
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
                .child(match (listing.total, listing.searching) {
                    (0, true) => t_with("history.count.results.other", &[("n", "0")]),
                    (0, false) => String::new(),
                    _ => listing.count_label(),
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
                    .on_click(move |_, _, cx| this.update(cx, |v, cx| v.load_more(cx)))
                    .child(t("history.load_more")),
            )
        })
}
