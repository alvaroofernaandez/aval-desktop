//! The agents panel, as the Agents board draws it: the roster in groups,
//! the inline stop confirm and the footer. It holds no state of its own; the
//! window hands it the roster and acts on what it emits.

use aval_desktop_core::agents::{Group, Roster, RowView, StopView};
use aval_desktop_core::i18n::t;
use aval_desktop_core::settings::Theme;
use gpui::{
    ClickEvent, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Rgba, Role, SharedString, Stateful, Window, div, prelude::*, px,
};

use crate::assets::Icon;
use crate::brand::{Brand, Tone, mark};
use crate::features::keys::kbd;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// A colour of the theme.
type Ink = Rgba;

/// What the user did in the panel; the window acts on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelEvent {
    /// Show the agent's terminal: its space, tab and pane.
    Show(String),
    Cancel,
    Confirm,
    Dismiss,
    NewTab,
    Close,
    /// Esc: the keys go back to the terminal.
    Leave,
}

impl EventEmitter<PanelEvent> for PanelView {}

pub struct PanelView {
    pub roster: Roster,
    pub theme: Theme,
    /// The clock the ages read, in seconds.
    pub now: u64,
    /// The tab name of a terminal, or its id when it has none.
    pub names: Box<dyn Fn(&str) -> String>,
    /// The sounds switch of notify.toml; none leaves the footer out.
    pub sounds: Option<bool>,
    /// The terminal the window shows; its row is the selected one.
    pub current: Option<String>,
    /// The row the keys are on; enter shows its terminal.
    pub cursor: Option<String>,
    pub focus: FocusHandle,
}

impl Focusable for PanelView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PanelView {
    /// Up and down walk the rows, enter shows the agent of the row.
    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let delta = match ev.keystroke.key.as_str() {
            "down" => 1,
            "up" => -1,
            "escape" => {
                cx.stop_propagation();
                cx.emit(PanelEvent::Leave);
                return;
            }
            "enter" => {
                if let Some(id) = self.cursor.clone() {
                    cx.stop_propagation();
                    cx.emit(PanelEvent::Show(id));
                }
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        let now = self.now;
        self.cursor = self
            .roster
            .step(now, &*self.names, self.cursor.as_deref(), delta);
        cx.notify();
    }
}

impl Render for PanelView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(self.theme, window.appearance());
        let (c, light) = (p.colors, p.is_light());
        let groups = self.roster.groups(self.now, &*self.names);
        let stop = self.roster.stop_view();
        let empty = groups.is_empty();
        let mut body = div()
            .id("agents-list")
            .flex_1()
            .min_h_0()
            .p(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll();
        for g in groups {
            body = body.child(group_title(&g.title, c));
            for row in g.rows {
                let asked = match &stop {
                    Some(StopView::Confirm { title, terminal }) if *terminal == row.terminal => {
                        Some(title.clone())
                    }
                    _ => None,
                };
                let selected = self.current.as_deref() == Some(row.terminal.as_str());
                let cursor = self.cursor.as_deref() == Some(row.terminal.as_str());
                let terminal = row.terminal.clone();
                let click = cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.emit(PanelEvent::Show(terminal.clone()))
                });
                body = body.child(agent_row(&row, selected, cursor, light, c).on_click(click));
                if let Some(title) = asked {
                    body = body.child(confirm(&title, c, cx));
                }
            }
        }
        if let Some(StopView::Result { ok, text }) = &stop {
            body = body.child(result(*ok, text, c, cx));
        }
        if empty {
            body = body.child(nobody(c, cx));
        }
        div()
            .id("agents")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .role(Role::Complementary)
            .aria_label(SharedString::from(t("agents.title")))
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
            .child(tabs(c, cx))
            .child(header(self.roster.count(), self.roster.total(), c))
            .child(body)
            .children(self.sounds.map(|on| footer(on, c)))
    }
}

/// The tab strip: only the agents tab exists so far, and the close button.
fn tabs(c: &'static Colors, cx: &mut Context<PanelView>) -> impl IntoElement {
    div()
        .h(px(40.))
        .flex_none()
        .p(px(6.))
        .flex()
        .gap(px(2.))
        .border_b_1()
        .border_color(c.border)
        .child(
            div()
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .bg(c.sel)
                .child(Icon::Bot.view(16.).text_color(c.fg)),
        )
        .child(div().flex_1())
        .child(
            div()
                .id("agents-close")
                .role(Role::Button)
                .aria_label(SharedString::from(t("agents.close")))
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .hover(|s| s.bg(c.hover))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Close)))
                .child(Icon::PanelRight.view(16.).text_color(c.muted)),
        )
}

fn header(count: usize, total: Option<String>, c: &'static Colors) -> impl IntoElement {
    div()
        .h(px(36.))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .relative()
                .top(px(1.))
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("agents.title")),
        )
        .child(
            div()
                .relative()
                .top(px(1.))
                .text_color(c.muted)
                .child(SharedString::from(count.to_string())),
        )
        .child(div().flex_1())
        .children(total.map(|amount| {
            div()
                .relative()
                .top(px(1.))
                .font_family("JetBrains Mono")
                .text_color(c.muted)
                .child(SharedString::from(amount))
        }))
}

fn group_title(title: &str, c: &'static Colors) -> impl IntoElement {
    div()
        .h(px(24.))
        .flex_none()
        .px(px(10.))
        .flex()
        .items_center()
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.muted)
        .child(
            div()
                .relative()
                .top(px(1.))
                .child(SharedString::from(title.to_string())),
        )
}

/// The state dot: warn while it waits, the text colour while it works, ok when
/// done, fail on error and muted before it starts.
fn dot(group: Group, c: &Colors) -> Ink {
    match group {
        Group::Waiting => c.warn,
        Group::Working => c.fg,
        Group::Done => c.ok,
        Group::Failed => c.fail,
        Group::Idle => c.muted,
    }
}

/// GPUI rounds a centred half pixel toward zero where Chrome rounds it down
/// the page, so text sits 1 px high; every line of text is nudged down.
fn mono(size: f32) -> Div {
    div()
        .relative()
        .top(px(1.))
        .font_family("JetBrains Mono")
        .text_size(px(size))
        .line_height(px(if size > 12. { 18. } else { 16. }))
}

fn agent_row(
    row: &RowView,
    selected: bool,
    cursor: bool,
    light: bool,
    c: &'static Colors,
) -> Stateful<Div> {
    let clear: Rgba = gpui::transparent_black().into();
    let (bg, border) = if row.waiting {
        (c.hover, c.strong)
    } else if selected {
        (c.sel, if cursor { c.strong } else { clear })
    } else {
        (clear, if cursor { c.strong } else { clear })
    };
    let name = SharedString::from(row.name.clone());
    div()
        .id(SharedString::from(format!("agent-{}", row.terminal)))
        .role(Role::Button)
        .aria_label(name.clone())
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .when(row.dim, |d| d.opacity(0.5))
        .hover(|s| s.bg(c.hover))
        .child(
            div()
                .h(px(18.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .size(px(7.))
                        .flex_none()
                        .rounded(px(4.))
                        .bg(dot(row.group, c)),
                )
                .child(mark(Brand::Claude, Tone::Brand, light, 12.))
                .child(mono(13.).font_weight(FontWeight::MEDIUM).child(name))
                .child(div().flex_1())
                .child(
                    mono(11.)
                        .text_color(c.muted)
                        .child(SharedString::from(row.age.clone())),
                ),
        )
        .when(!row.meta.is_empty(), |d| {
            d.child(
                mono(11.)
                    .text_color(c.muted)
                    .child(SharedString::from(row.meta.clone())),
            )
        })
        .children(row.activity.as_ref().map(|text| activity(row, text, c)))
}

fn activity(row: &RowView, text: &str, c: &'static Colors) -> impl IntoElement {
    let colour = if row.waiting {
        c.fg
    } else if row.group == Group::Failed {
        c.fail
    } else {
        c.muted
    };
    div()
        .flex()
        .gap(px(4.))
        .line_height(px(16.))
        .when(row.waiting, |d| {
            d.child(
                mono(12.)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.warn)
                    .child("!"),
            )
        })
        .child(
            div()
                .relative()
                .top(px(1.))
                .truncate()
                .text_color(colour)
                .child(SharedString::from(text.to_string())),
        )
}

fn button(id: &'static str, label: String, primary: bool, c: &'static Colors) -> Stateful<Div> {
    let clear: Rgba = gpui::transparent_black().into();
    let (bg, fg, border) = if primary {
        (c.fg, c.panel, c.fg)
    } else {
        (clear, c.fg, c.border)
    };
    let label = SharedString::from(label);
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label.clone())
        .h(px(28.))
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_color(fg)
        .font_weight(FontWeight::MEDIUM)
        .child(label)
}

fn confirm(title: &str, c: &'static Colors, cx: &mut Context<PanelView>) -> impl IntoElement {
    div()
        .id("stop-confirm-box")
        .role(Role::Group)
        .aria_label(SharedString::from(title.to_string()))
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .bg(c.hover)
        .child(
            div()
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(title.to_string())),
        )
        .child(
            div()
                .line_height(px(16.))
                .text_color(c.muted)
                .child(t("agents.stop.body")),
        )
        .child(
            div()
                .mt(px(8.))
                .flex()
                .justify_end()
                .gap(px(6.))
                .child(
                    button("stop-cancel", t("agents.stop.cancel"), false, c)
                        .child(kbd(t("agents.stop.esc"), false, c))
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Cancel))),
                )
                .child(
                    button("stop-confirm", t("agents.stop.confirm"), true, c)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Confirm))),
                ),
        )
}

fn result(
    ok: bool,
    text: &str,
    c: &'static Colors,
    cx: &mut Context<PanelView>,
) -> impl IntoElement {
    div()
        .id("stop-result")
        .role(Role::Status)
        .w_full()
        .flex_none()
        .flex()
        .gap(px(4.))
        .px(px(10.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .line_height(px(16.))
        .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::Dismiss)))
        .child(
            mono(12.)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if ok { c.ok } else { c.fail })
                .child(if ok { "√" } else { "!" }),
        )
        .child(div().child(SharedString::from(text.to_string())))
}

fn nobody(c: &'static Colors, cx: &mut Context<PanelView>) -> impl IntoElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(12.))
        .child(div().text_color(c.muted).child(t("agents.empty")))
        .child(
            button("agents-new-tab", t("agents.empty.action"), false, c)
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PanelEvent::NewTab))),
        )
}

fn footer(sounds_on: bool, c: &'static Colors) -> impl IntoElement {
    div()
        .h(px(36.))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .justify_end()
        .border_t_1()
        .border_color(c.border)
        .text_color(c.muted)
        .child(t(if sounds_on {
            "agents.sounds.on"
        } else {
            "agents.sounds.off"
        }))
}
