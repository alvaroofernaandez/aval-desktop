//! The sidebar: its data (`SidebarModel`) and, below, its view.

use std::collections::{BTreeSet, HashMap};

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::workspace::{BG, Space, Tree};
use aval_desktop_protocol::link::LinkState;

use aval_desktop_core::settings::Theme;
use gpui::{
    ClickEvent, Context, Div, EventEmitter, FontWeight, IntoElement, Render, Role, SharedString,
    Stateful, Window, div, prelude::*, px,
};

use super::titlebar::{self, Control, chip, unavailable};
use crate::assets::Icon;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// The colour role of the footer glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Muted,
    Warn,
    Fail,
}

/// What the tree cannot say about a tab; filled by #5, empty until then.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabExtra {
    pub icon: Option<Icon>,
    /// An agent waits for the user: the warn `!` and "1 te espera".
    pub waits: bool,
    /// Done of total, as "5 de 9".
    pub progress: Option<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarTab {
    pub id: String,
    pub name: String,
    pub icon: Icon,
    pub active: bool,
    pub waits: bool,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarSpace {
    pub id: String,
    pub name: String,
    pub collapsed: bool,
    /// Any tab waits for the user: the warn dot.
    pub waits: bool,
    /// The tab count a collapsed space shows in place of its tabs.
    pub count: Option<String>,
    pub tabs: Vec<SidebarTab>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Footer {
    pub glyph: &'static str,
    pub tone: Tone,
    pub text: String,
}

/// A name being typed over the row of tab or space `id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarEdit {
    pub id: String,
    pub text: String,
    pub invalid: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SidebarModel {
    pub spaces: Vec<SidebarSpace>,
    pub edit: Option<SidebarEdit>,
    pub footer: Footer,
    pub new_space: Control,
}

/// The name a space is drawn with: core's `bg` is named "background", English.
pub fn space_name(space: &Space) -> String {
    if space.id == BG {
        t("sidebar.background")
    } else {
        space.name.clone()
    }
}

impl SidebarModel {
    pub fn new(
        tree: &Tree,
        link: &LinkState,
        active: Option<&str>,
        collapsed: &BTreeSet<String>,
        extras: &HashMap<String, TabExtra>,
    ) -> Self {
        let spaces = tree
            .shown()
            .into_iter()
            .map(|w| {
                let tabs: Vec<SidebarTab> = w
                    .tabs
                    .iter()
                    .map(|tab| {
                        let e = extras.get(&tab.id).cloned().unwrap_or_default();
                        SidebarTab {
                            id: tab.id.clone(),
                            name: tab.name.clone(),
                            icon: e.icon.unwrap_or(Icon::SquareTerminal),
                            active: active == Some(tab.id.as_str()),
                            waits: e.waits,
                            detail: detail(&e, tab.panes.len()),
                        }
                    })
                    .collect();
                let collapsed = collapsed.contains(&w.id);
                SidebarSpace {
                    id: w.id.clone(),
                    name: space_name(w),
                    collapsed,
                    waits: tabs.iter().any(|t| t.waits),
                    count: collapsed.then(|| match tabs.len() {
                        1 => t("sidebar.tab"),
                        n => t_with("sidebar.tabs", &[("n", &n.to_string())]),
                    }),
                    tabs: if collapsed { Vec::new() } else { tabs },
                }
            })
            .collect();
        SidebarModel {
            spaces,
            edit: None,
            footer: footer(link),
            new_space: Control::unavailable(),
        }
    }
}

/// The right-hand text of a tab row. A single pane says nothing, as the board's.
fn detail(e: &TabExtra, panes: usize) -> Option<String> {
    if e.waits {
        Some(t("sidebar.waits"))
    } else if let Some((a, b)) = e.progress {
        Some(t_with(
            "sidebar.progress",
            &[("a", &a.to_string()), ("b", &b.to_string())],
        ))
    } else if panes > 1 {
        Some(t_with("sidebar.panes", &[("n", &panes.to_string())]))
    } else {
        None
    }
}

fn footer(link: &LinkState) -> Footer {
    match chip(link) {
        None => Footer {
            glyph: "√",
            tone: Tone::Ok,
            text: t("sidebar.connected"),
        },
        Some((glyph, tone, text)) => Footer {
            glyph,
            tone: match tone {
                titlebar::Tone::Muted => Tone::Muted,
                titlebar::Tone::Warn => Tone::Warn,
                titlebar::Tone::Fail => Tone::Fail,
            },
            text,
        },
    }
}

/// What a click on a row picks; the view emits it for the window to act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Tab(String),
    Space(String),
    /// A double click on a tab row.
    RenameTab(String),
    /// A double click on a space row.
    RenameSpace(String),
    /// The new space button.
    NewSpace,
    /// The aval chip of the footer: opens the hub (#46).
    Hub,
}

/// The sidebar, as the Sidebar board draws it: as big as its parent.
pub struct SidebarView {
    pub model: SidebarModel,
    /// Pinned by the caller: the window's `appearance.theme` setting.
    pub theme: Theme,
}

impl EventEmitter<Pick> for SidebarView {}

impl Render for SidebarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let m = &self.model;
        let edit = m.edit.as_ref();
        div()
            .id("sidebar")
            .role(Role::Navigation)
            .aria_label(SharedString::from(t("sidebar.title")))
            .size_full()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.panel)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(13.))
            .child(header(&m.new_space, c, cx))
            .children(m.spaces.iter().enumerate().flat_map(|(i, s)| {
                // A group is set apart from the one above it unless that one is folded.
                let apart = i > 0 && !m.spaces[i - 1].collapsed;
                let rows = s
                    .tabs
                    .iter()
                    .map(|tab| tab_row(tab, edit, c, cx).into_any_element());
                std::iter::once(space_row(i, apart, s, edit, c, cx).into_any_element()).chain(rows)
            }))
            .child(div().flex_1())
            .child(footer_row(&m.footer, c, cx))
    }
}

/// What a name being typed looks like: the text and a caret, red when refused.
fn typed(edit: &SidebarEdit) -> Div {
    label(format!("{}\u{258f}", edit.text)).when(edit.invalid, |d| d.text_color(gpui::red()))
}

/// A line of text one pixel down: GPUI rounds a centred half pixel toward
/// zero where Chrome rounds it down the page, so text sits 1 px high.
fn label(text: impl Into<SharedString>) -> Div {
    div().relative().top(px(1.)).child(text.into())
}

fn small_button(id: &'static str, name: String, icon: Icon, c: &Colors) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(name))
        .size(px(22.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .hover(|s| s.bg(c.hover))
        // The board's <button> keeps the browser's 6 px side padding, so its 14 px
        // icon shrinks to the 10 px left in the 22 px box.
        .child(icon.view(10.).text_color(c.muted))
}

fn header(
    new_space: &Control,
    c: &'static Colors,
    cx: &mut Context<SidebarView>,
) -> impl IntoElement {
    div()
        .h(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .pl(px(8.))
        .pr(px(4.))
        .child(
            label(t("sidebar.title"))
                .flex_1()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.muted),
        )
        .child(
            unavailable(
                small_button("new-space", t("sidebar.new_space"), Icon::Plus, c),
                new_space,
                c,
            )
            .when(new_space.enabled, |b| {
                b.on_click(cx.listener(|_, _, _, cx| cx.emit(Pick::NewSpace)))
            }),
        )
}

fn space_row(
    i: usize,
    apart: bool,
    s: &SidebarSpace,
    edit: Option<&SidebarEdit>,
    c: &Colors,
    cx: &Context<SidebarView>,
) -> impl IntoElement {
    let chevron = if s.collapsed {
        Icon::ChevronRight
    } else {
        Icon::ChevronDown
    };
    let id = s.id.clone();
    div()
        .id(("space", i))
        .role(Role::Button)
        .aria_label(SharedString::from(s.name.clone()))
        .aria_expanded(!s.collapsed)
        .when(apart, |d| d.mt(px(6.)))
        .h(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(4.))
        .pr(px(8.))
        .rounded(px(8.))
        .font_weight(FontWeight::MEDIUM)
        .hover(|d| d.bg(c.hover))
        .on_click(cx.listener(move |_, ev: &ClickEvent, _, cx| {
            cx.emit(if ev.click_count() == 2 {
                Pick::RenameSpace(id.clone())
            } else {
                Pick::Space(id.clone())
            })
        }))
        .child(chevron.view(12.).text_color(c.muted))
        .child(
            div()
                .size(px(18.))
                .flex_none()
                .rounded(px(5.))
                .flex()
                .items_center()
                .justify_center()
                .bg(c.fg)
                .text_color(c.panel)
                .font_family("JetBrains Mono")
                .text_size(px(11.))
                .child(s.name.chars().next().map(String::from).unwrap_or_default()),
        )
        .child(
            match edit.filter(|e| e.id == s.id) {
                Some(e) => typed(e),
                None => label(s.name.clone()).min_w_0().truncate(),
            }
            .flex_1(),
        )
        .children(s.count.clone().map(|n| {
            label(n)
                .text_size(px(11.))
                .font_weight(FontWeight::NORMAL)
                .text_color(c.muted)
        }))
        .when(s.waits, |d| {
            d.child(
                div()
                    .id(("waits", i))
                    .role(Role::Status)
                    .aria_label(SharedString::from(t("sidebar.agent_waits")))
                    .size(px(6.))
                    .flex_none()
                    .rounded(px(3.))
                    .bg(c.warn),
            )
        })
}

fn tab_row(
    tab: &SidebarTab,
    edit: Option<&SidebarEdit>,
    c: &Colors,
    cx: &Context<SidebarView>,
) -> impl IntoElement {
    let text = if tab.active { c.fg } else { c.muted };
    let id = tab.id.clone();
    div()
        .id(SharedString::from(format!("tab-{}", tab.id)))
        .role(Role::Button)
        .aria_label(SharedString::from(tab.name.clone()))
        .aria_selected(tab.active)
        .h(px(26.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(30.))
        .pr(px(8.))
        .rounded(px(8.))
        .text_color(text)
        .when(tab.active, |d| d.bg(c.sel))
        .when(!tab.active, |d| d.hover(|s| s.bg(c.hover)))
        .on_click(cx.listener(move |_, ev: &ClickEvent, _, cx| {
            cx.emit(if ev.click_count() == 2 {
                Pick::RenameTab(id.clone())
            } else {
                Pick::Tab(id.clone())
            })
        }))
        .child(tab.icon.view(14.).text_color(text))
        .child(match edit.filter(|e| e.id == tab.id) {
            Some(e) => typed(e),
            None => label(tab.name.clone()).min_w_0().truncate(),
        })
        .children(tab.detail.clone().map(|detail| {
            div()
                .ml_auto()
                .flex()
                .gap(px(4.))
                .text_size(px(11.))
                .text_color(c.muted)
                .when(tab.waits, |d| {
                    d.child(
                        label("!")
                            .text_color(c.warn)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                })
                .child(label(detail))
        }))
}

fn footer_row(f: &Footer, c: &Colors, cx: &mut Context<SidebarView>) -> impl IntoElement {
    div()
        .h(px(36.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(8.))
        .pr(px(4.))
        .border_t_1()
        .border_color(c.border)
        .text_size(px(12.))
        .text_color(c.muted)
        .child(
            // The aval chip: the link state, and the way into the hub.
            div()
                .id("aval-chip")
                .role(Role::Button)
                .aria_label(SharedString::from(t("hub.open_label")))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .hover(|s| s.text_color(c.fg))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(Pick::Hub)))
                .child(
                    div()
                        .text_color(match f.tone {
                            Tone::Ok => c.ok,
                            Tone::Muted => c.muted,
                            Tone::Warn => c.warn,
                            Tone::Fail => c.fail,
                        })
                        .font_family("JetBrains Mono")
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(f.glyph),
                )
                .child(label(f.text.clone()).flex_1()),
        )
        .child(small_button("settings", t("settings.title"), Icon::Gear, c))
}
