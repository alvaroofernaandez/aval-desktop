//! The ⌘K palette: search, category chips, the filtered actions and the footer.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::keys::{Category, Entry, Nav, Palette, filter, nav};
use aval_desktop_core::settings::Theme;
use gpui::{
    AnyElement, App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::{caps, kbd};
use crate::assets::Icon;
use crate::features::scrim::scrim;
use crate::features::settings::field;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// The Palette board: 680×560 at the top, rows 44, search 56, chips and footer 44.
pub const WIDTH: f32 = 680.;
pub const HEIGHT: f32 = 560.;
const TOP: f32 = 120.;
const ROW: f32 = 44.;
const HEAD: f32 = 28.;
/// Rows kept in view; the list starts so the selected one is the last shown.
const VISIBLE: usize = 8;

pub enum PaletteEvent {
    Run(&'static str),
    Dismissed,
}

pub struct PaletteView {
    pub state: Palette,
    entries: Vec<Entry>,
    /// Ids, most recent first.
    recent: Vec<&'static str>,
    /// One line per keymap problem, shown at the top in `warn`.
    errors: Vec<String>,
    theme: Theme,
    focus: FocusHandle,
}

impl EventEmitter<PaletteEvent> for PaletteView {}

impl Focusable for PaletteView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PaletteView {
    pub fn new(
        entries: Vec<Entry>,
        recent: Vec<&'static str>,
        errors: Vec<String>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Self {
        PaletteView {
            state: Palette::default(),
            entries,
            recent,
            errors,
            theme,
            focus: cx.focus_handle(),
        }
    }

    /// The filtered rows. A query ranks across categories; the board shows one header per
    /// category, so the ranked rows are grouped (stable: rank and disabled-last hold inside a group).
    fn hits(&self) -> Vec<usize> {
        let mut hits = filter(
            &self.entries,
            &self.state.query,
            self.state.chip,
            &self.recent,
        );
        if !self.state.query.is_empty() {
            hits.sort_by_key(|&i| {
                Category::ALL
                    .iter()
                    .position(|c| *c == self.entries[i].category)
            });
        }
        hits
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let rows = self.hits().len();
        match nav(&ks.key) {
            Some(Nav::Up) => self.state.move_by(-1, rows),
            Some(Nav::Down) => self.state.move_by(1, rows),
            Some(Nav::NextChip) => self.state.next_chip(),
            Some(Nav::Erase) => self.state.erase(),
            Some(Nav::Close) => cx.emit(PaletteEvent::Dismissed),
            Some(Nav::Run) => {
                if let Some(id) = self.state.run(&self.entries, &self.hits()) {
                    cx.emit(PaletteEvent::Run(id));
                }
            }
            None => {
                let m = &ks.modifiers;
                match ks.key_char.as_deref() {
                    Some(text)
                        if !(m.control || m.platform || m.function)
                            && !text.chars().any(char::is_control) =>
                    {
                        self.state.input(text, rows);
                    }
                    _ => return,
                }
            }
        }
        cx.notify();
    }
}

impl Render for PaletteView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let hits = self.hits();
        let count = hits.len();
        let selected = self.state.selected;
        let start = (selected + 1).saturating_sub(VISIBLE);
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut group: Option<Category> = None;
        for (at, &i) in hits.iter().enumerate().skip(start).take(VISIBLE) {
            let entry = &self.entries[i];
            if group != Some(entry.category) {
                group = Some(entry.category);
                rows.push(header(entry.category, c).into_any_element());
            }
            rows.push(row(at, entry, at == selected, c).into_any_element());
        }
        let focus = self.focus.clone();
        scrim(&focus)
            .flex()
            .justify_center()
            .pt(px(TOP))
            .bg(c.scrim)
            .child(
                div()
                    .id("palette")
                    .occlude()
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
                    .role(Role::Dialog)
                    .aria_label(SharedString::from(t("keys.palette.title")))
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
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
                    .child(chips(self.state.chip, c))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .overflow_hidden()
                            .px(px(6.))
                            .py(px(4.))
                            .children(self.errors.iter().map(|e| error_row(e, c)))
                            .children(rows)
                            .when(count == 0, |d| d.child(none_row(c))),
                    )
                    .child(footer(count, c)),
            )
    }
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
        .child(Icon::Search.view(18.).text_color(c.muted))
        .child(
            div()
                .flex_1()
                .h_full()
                .text_size(px(15.))
                .child(field::line(
                    "palette-search",
                    query,
                    &t("keys.palette.search"),
                    focus,
                    window,
                    c,
                )),
        )
        .child(kbd(t("keys.glyph.esc"), false, c))
}

fn chips(current: Option<Category>, c: &Colors) -> Div {
    let all = std::iter::once((None, "keys.chip.all"))
        .chain(Category::ALL.iter().map(|cat| (Some(*cat), cat.key())));
    div()
        .h(px(44.))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .children(all.map(|(cat, key)| {
            let on = cat == current;
            div()
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(if on { c.strong } else { c.border })
                .when(on, |d| d.bg(c.sel))
                .text_color(if on { c.fg } else { c.muted })
                .child(t(key))
        }))
}

fn header(category: Category, c: &Colors) -> Div {
    div()
        .h(px(HEAD))
        .px(px(12.))
        .flex()
        .items_center()
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.muted)
        .child(t(category.key()))
}

fn icon(category: Category) -> Icon {
    match category {
        Category::Panes => Icon::Columns2,
        Category::Agents => Icon::Bot,
        Category::Review => Icon::FilePlus,
        Category::Git => Icon::Command,
        Category::Settings => Icon::Gear,
    }
}

fn row(at: usize, entry: &Entry, selected: bool, c: &Colors) -> impl IntoElement {
    let text = if entry.enabled { c.fg } else { c.muted };
    div()
        .id(("palette-row", at))
        .relative()
        .h(px(ROW))
        .pl(px(12.))
        .pr(px(10.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(px(8.))
        .role(Role::ListBoxOption)
        .aria_label(SharedString::from(entry.name.clone()))
        .aria_selected(selected)
        .hover(|d| d.bg(c.hover))
        .when(selected, |d| d.bg(c.sel))
        .when(selected, |d| {
            d.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(11.))
                    .w(px(3.))
                    .h(px(22.))
                    .rounded(px(2.))
                    .bg(c.fg),
            )
        })
        .child(
            div()
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .bg(c.hover)
                .child(icon(entry.category).view(16.).text_color(c.muted)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(text)
                .child(entry.name.clone()),
        )
        .child(div().flex().gap(px(4.)).children(caps(&entry.binding, c)))
}

fn error_row(text: &str, c: &Colors) -> Div {
    div()
        .h(px(HEAD))
        .px(px(12.))
        .flex()
        .items_center()
        .text_color(c.warn)
        .child(text.to_string())
}

fn none_row(c: &Colors) -> Div {
    div()
        .h(px(ROW))
        .px(px(12.))
        .flex()
        .items_center()
        .text_size(px(13.))
        .text_color(c.muted)
        .child(t("keys.palette.none"))
}

fn footer(count: usize, c: &Colors) -> Div {
    let hint = |keys: &[&str], text: &str| {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .children(keys.iter().map(|k| kbd(t(k), false, c)))
            .child(div().text_color(c.muted).child(text.to_string()))
    };
    let total = if count == 1 {
        t("keys.palette.count_one")
    } else {
        t_with("keys.palette.count", &[("n", &count.to_string())])
    };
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
        .child(hint(
            &["keys.glyph.up", "keys.glyph.down"],
            &t("keys.palette.move"),
        ))
        .child(hint(&["keys.glyph.enter"], &t("keys.palette.run")))
        .child(hint(&["keys.glyph.tab"], &t("keys.palette.next_chip")))
        .child(div().flex_1())
        .child(div().text_color(c.muted).child(total))
        .child(
            div()
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(6.))
                .rounded(px(8.))
                .child(Icon::Keyboard.view(14.))
                .child(t("keys.palette.open_keys")),
        )
}
