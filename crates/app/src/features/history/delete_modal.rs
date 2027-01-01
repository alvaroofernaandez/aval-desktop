//! "¿Eliminar «…»?": asks before deleting, with the focus on "Cancelar".

use aval_desktop_core::composer::picker::find;
use aval_desktop_core::history::picker::Button;
use aval_desktop_core::history::{Record, project_name, turns_label, when_label};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    App, FontWeight, IntoElement, Role, SharedString, Window, div, prelude::*, px,
    transparent_black,
};

use crate::assets::Icon;
use crate::theme::colors::{Colors, faded};

const MONO: &str = "JetBrains Mono";
const WIDTH: f32 = 460.;
const TOP: f32 = 290.;

/// The modal over a lighter scrim than the picker's; `on_pick` gets the button clicked.
pub fn view(
    record: &Record,
    focus: Button,
    (now, offset): (i64, i32),
    c: &'static Colors,
    on_pick: impl Fn(Button, &mut Window, &mut App) + Clone + 'static,
) -> impl IntoElement {
    let agent = find(&record.agent).map_or(record.agent.as_str(), |a| a.name);
    let title = if record.title.is_empty() {
        &record.prompt
    } else {
        &record.title
    };
    let facts = [
        agent.to_string(),
        project_name(&record.project).to_string(),
        turns_label(record.turns),
        when_label(record.last, now, offset),
    ];
    let facts = facts
        .into_iter()
        .filter(|f| !f.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let button = |which: Button, label: String| {
        let (bg, text, edge) = match which {
            Button::Confirm => (c.fail, c.on_fail, transparent_black().into()),
            Button::Cancel => (transparent_black().into(), c.fg, c.border),
        };
        let press = on_pick.clone();
        div()
            .m(px(-4.))
            .p(px(2.))
            .flex_none()
            .rounded(px(12.))
            .border_2()
            .border_color(if focus == which {
                c.fg
            } else {
                transparent_black().into()
            })
            .child(
                div()
                    .id(SharedString::from(label.clone()))
                    .role(Role::Button)
                    .aria_label(SharedString::from(label.clone()))
                    .h(px(32.))
                    .flex()
                    .items_center()
                    .px(px(14.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(edge)
                    .bg(bg)
                    .text_color(text)
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .on_click(move |_, w, cx| {
                        cx.stop_propagation();
                        press(which, w, cx)
                    })
                    .child(label),
            )
    };
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_start()
        .justify_center()
        .pt(px(TOP))
        .bg(faded(c.scrim, 0.65 * c.scrim.a))
        .child(
            div()
                .id("history-delete")
                .occlude()
                .role(Role::AlertDialog)
                .aria_label(SharedString::from(t_with(
                    "history.delete.title",
                    &[("title", title)],
                )))
                .w(px(WIDTH))
                .h_auto()
                .flex()
                .flex_col()
                .gap(px(14.))
                .p(px(20.))
                .rounded(px(14.))
                .border_1()
                .border_color(c.border)
                .bg(c.raised)
                .text_color(c.fg)
                .child(
                    div()
                        .flex()
                        .gap(px(12.))
                        .items_start()
                        .child(
                            div()
                                .size(px(36.))
                                .flex_none()
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(10.))
                                .bg(c.fail_bg)
                                .text_color(c.fail)
                                .child(Icon::Trash2.view(18.)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .line_height(px(22.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t_with("history.delete.title", &[("title", title)])),
                                )
                                .child(
                                    div()
                                        .font_family(MONO)
                                        .text_size(px(11.))
                                        .line_height(px(16.))
                                        .text_color(c.muted)
                                        .child(facts),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(c.muted)
                        .child(t("history.delete.body")),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .child(button(Button::Cancel, t("history.delete.cancel")))
                        .child(button(Button::Confirm, t("history.delete.confirm"))),
                ),
        )
}
