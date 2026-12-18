//! The title bar: its data (`TitleBarModel`) and, below, its view.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::update::Update;
use aval_desktop_protocol::link::LinkState;

use aval_desktop_core::settings::Theme;
use gpui::{
    ClickEvent, Context, Div, EventEmitter, FontWeight, Hsla, IntoElement, Render, Role,
    SharedString, Stateful, Window, div, prelude::*, px,
};

use crate::assets::Icon;
use crate::theme::colors::Colors;
use crate::theme::palette;

/// The colour role of a chip's glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Warn,
    Fail,
}

/// The core chip: glyph, its tone and the text beside it.
pub type Chip = (&'static str, Tone, String);

/// The chip the TitleBar board draws when the link is not Ready.
pub fn chip(link: &LinkState) -> Option<Chip> {
    match link {
        LinkState::Ready => None,
        LinkState::Connecting => Some(("…", Tone::Muted, t("core.state.connecting"))),
        LinkState::Reconnecting { retry_in } => Some((
            "!",
            Tone::Warn,
            t_with(
                "core.state.reconnecting",
                &[("seconds", &retry_in.as_secs().to_string())],
            ),
        )),
        LinkState::Mismatch => Some(("×", Tone::Fail, t("core.state.mismatch.chip"))),
        LinkState::Unresponsive => Some(("×", Tone::Fail, t("core.state.unreachable"))),
    }
}

/// The update button's look: what it says and how it is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateLook {
    /// A new version: outlined, with an up arrow.
    Available,
    /// Filling as the download goes, `percent` of the width.
    Progress(u8),
    /// Installed: green, with a restart arrow.
    Restart,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdatePill {
    pub label: String,
    /// The tooltip: which version.
    pub tip: String,
    pub look: UpdateLook,
}

/// The button for `update`; none while there is nothing to do.
pub fn update_pill(update: &Update) -> Option<UpdatePill> {
    let pill = update.pill()?;
    let named = [("version", pill.version.as_str())];
    let (label, tip, look) = match pill.percent {
        _ if pill.label_key == "update.pill.available" => (
            t(pill.label_key),
            t_with("update.pill.available.hint", &named),
            UpdateLook::Available,
        ),
        Some(percent) => (
            t_with(pill.label_key, &[("percent", &percent.to_string())]),
            t_with("update.pill.updating.hint", &named),
            UpdateLook::Progress(percent),
        ),
        None => (
            t(pill.label_key),
            t_with("update.pill.restart.hint", &named),
            UpdateLook::Restart,
        ),
    };
    Some(UpdatePill { label, tip, look })
}

/// The space button: its name and the warn dot of an agent waiting.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    pub name: String,
    pub needs_you: bool,
}

/// One tab: its title, its icon and the warn `!` of an agent waiting.
#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub title: String,
    pub icon: Icon,
    pub needs_you: bool,
}

/// A button that may be unavailable: before G1 there is no new tab or space,
/// so it stays disabled and says why in its tooltip (issue #4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub enabled: bool,
    pub tip: Option<String>,
}

impl Control {
    pub fn available() -> Self {
        Control {
            enabled: true,
            tip: None,
        }
    }

    pub fn unavailable() -> Self {
        Control {
            enabled: false,
            tip: Some(t("titlebar.unavailable")),
        }
    }
}

/// A name being typed over a tab or the space button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub text: String,
    /// The last Enter found it empty.
    pub invalid: bool,
}

/// Everything the title bar draws.
#[derive(Clone, Debug, PartialEq)]
pub struct TitleBarModel {
    pub space: Space,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub chip: Option<Chip>,
    /// Unread notices (#36); the badge is hidden at 0.
    pub bell: u32,
    /// Decisions waiting (#10); the pill is hidden at 0.
    pub decisions: u32,
    pub new_tab: Control,
    /// The close button of each tab: core closes a tab by closing its panes.
    pub close_tab: Control,
    /// The name typed over the active tab, and over the space button.
    pub edit_tab: Option<Edit>,
    pub edit_space: Option<Edit>,
    /// The update button (#37); none when there is nothing to do.
    pub update: Option<UpdatePill>,
}

impl TitleBarModel {
    pub fn new(link: &LinkState, space: Space, tabs: Vec<Tab>, active: usize) -> Self {
        TitleBarModel {
            space,
            tabs,
            active,
            chip: chip(link),
            bell: 0,
            decisions: 0,
            new_tab: Control::unavailable(),
            close_tab: Control::unavailable(),
            edit_tab: None,
            edit_space: None,
            update: None,
        }
    }
}

/// The accessible name of the close button of the tab titled `title`.
pub fn close_label(title: &str) -> String {
    t_with("titlebar.close_tab", &[("name", title)])
}

/// The TitleBar board's decisions pill border: the warn colour at 40%.
const PILL_BORDER_ALPHA: f32 = 0.4;

/// What the title bar asks of the window.
pub enum TitleBarEvent {
    /// The decisions pill was clicked.
    Decisions,
    /// The bell was clicked.
    Bell,
    /// The update button was clicked.
    Update,
    /// The new tab button was clicked.
    NewTab,
    /// Tab `n` of the shown space was clicked.
    PickTab(usize),
    /// The close button of tab `n` was clicked.
    CloseTab(usize),
    /// Tab `n` was double clicked.
    RenameTab(usize),
    /// The space button was double clicked.
    RenameSpace,
    /// The right panel button was clicked.
    RightPanel,
    /// The layout button was clicked: show or hide the sidebar.
    Sidebar,
}

impl EventEmitter<TitleBarEvent> for TitleBarView {}

/// The title bar, 36 px high, as the TitleBar board draws it.
pub struct TitleBarView {
    pub model: TitleBarModel,
    /// Pinned by the caller: the window's `appearance.theme` setting.
    pub theme: Theme,
}

impl Render for TitleBarView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let m = &self.model;
        div()
            .w_full()
            .h(px(36.))
            .flex_none()
            .pl(px(14.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .bg(c.win)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(12.))
            .child(
                div()
                    .w(px(58.))
                    .flex_none()
                    .flex()
                    .gap(px(8.))
                    .children((0..3).map(|_| div().size(px(12.)).rounded(px(6.)).bg(c.border))),
            )
            .child(space(&m.space, m.edit_space.as_ref(), c, cx))
            .child(div().w(px(1.)).h(px(16.)).flex_none().bg(c.border))
            .child(tabs(
                &m.tabs,
                m.active,
                (&m.new_tab, &m.close_tab),
                m.edit_tab.as_ref(),
                c,
                cx,
            ))
            .child(div().flex_1())
            .children(m.chip.as_ref().map(|chip| core_chip(chip, c)))
            .when(m.decisions > 0, |d| {
                let open = cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::Decisions));
                d.child(pill(m.decisions, c).on_click(open))
            })
            .children(m.update.as_ref().map(|u| {
                let open = cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::Update));
                update_button(u, c).on_click(open)
            }))
            .child(
                icon_button("layout", t("titlebar.layout"), Icon::Columns2, c)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::Sidebar))),
            )
            .child(
                bell(m.bell, c).on_click(cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::Bell))),
            )
            .child(palette_button(c))
            .child(
                icon_button(
                    "right-panel",
                    t("titlebar.right_panel"),
                    Icon::PanelRight,
                    c,
                )
                .on_click(cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::RightPanel))),
            )
    }
}

/// A tooltip: a raised card holding `text`.
pub struct Tip {
    text: SharedString,
    c: &'static Colors,
}

impl Tip {
    pub fn new(text: impl Into<SharedString>, c: &'static Colors) -> Self {
        Tip {
            text: text.into(),
            c,
        }
    }
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let c = self.c;
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(12.))
            .child(self.text.clone())
    }
}

/// A `button` that `control` disables says why on hover and to a screen reader.
pub fn unavailable(button: Stateful<Div>, control: &Control, c: &'static Colors) -> Stateful<Div> {
    let Some(tip) = control.tip.clone().filter(|_| !control.enabled) else {
        return button;
    };
    let text = SharedString::from(tip);
    button.aria_description(text.clone()).tooltip(move |_, cx| {
        cx.new(|_| Tip {
            text: text.clone(),
            c,
        })
        .into()
    })
}

/// A line of text one pixel down: GPUI rounds a centred half pixel toward
/// zero where Chrome rounds it down the page, so text sits 1 px high.
fn label(text: impl Into<SharedString>) -> Div {
    div().relative().top(px(1.)).child(text.into())
}

/// What a name being typed looks like: the text and a caret.
fn typed(edit: &Edit) -> Div {
    label(format!("{}\u{258f}", edit.text))
}

fn space(
    space: &Space,
    edit: Option<&Edit>,
    c: &Colors,
    cx: &mut Context<TitleBarView>,
) -> impl IntoElement {
    let aria = if space.needs_you {
        t_with("titlebar.space", &[("name", &space.name)])
    } else {
        space.name.clone()
    };
    div()
        .id("space")
        .role(Role::Button)
        .aria_label(SharedString::from(aria))
        .h(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(4.))
        .pr(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(match edit {
            Some(e) if e.invalid => c.fail,
            _ => c.border,
        })
        .bg(c.panel)
        .font_weight(FontWeight::MEDIUM)
        .on_click(cx.listener(|_, ev: &ClickEvent, _, cx| {
            if ev.click_count() == 2 {
                cx.emit(TitleBarEvent::RenameSpace);
            }
        }))
        .child(
            div()
                .size(px(20.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .bg(c.fg)
                .text_color(c.win)
                .font_family("JetBrains Mono")
                .child(
                    space
                        .name
                        .chars()
                        .next()
                        .map(String::from)
                        .unwrap_or_default(),
                ),
        )
        .child(match edit {
            Some(edit) => typed(edit),
            None => label(space.name.clone()),
        })
        .when(space.needs_you, |d| {
            d.child(div().size(px(6.)).rounded(px(3.)).bg(c.warn))
        })
}

fn tabs(
    tabs: &[Tab],
    active: usize,
    (new_tab, close_tab): (&Control, &Control),
    edit: Option<&Edit>,
    c: &'static Colors,
    cx: &mut Context<TitleBarView>,
) -> impl IntoElement {
    div()
        .id("tabs")
        .role(Role::TabList)
        .aria_label(SharedString::from(t("titlebar.tabs")))
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(4.))
        .children(tabs.iter().enumerate().map(|(i, tab)| {
            let on = i == active;
            let group = SharedString::from(format!("tab-{i}"));
            div()
                .id(("tab", i))
                .group(group.clone())
                .relative()
                .role(Role::Tab)
                .aria_selected(on)
                .on_click(cx.listener(move |_, ev: &ClickEvent, _, cx| {
                    cx.emit(if ev.click_count() == 2 {
                        TitleBarEvent::RenameTab(i)
                    } else {
                        TitleBarEvent::PickTab(i)
                    })
                }))
                .h(px(28.))
                .max_w(px(200.))
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .rounded(px(8.))
                .border_1()
                .when(on, |d| {
                    let border = match edit {
                        Some(e) if e.invalid => c.fail,
                        _ => c.border,
                    };
                    d.border_color(border).bg(c.raised).text_color(c.fg)
                })
                .when(!on, |d| {
                    d.border_color(gpui::transparent_black())
                        .text_color(c.muted)
                })
                .child(
                    tab.icon
                        .view(14.)
                        .text_color(if on { c.fg } else { c.muted }),
                )
                .child(match edit.filter(|_| on) {
                    Some(edit) => typed(edit),
                    // Cut with an ellipsis at the tab's width, never over its neighbour.
                    None => label(tab.title.clone()).min_w_0().truncate(),
                })
                .when(tab.needs_you, |d| {
                    d.child(
                        label("!")
                            .text_color(c.warn)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                })
                .when(close_tab.enabled && !(on && edit.is_some()), |d| {
                    d.child(close_button(i, &tab.title, group, c, cx))
                })
        }))
        .child(
            unavailable(
                icon_button_sized("new-tab", t("titlebar.new_tab"), Icon::Plus, 14., c).flex_none(),
                new_tab,
                c,
            )
            .when(new_tab.enabled, |b| {
                b.on_click(cx.listener(|_, _, _, cx| cx.emit(TitleBarEvent::NewTab)))
            }),
        )
}

/// The x over a tab's right edge. It takes no room, so the tab keeps the
/// board's width, and it only shows while the pointer is over the tab.
fn close_button(
    i: usize,
    title: &str,
    group: SharedString,
    c: &'static Colors,
    cx: &mut Context<TitleBarView>,
) -> impl IntoElement {
    div()
        .id(("close-tab", i))
        .role(Role::Button)
        .aria_label(SharedString::from(close_label(title)))
        .absolute()
        .right(px(4.))
        .top(px(5.))
        .size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .bg(c.raised)
        .opacity(0.)
        .group_hover(group, |s| s.opacity(1.))
        .hover(|s| s.bg(c.hover))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.stop_propagation();
            cx.emit(TitleBarEvent::CloseTab(i));
        }))
        .child(Icon::X.view(10.).text_color(c.muted))
}

fn core_chip((glyph, tone, text): &Chip, c: &Colors) -> impl IntoElement {
    div()
        // The board gives the chip `height: 24px` content-box: 26 with its border.
        .h(px(26.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(c.border)
        .bg(c.panel)
        .child(
            div()
                .text_color(match tone {
                    Tone::Muted => c.muted,
                    Tone::Warn => c.warn,
                    Tone::Fail => c.fail,
                })
                .font_family("JetBrains Mono")
                .font_weight(FontWeight::SEMIBOLD)
                .child(*glyph),
        )
        .child(label(text.clone()))
}

fn pill(n: u32, c: &Colors) -> Stateful<Div> {
    let n = n.to_string();
    div()
        .id("decisions")
        .role(Role::Status)
        .aria_label(SharedString::from(t_with(
            "titlebar.decisions.label",
            &[("n", &n)],
        )))
        .h(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(8.))
        .rounded(px(12.))
        .border_1()
        .border_color(Hsla::from(c.warn).opacity(PILL_BORDER_ALPHA))
        .bg(c.warn_bg)
        .text_color(c.warn)
        .font_weight(FontWeight::MEDIUM)
        .child(div().size(px(6.)).rounded(px(3.)).bg(c.warn))
        .child(t_with("titlebar.decisions", &[("n", &n)]))
}

/// The update button, 22 px high: outlined, filling with the download, or green.
pub fn update_button(u: &UpdatePill, c: &'static Colors) -> Stateful<Div> {
    let tip = SharedString::from(u.tip.clone());
    let (icon, edge, bg, text) = match u.look {
        UpdateLook::Available => (Some(Icon::CircleArrowUp), c.strong, c.panel, c.fg),
        UpdateLook::Progress(_) => (None, c.border, c.panel, c.fg),
        UpdateLook::Restart => (
            Some(Icon::RotateCcw),
            gpui::transparent_black().into(),
            c.ok_bg,
            c.ok,
        ),
    };
    div()
        .id("update")
        .role(match u.look {
            UpdateLook::Progress(_) => Role::ProgressIndicator,
            _ => Role::Button,
        })
        .aria_label(SharedString::from(u.label.clone()))
        .aria_description(tip.clone())
        .tooltip(move |_, cx| {
            cx.new(|_| Tip {
                text: tip.clone(),
                c,
            })
            .into()
        })
        .relative()
        .h(px(22.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(if icon.is_some() { 7. } else { 10. }))
        .pr(px(10.))
        .rounded(px(11.))
        .overflow_hidden()
        .border_1()
        .border_color(edge)
        .bg(bg)
        .text_color(text)
        .font_weight(FontWeight::MEDIUM)
        .when_some(progress(u.look), |d, percent| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(gpui::relative(f32::from(percent) / 100.))
                    .bg(c.sel),
            )
        })
        .children(icon.map(|i| i.view(13.).text_color(text)))
        .child(div().relative().child(u.label.clone()))
}

/// How much of the button the download has filled.
fn progress(look: UpdateLook) -> Option<u8> {
    match look {
        UpdateLook::Progress(percent) => Some(percent.min(100)),
        _ => None,
    }
}

fn icon_button(id: &'static str, label: String, icon: Icon, c: &Colors) -> Stateful<Div> {
    icon_button_sized(id, label, icon, 16., c)
}

fn icon_button_sized(
    id: &'static str,
    label: String,
    icon: Icon,
    size: f32,
    c: &Colors,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(label))
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .text_color(c.muted)
        .hover(|s| s.bg(c.hover))
        .child(icon.view(size).text_color(c.muted))
}

fn bell(count: u32, c: &Colors) -> Stateful<Div> {
    div()
        .id("bell")
        .role(Role::Button)
        .aria_label(SharedString::from(t_with(
            "titlebar.bell",
            &[("n", &count.to_string())],
        )))
        .relative()
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .hover(|s| s.bg(c.hover))
        .child(Icon::Bell.view(16.).text_color(c.fg))
        .when(count > 0, |d| {
            d.child(
                div()
                    .absolute()
                    .top(px(1.))
                    .right_0()
                    .min_w(px(14.))
                    .h(px(14.))
                    .px(px(3.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(c.fg)
                    .text_color(c.win)
                    .text_size(px(10.))
                    .line_height(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(count.to_string()),
            )
        })
}

fn palette_button(c: &Colors) -> impl IntoElement {
    div()
        .id("palette")
        .role(Role::Button)
        .aria_label(SharedString::from(t("titlebar.palette")))
        .h(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(8.))
        .rounded(px(8.))
        .text_color(c.muted)
        .hover(|s| s.bg(c.hover))
        .child(Icon::Command.view(16.).text_color(c.muted))
        .child(
            div()
                .px(px(5.))
                .py(px(1.))
                .rounded(px(6.))
                .border_1()
                .border_color(c.border)
                .font_family("JetBrains Mono")
                .text_size(px(11.))
                .line_height(px(14.))
                .child(t("titlebar.palette.kbd")),
        )
}
