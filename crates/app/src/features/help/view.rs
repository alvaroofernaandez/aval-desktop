//! The sheet: a card over the scrim, one block per category, Esc closes it.

use aval_desktop_core::i18n::t;
use aval_desktop_core::settings::Theme;
use aval_desktop_core::shell::Section;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    Render, Role, SharedString, Window, div, prelude::*, px,
};

use crate::features::keys::{caps, kbd};
use crate::features::scrim::scrim;
use crate::theme::palette;

pub const WIDTH: f32 = 680.;
pub const HEIGHT: f32 = 560.;
const TOP: f32 = 80.;
const ROW: f32 = 32.;

pub enum HelpEvent {
    Dismissed,
}

pub struct HelpView {
    sections: Vec<Section>,
    theme: Theme,
    focus: FocusHandle,
}

impl EventEmitter<HelpEvent> for HelpView {}

impl Focusable for HelpView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl HelpView {
    pub fn new(sections: Vec<Section>, theme: Theme, cx: &mut Context<Self>) -> Self {
        HelpView {
            sections,
            theme,
            focus: cx.focus_handle(),
        }
    }

    /// The ids the sheet lists, in order.
    pub fn ids(&self) -> Vec<&'static str> {
        let rows = self.sections.iter().flat_map(|s| &s.rows);
        rows.map(|r| r.id).collect()
    }
}

impl Render for HelpView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let focus = self.focus.clone();
        let blocks = self.sections.iter().map(|section| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c.muted)
                        .child(t(section.category.key())),
                )
                .children(section.rows.iter().map(|row| {
                    div()
                        .h(px(ROW))
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(div().flex_1().min_w_0().child(row.name.clone()))
                        .child(div().flex().gap(px(4.)).children(caps(&row.binding, c)))
                }))
        });
        scrim(&focus)
            .flex()
            .justify_center()
            .pt(px(TOP))
            .bg(c.scrim)
            .child(
                div()
                    .id("help")
                    .occlude()
                    .track_focus(&focus)
                    .on_key_down(cx.listener(|_, ev: &KeyDownEvent, _, cx| {
                        if ev.keystroke.key == "escape" {
                            cx.emit(HelpEvent::Dismissed);
                        }
                    }))
                    .role(Role::Dialog)
                    .aria_label(SharedString::from(t("shell.help.title")))
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
                    .flex()
                    .flex_col()
                    .rounded(px(16.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.raised)
                    .text_size(px(13.))
                    .text_color(c.fg)
                    .overflow_hidden()
                    .child(
                        div()
                            .h(px(56.))
                            .flex_none()
                            .px(px(16.))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .border_b_1()
                            .border_color(c.border)
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(15.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(t("shell.help.title")),
                            )
                            .child(div().text_color(c.muted).child(t("shell.help.hint")))
                            .child(kbd(t("keys.glyph.esc"), false, c)),
                    )
                    .child(
                        div()
                            .id("help-list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(16.))
                            .pb(px(12.))
                            .children(blocks),
                    ),
            )
    }
}
