//! The window dialog, 520 px wide, as the Modals board draws it. The model in
//! `aval_desktop_core::dialogs` owns phase, focus and keys; this draws it.

use std::collections::HashMap;

use aval_desktop_core::dialogs::{Host, Key, Outcome, Request, Role as ButtonRole, Target};
use aval_desktop_core::i18n::t;
use aval_desktop_core::settings::Theme;
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Stateful, Window, div, prelude::*, px,
    transparent_black,
};

use crate::assets::Icon;
use crate::theme::colors::Colors;
use crate::theme::palette;

pub const WIDTH: f32 = 520.;
const MONO: &str = "JetBrains Mono";

pub enum Safety {
    Undoable(String),
    Irreversible(String),
}

/// What a request says; the copy comes through `t(key)` from the caller.
pub struct Content {
    pub icon: Icon,
    pub title: String,
    pub subtitle: String,
    /// Where the request comes from, as a chip.
    pub origin: Option<String>,
    /// The exact command or files, in mono; a line starting with `#` is muted.
    pub does: Vec<String>,
    pub data: Vec<(String, String)>,
    pub safety: Safety,
    /// One label per button of the request, in order.
    pub labels: Vec<String>,
}

pub enum DialogEvent {
    /// Run this button.
    Activate(String),
    /// Closed; the focus goes back to this opener.
    Closed(String),
}

pub struct DialogView {
    host: Host,
    contents: HashMap<String, Content>,
    theme: Theme,
    focus: FocusHandle,
}

impl EventEmitter<DialogEvent> for DialogView {}

impl Focusable for DialogView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl DialogView {
    pub fn new(request: Request, content: Content, theme: Theme, cx: &mut Context<Self>) -> Self {
        let mut view = DialogView {
            host: Host::default(),
            contents: HashMap::new(),
            theme,
            focus: cx.focus_handle(),
        };
        view.request(request, content, cx);
        view
    }

    /// Opens the request now, or after the open one closes.
    pub fn request(&mut self, request: Request, content: Content, cx: &mut Context<Self>) {
        self.contents.insert(request.id.clone(), content);
        self.host.request(request);
        cx.notify();
    }

    pub fn focus(&self) -> Option<&Target> {
        self.host.focus()
    }

    pub fn current_id(&self) -> Option<String> {
        self.host.current().map(|r| r.id.clone())
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        let key = match ks.key.as_str() {
            "tab" if ks.modifiers.shift => Key::ShiftTab,
            "tab" => Key::Tab,
            "escape" => Key::Esc,
            "enter" => Key::Enter,
            _ => return,
        };
        self.apply(key, cx);
    }

    /// A click on button `id`: Cancel closes like Esc, any other runs.
    fn press(&mut self, id: &str, cx: &mut Context<Self>) {
        let role = self
            .host
            .current()
            .and_then(|r| r.buttons.iter().find(|b| b.id == id))
            .map(|b| b.role);
        match role {
            Some(ButtonRole::Cancel) => self.apply(Key::Esc, cx),
            Some(_) => cx.emit(DialogEvent::Activate(id.to_string())),
            None => {}
        }
    }

    fn apply(&mut self, key: Key, cx: &mut Context<Self>) {
        let closing = self.host.current().map(|r| r.id.clone());
        match self.host.key(key) {
            Outcome::Activate(id) => cx.emit(DialogEvent::Activate(id)),
            Outcome::Close(opener) => {
                if let Some(id) = closing {
                    self.contents.remove(&id);
                }
                cx.emit(DialogEvent::Closed(opener));
            }
            Outcome::Moved | Outcome::Ignored => {}
        }
        cx.notify();
    }
}

impl Render for DialogView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let shown = self
            .host
            .current()
            .and_then(|r| self.contents.get(&r.id).map(|content| (r, content)));
        let Some((request, content)) = shown else {
            return div().into_any_element();
        };
        // The dialog is modal: the keys stay with it until it closes.
        if !self.focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        let focused = self.host.focus();
        let (tone, bg) = match request.destructive {
            true => (c.fail, c.fail_bg),
            false => (c.warn, c.warn_bg),
        };
        let tile = tile(content.icon, tone, bg);
        let origin = content.origin.as_deref().map(|o| origin_chip(o, c));
        div()
            .id("dialog")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.on_key(event, cx)))
            .role(if request.destructive {
                Role::AlertDialog
            } else {
                Role::Dialog
            })
            .aria_label(SharedString::from(content.title.clone()))
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(20.))
            .rounded(px(12.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(13.))
            .line_height(px(20.))
            .child(heading(tile, &content.title, &content.subtitle, c).children(origin))
            .when(!content.does.is_empty(), |d| {
                d.child(does(&content.does, c))
            })
            .when(!content.data.is_empty(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .children(content.data.iter().map(|(k, v)| datum(k, v, c))),
                )
            })
            .child(safety(&content.safety, c))
            .child(footer(request, content, focused, c, cx))
            .into_any_element()
    }
}

/// The 28 px square with the icon of what the dialog is about.
pub(crate) fn tile(icon: Icon, tone: impl Into<Hsla>, bg: impl Into<Hsla>) -> Div {
    div()
        .size(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(bg.into())
        .child(icon.view(16.).text_color(tone.into()))
}

pub(crate) fn heading(tile: Div, title: &str, subtitle: &str, c: &'static Colors) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .min_h(px(44.))
        .child(tile)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(16.))
                        .line_height(px(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_string()),
                )
                .child(div().text_color(c.muted).child(subtitle.to_string())),
        )
}

/// Where the request comes from, at the right of the heading.
fn origin_chip(origin: &str, c: &'static Colors) -> Div {
    div()
        .flex_none()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(6.))
        .border_1()
        .border_color(c.border)
        .font_family(MONO)
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(c.muted)
        .child(origin.to_string())
}

/// The exact command or files, in mono on the panel.
fn does(lines: &[String], c: &'static Colors) -> impl IntoElement {
    div()
        .px(px(12.))
        .py(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .bg(c.panel)
        .font_family(MONO)
        .text_size(px(12.))
        .line_height(px(18.))
        .children(lines.iter().map(|line| {
            let muted = line.starts_with('#');
            div()
                .when(muted, |d| d.text_color(c.muted))
                .child(line.clone())
        }))
}

fn datum(label: &str, value: &str, c: &'static Colors) -> impl IntoElement {
    div()
        .flex()
        .h(px(22.))
        .gap(px(8.))
        .text_size(px(12.))
        .line_height(px(18.))
        .child(
            div()
                .w(px(120.))
                .flex_none()
                .text_color(c.muted)
                .child(label.to_string()),
        )
        .child(div().font_family(MONO).child(value.to_string()))
}

/// The mandatory safety line: a green shield if undoable, a red triangle if not.
pub(crate) fn safety(safety: &Safety, c: &'static Colors) -> Div {
    let (icon, tone, text) = match safety {
        Safety::Undoable(text) => (Icon::ShieldCheck, c.ok, text),
        Safety::Irreversible(text) => (Icon::TriangleAlert, c.fail, text),
    };
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(c.muted)
        .child(icon.view(14.).text_color(tone))
        .child(div().flex_1().min_w_0().child(text.clone()))
}

fn footer(
    request: &Request,
    content: &Content,
    focused: Option<&Target>,
    c: &'static Colors,
    cx: &mut Context<DialogView>,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .pt(px(4.))
        .child(hint(t("dialogs.hint.cancel"), false, c))
        .children(
            request
                .buttons
                .iter()
                .zip(&content.labels)
                .map(|(button, label)| {
                    let on = focused == Some(&Target::Button(button.id.clone()));
                    let id = button.id.clone();
                    let press = cx.listener(move |this, _, _, cx| this.press(&id, cx));
                    let look = match button.role {
                        ButtonRole::Primary if request.destructive => Look::Danger,
                        ButtonRole::Primary => Look::Solid,
                        _ => Look::Outline,
                    };
                    ring(action(label, look, c).on_click(press), on, c)
                }),
        )
}

/// The key that closes the dialog and what it does, at the left of the buttons: a filled key in
/// the window dialog (Modals), an outlined one where something is lost (ModalsDestructive).
pub(crate) fn hint(label: String, outlined: bool, c: &'static Colors) -> Div {
    div()
        .flex_1()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(11.))
        .line_height(px(16.))
        .text_color(c.muted)
        .child(
            div()
                .h(px(16.))
                .min_w(px(16.))
                .px(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .map(|key| match outlined {
                    true => key.border_1().border_color(c.border),
                    false => key.bg(c.sel),
                })
                .font_family(MONO)
                .child(t("dialogs.hint.key")),
        )
        .child(label)
}

/// How a dialog button looks: outlined, solid, or solid red when it destroys.
#[derive(Clone, Copy)]
pub(crate) enum Look {
    Outline,
    Solid,
    Danger,
}

pub(crate) fn action(label: &str, look: Look, c: &'static Colors) -> Stateful<Div> {
    let clear = transparent_black();
    let (bg, text, edge) = match look {
        Look::Danger => (c.fail.into(), c.on_fail, clear),
        Look::Solid => (c.fg.into(), c.win, clear),
        Look::Outline => (clear, c.fg, c.border.into()),
    };
    div()
        .id(SharedString::from(label.to_string()))
        .role(Role::Button)
        .aria_label(SharedString::from(label.to_string()))
        .h(px(32.))
        .flex()
        .items_center()
        .px(px(14.))
        .rounded(px(8.))
        .border_1()
        .border_color(edge)
        .bg(bg)
        .text_color(text)
        .font_weight(FontWeight::MEDIUM)
        .child(label.to_string())
}

/// The 2 px ring of the focused button, in `fg` and 2 px outside it; it takes no room.
pub(crate) fn ring(button: Stateful<Div>, focused: bool, c: &'static Colors) -> Div {
    div()
        .m(px(-4.))
        .p(px(2.))
        .flex_none()
        .rounded(px(12.))
        .border_2()
        .border_color(if focused {
            c.fg.into()
        } else {
            transparent_black()
        })
        .child(button)
}
