//! The toasts: a stack at the window's bottom right, newest at the bottom
//! (Toasts board). A toast never takes the focus: it is drawn, hovered and
//! clicked, but nothing in it is focusable.

use aval_desktop_core::i18n::t;
use aval_desktop_core::inbox::{Toast, ToastIcon};
use gpui::{
    Animation, AnimationExt, App, ClickEvent, Context, FontWeight, IntoElement, Role, SharedString,
    Window, div, prelude::*, px,
};

use crate::assets::Icon;
use crate::features::water::view::dark;
use crate::features::water::water_color;
use crate::theme::colors::Colors;
use crate::theme::motion::{FADE, FADE_RISE};

pub const WIDTH: f32 = 360.;
pub const HEIGHT: f32 = 62.;
pub const GAP: f32 = 8.;
pub const MARGIN: f32 = 20.;
/// The fade-in, in ms, and how far the toast rises while it fades.
pub const ENTER_MS: u64 = FADE.ms;
pub const ENTER_RISE: f32 = FADE_RISE;

/// Opacity and distance still to rise at `t` (0 to 1) of the enter; reduced
/// motion shows the toast whole at once.
pub fn enter(reduce: bool, t: f32) -> (f32, f32) {
    if reduce {
        return (1., 0.);
    }
    let t = t.clamp(0., 1.);
    (t, ENTER_RISE * (1. - t))
}

/// What a toast can ask of the view that holds the stack.
pub struct Handlers<V: 'static> {
    pub hover: fn(&mut V, u64, bool, &mut Context<V>),
    pub close: fn(&mut V, u64, &mut Context<V>),
    pub act: fn(&mut V, u64, &mut Context<V>),
}

/// The stack, or nothing when no toast is on screen.
pub fn stack<V: 'static>(
    items: &[Toast],
    c: &'static Colors,
    reduce: bool,
    on: &Handlers<V>,
    cx: &mut Context<V>,
) -> Option<impl IntoElement + use<V>> {
    if items.is_empty() {
        return None;
    }
    let (hover, close, act) = (on.hover, on.close, on.act);
    let rows: Vec<_> = items
        .iter()
        .map(|toast| {
            let id = toast.id;
            let row = one(toast, c)
                .id(("toast", id as usize))
                .on_hover(cx.listener(move |v, on: &bool, _, cx| hover(v, id, *on, cx)));
            let row = row.when(toast.action.is_some(), |d| {
                d.child(action(
                    toast,
                    c,
                    cx.listener(move |v, _, _, cx| act(v, id, cx)),
                ))
            });
            let row = row.child(close_button(
                id,
                c,
                cx.listener(move |v, _, _, cx| close(v, id, cx)),
            ));
            row.with_animation(
                ("toast-in", id as usize),
                Animation::new(FADE.duration(false)),
                move |row, t| {
                    let (opacity, rise) = enter(reduce, t);
                    row.opacity(opacity).mt(px(rise))
                },
            )
        })
        .collect();
    Some(
        div()
            .id("toasts")
            .role(Role::Region)
            .aria_label(SharedString::from(t("inbox.toast.region")))
            .absolute()
            .right(px(MARGIN))
            .bottom(px(MARGIN))
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .justify_end()
            .gap(px(GAP))
            .children(rows),
    )
}

fn glyph(icon: ToastIcon, c: &Colors) -> (&'static str, gpui::Rgba) {
    match icon {
        ToastIcon::Info => ("i", c.fg),
        ToastIcon::Done => ("√", c.ok),
        ToastIcon::Error => ("×", c.fail),
        ToastIcon::Water => ("", water_color(dark(c))),
    }
}

fn one(toast: &Toast, c: &'static Colors) -> gpui::Div {
    let (mark, tint) = glyph(toast.icon, c);
    div()
        .relative()
        .h(px(HEIGHT))
        .w_full()
        .flex_none()
        .px(px(14.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(12.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .text_color(c.fg)
        .child(
            div()
                .size(px(22.))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .bg(c.sel)
                .text_color(tint)
                .font_family("JetBrains Mono")
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(13.))
                .child(mark)
                .when(toast.icon == ToastIcon::Water, |d| {
                    d.child(Icon::GlassWater.view(14.).text_color(tint))
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(toast.title.clone()),
                )
                .children(toast.sub.clone().map(|sub| {
                    // An agent's figures are code-like: the board sets them in mono, 11 px.
                    let mono = toast.icon == ToastIcon::Done;
                    div()
                        .overflow_hidden()
                        .when(mono, |d| d.font_family("JetBrains Mono"))
                        .text_size(px(if mono { 11. } else { 12. }))
                        .line_height(px(16.))
                        .text_color(c.muted)
                        .child(sub)
                })),
        )
}

fn action(
    toast: &Toast,
    c: &'static Colors,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let label = toast.action.as_ref().map(|a| a.label.clone());
    div()
        .id("toast-action")
        .h(px(28.))
        .flex_none()
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .text_size(px(12.))
        .hover(|d| d.bg(c.hover))
        .on_click(on_click)
        .children(label)
}

fn close_button(
    id: u64,
    c: &'static Colors,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(("toast-close", id as usize))
        .role(Role::Button)
        .aria_label(SharedString::from(t("inbox.toast.close")))
        .size(px(22.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .text_color(c.muted)
        .hover(|d| d.bg(c.hover))
        .on_click(on_click)
        .child("×")
}
