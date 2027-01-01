//! One conversation of the picker (History board): brand tile, title, second
//! line, and the time and turns, or the rename and delete icons on hover.

use aval_desktop_core::composer::picker::find;
use aval_desktop_core::history::{Part, Record, can_resume, project_name, turns_label, when_label};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    AnyElement, FontWeight, HighlightStyle, IntoElement, Role, SharedString, StyledText, div,
    prelude::*, px,
};

use crate::assets::Icon;
use crate::brand::{Tone, mark};
use crate::features::composer::picker_menu::brand_of;
use crate::theme::colors::{Colors, faded};

const MONO: &str = "JetBrains Mono";
pub const HEIGHT: f32 = 56.;

pub struct Row<'a> {
    pub record: &'a Record,
    pub parts: &'a [Part],
    pub selected: bool,
    pub hovered: bool,
    /// The app asks whether to delete this row: its icons stay, with the trash in red.
    pub deleting: bool,
    /// The rename field's text while this row is being renamed.
    pub editing: Option<&'a str>,
    /// Shown as an "other project" row, with its project chip.
    pub other: bool,
    pub now: i64,
    pub offset: i32,
    pub light: bool,
}

fn button(
    id: (&'static str, usize),
    icon: Icon,
    label: String,
    red: bool,
    c: &Colors,
) -> gpui::Stateful<gpui::Div> {
    let (bg, fg) = match red {
        true => (c.fail_bg, c.fail),
        false => (faded(c.muted, 0.), c.muted),
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(label))
        .size(px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .bg(bg)
        .text_color(fg)
        .child(icon.view(14.))
}

/// The pieces as one text, so they share a line and its ellipsis; the matched words in bold ink.
fn second_line(parts: &[Part], c: &Colors) -> StyledText {
    let mut text = String::new();
    let mut hits = Vec::new();
    for p in parts {
        let from = text.len();
        text.push_str(&p.text);
        if p.hit {
            let bold = HighlightStyle {
                color: Some(c.fg.into()),
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            };
            hits.push((from..text.len(), bold));
        }
    }
    StyledText::new(text).with_highlights(hits)
}

/// The row; the callbacks get the mouse coming in or out, and the click of the
/// row, of rename and of delete.
pub fn view(
    at: usize,
    r: &Row,
    c: &'static Colors,
    on_hover: impl Fn(bool, &mut gpui::App) + 'static,
    on_open: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    on_rename: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    on_delete: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let rec = r.record;
    let title = if rec.title.is_empty() {
        &rec.prompt
    } else {
        &rec.title
    };
    let agent = find(&rec.agent).map_or(rec.agent.as_str(), |a| a.name);
    let when = when_label(rec.last, r.now, r.offset);
    let turns = turns_label(rec.turns);
    let resumable = can_resume(&rec.agent);
    let lit = r.selected || r.editing.is_some();
    let hovered = r.hovered || r.deleting;
    let label = [title.as_str(), agent, &when, &turns].join(", ");
    let name = |editing: Option<&str>| match editing {
        Some(text) => div()
            .id("history-rename-field")
            .role(Role::TextInput)
            .aria_label(SharedString::from(t("history.rename.field")))
            .h(px(24.))
            .px(px(7.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .border_1()
            .border_color(c.strong)
            .bg(c.win)
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .child(div().bg(faded(c.fg, 0.2)).child(text.to_string()))
            .child(div().w(px(2.)).h(px(16.)).ml(px(1.)).bg(c.fg))
            .into_any_element(),
        None => div()
            .h(px(20.))
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .when(r.other, |d| {
                d.child(
                    div()
                        .h(px(18.))
                        .flex_none()
                        .px(px(5.))
                        .rounded(px(5.))
                        .bg(c.sel)
                        .font_family(MONO)
                        .text_size(px(11.))
                        .text_color(c.muted)
                        .child(project_name(&rec.project).to_string()),
                )
            })
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(title.clone()),
            )
            .when(!resumable, |d| {
                d.child(
                    div()
                        .h(px(18.))
                        .flex_none()
                        .px(px(6.))
                        .rounded(px(5.))
                        .bg(c.warn_bg)
                        .text_color(c.warn)
                        .text_size(px(11.))
                        .child(t("history.no_resume")),
                )
            })
            .into_any_element(),
    };
    div()
        .id(("history-row", at))
        .relative()
        .h(px(HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(12.))
        .pl(px(12.))
        .pr(px(10.))
        .rounded(px(8.))
        .role(Role::ListBoxOption)
        .aria_label(SharedString::from(label))
        .aria_selected(r.selected)
        .bg(if lit {
            c.sel
        } else if hovered {
            c.hover
        } else {
            faded(c.hover, 0.)
        })
        .on_hover(move |over, _, cx| on_hover(*over, cx))
        .on_click(move |_, w, cx| on_open(w, cx))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(14.))
                .w(px(3.))
                .h(px(28.))
                .rounded(px(2.))
                .bg(if lit { c.fg } else { faded(c.fg, 0.) }),
        )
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
                .children(brand_of(&rec.agent).map(|b| mark(b, Tone::Brand, r.light, 16.))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(name(r.editing))
                .child(
                    div()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(c.muted)
                        .child(second_line(r.parts, c)),
                ),
        )
        .when(hovered && r.editing.is_none(), |d| {
            d.child(
                div()
                    .flex()
                    .gap(px(2.))
                    .child(
                        button(
                            ("history-rename", at),
                            Icon::Pencil,
                            t_with("history.rename.aria", &[("title", title)]),
                            false,
                            c,
                        )
                        .on_click(move |_, w, cx| {
                            cx.stop_propagation();
                            on_rename(w, cx)
                        }),
                    )
                    .child(
                        button(
                            ("history-delete", at),
                            Icon::Trash2,
                            t_with("history.delete.aria", &[("title", title)]),
                            r.deleting,
                            c,
                        )
                        .on_click(move |_, w, cx| {
                            cx.stop_propagation();
                            on_delete(w, cx)
                        }),
                    ),
            )
        })
        .when(!hovered && r.editing.is_none(), |d| {
            d.child(
                div()
                    .w(px(84.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(px(2.))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(c.muted)
                    .child(div().font_family(MONO).whitespace_nowrap().child(when))
                    .child(div().child(turns)),
            )
        })
        .into_any_element()
}
