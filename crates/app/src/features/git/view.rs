//! The Cambios section, as the Git board draws it: the header, then the
//! staged and the unstaged files. It holds only what it draws; the window
//! reads git and hands the result in.

use aval_desktop_core::git::{Letter, Row, Side, header, step};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Theme;
use gpui::{
    ClickEvent, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement,
    KeyDownEvent, Render, Role, SharedString, Window, div, prelude::*, px,
};

use super::runner::Snapshot;
use crate::assets::Icon;
use crate::theme::colors::Colors;
use crate::theme::palette;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitEvent {
    Close,
    /// Stage the file of a row in `Unstaged`, unstage one in `Staged`.
    Toggle(Side, String),
}

impl EventEmitter<GitEvent> for GitView {}

/// What the panel has to show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Load {
    #[default]
    Loading,
    Ready(Snapshot),
    /// Git's own message.
    Failed(String),
}

pub struct GitView {
    pub load: Load,
    pub theme: Theme,
    /// Git's message of the last write that failed, until the next one works.
    pub notice: Option<String>,
    /// The focused row, an index into `Sections::rows`.
    at: usize,
    focus: FocusHandle,
}

impl Focusable for GitView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl GitView {
    pub fn new(theme: Theme, cx: &mut Context<Self>) -> Self {
        GitView {
            load: Load::Loading,
            theme,
            notice: None,
            at: 0,
            focus: cx.focus_handle(),
        }
    }

    /// The row under the cursor, as the event that toggles it.
    fn toggle(&self) -> Option<GitEvent> {
        let Load::Ready(snap) = &self.load else {
            return None;
        };
        let rows = snap.sections.rows();
        let (side, row) = rows.get(self.at.min(rows.len().saturating_sub(1)))?;
        Some(GitEvent::Toggle(*side, row.path.clone()))
    }

    fn on_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let len = match &self.load {
            Load::Ready(snap) => snap.sections.rows().len(),
            _ => 0,
        };
        let delta = match ev.keystroke.key.as_str() {
            "down" => 1,
            "up" => -1,
            "s" if !ev.keystroke.modifiers.modified() => {
                if let Some(event) = self.toggle() {
                    cx.emit(event);
                }
                return;
            }
            _ => return,
        };
        self.at = step(len, self.at, delta);
        cx.notify();
    }
}

impl Render for GitView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let mut body = div()
            .id("git-list")
            .flex_1()
            .min_h_0()
            .p(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll();
        let mut title = String::new();
        let at = self.at;
        let mut index = 0;
        if let Some(message) = &self.notice {
            body = body.child(note(message, c.fail));
        }
        match &self.load {
            Load::Loading => {}
            Load::Failed(message) => {
                body = body.child(note(message, c.fail));
            }
            Load::Ready(snap) => {
                title = header(&snap.status);
                let sections = &snap.sections;
                if sections.staged.is_empty() && sections.unstaged.is_empty() {
                    body = body.child(note(&t("git.empty"), c.muted));
                }
                for (key, side, rows) in [
                    ("git.staged", Side::Staged, &sections.staged),
                    ("git.unstaged", Side::Unstaged, &sections.unstaged),
                ] {
                    if rows.is_empty() {
                        continue;
                    }
                    body = body.child(section_title(
                        &t_with(key, &[("n", &rows.len().to_string())]),
                        c,
                    ));
                    for row in rows {
                        let (n, path) = (index, row.path.clone());
                        let click = cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.at = n;
                            cx.emit(GitEvent::Toggle(side, path.clone()));
                            cx.notify();
                        });
                        body = body.child(file_row(side, row, index == at, c, click));
                        index += 1;
                    }
                }
            }
        }
        div()
            .id("git")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.on_key(ev, cx)))
            .role(Role::Complementary)
            .aria_label(SharedString::from(t("git.title")))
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
            .child(bar(title, c, cx))
            .child(body)
    }
}

fn bar(title: String, c: &'static Colors, cx: &mut Context<GitView>) -> impl IntoElement {
    div()
        .h(px(40.))
        .flex_none()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(6.))
        .border_b_1()
        .border_color(c.border)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(if title.is_empty() {
                    t("git.title")
                } else {
                    title
                })),
        )
        .child(
            div()
                .id("git-close")
                .role(Role::Button)
                .aria_label(SharedString::from(t("git.close")))
                .size(px(28.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .hover(|s| s.bg(c.hover))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(GitEvent::Close)))
                .child(Icon::PanelRight.view(16.).text_color(c.muted)),
        )
}

fn note(text: &str, color: gpui::Rgba) -> impl IntoElement {
    div()
        .px(px(10.))
        .py(px(8.))
        .text_color(color)
        .child(SharedString::from(text.to_string()))
}

fn section_title(title: &str, c: &'static Colors) -> impl IntoElement {
    div()
        .h(px(24.))
        .flex_none()
        .px(px(10.))
        .flex()
        .items_center()
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.muted)
        .child(SharedString::from(title.to_string()))
}

/// The glyph of a status letter; its colour only, as the board says.
fn glyph(letter: Letter) -> &'static str {
    match letter {
        Letter::Added => "A",
        Letter::Deleted => "D",
        Letter::Modified | Letter::Renamed => "M",
    }
}

fn file_row(
    side: Side,
    row: &Row,
    selected: bool,
    c: &'static Colors,
    on_toggle: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let ink = match row.letter {
        Letter::Added => c.ok,
        Letter::Deleted => c.fail,
        Letter::Modified | Letter::Renamed => c.warn,
    };
    let (id, key, sign) = match side {
        Side::Staged => ("staged", "git.unstage", "\u{2212}"),
        Side::Unstaged => ("unstaged", "git.stage", "+"),
    };
    let action = SharedString::from(t_with(key, &[("name", &row.name)]));
    div()
        .id(SharedString::from(format!("git-{id}-{}", row.path)))
        .role(Role::ListItem)
        .aria_label(SharedString::from(row.path.clone()))
        .h(px(28.))
        .flex_none()
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .when(selected, |d| d.bg(c.sel))
        .hover(|s| s.bg(c.hover))
        .child(
            div()
                .w(px(12.))
                .flex_none()
                .font_family("JetBrains Mono")
                .text_color(ink)
                .child(glyph(row.letter)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .gap(px(6.))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(SharedString::from(row.name.clone()))
                .child(
                    div()
                        .text_color(c.muted)
                        .child(SharedString::from(row.folder.clone())),
                ),
        )
        .child(
            div()
                .flex_none()
                .font_family("JetBrains Mono")
                .text_size(px(11.))
                .text_color(c.muted)
                .child(SharedString::from(row.delta())),
        )
        .child(
            div()
                .id(SharedString::from(format!("git-toggle-{id}-{}", row.path)))
                .role(Role::Button)
                .aria_label(action)
                .size(px(20.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .text_color(c.muted)
                .hover(|s| s.bg(c.sel))
                .on_click(on_toggle)
                .child(sign),
        )
}
