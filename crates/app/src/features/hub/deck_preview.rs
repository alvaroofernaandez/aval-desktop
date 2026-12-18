// board-colours: Decks
//! The slide preview and thumbnail strip of Decks (#12): the deck's own dark slide, drawn the
//! way the board draws it whatever the app's theme.

use aval_desktop_core::hub_decks::{Look, Slide, Tone, look, thumb_shape};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    Context, Div, FontWeight, Rgba, Role, SharedString, Stateful, div, prelude::*, px, rgb,
};

use super::shell::HubView;
use crate::theme::colors::{Colors, faded};

const MONO: &str = "JetBrains Mono";
const INK: u32 = 0xF2F2EE;

fn paper() -> Rgba {
    rgb(0x14161A)
}

fn ink(a: f32) -> Rgba {
    faded(rgb(INK), a)
}

fn good() -> Rgba {
    rgb(0x98BB6C)
}

fn tone(t: Tone) -> Rgba {
    match t {
        Tone::Good => good(),
        Tone::Warn => rgb(0xE6C384),
        Tone::Muted => ink(0.35),
        Tone::Plain => ink(0.6),
    }
}

fn heading(text: &str, size: f32, line: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(line))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.to_string())
}

/// The large slide, 640 by 360 as the board draws it.
pub fn slide_card(slide: &Slide, at: usize, total: usize, stem: &str) -> Stateful<Div> {
    let title = |size, line| heading(&slide.title, size, line);
    let lede = |size, line| {
        div()
            .mt(px(14.))
            .text_size(px(size))
            .line_height(px(line))
            .child(slide.lede.clone())
    };
    let body = match look(&slide.layout) {
        Look::Cover => div()
            .flex_1()
            .flex()
            .flex_col()
            .justify_center()
            .child(div().w(px(48.)).h(px(4.)).bg(good()))
            .child(title(42., 48.).mt(px(18.)))
            .child(lede(15., 22.).text_color(ink(0.7))),
        Look::Statement => div().flex_1().flex().items_center().child(
            title(32., 40.)
                .border_l(px(4.))
                .border_color(good())
                .pl(px(22.)),
        ),
        Look::Closing => div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_center()
            .child(title(34., 42.))
            .child(lede(15., 22.).text_color(good())),
        Look::Cards => div()
            .flex()
            .flex_col()
            .child(title(28., 34.).mt(px(14.)))
            .child(
                div()
                    .mt(px(22.))
                    .flex()
                    .gap(px(12.))
                    .children(slide.items.iter().map(|item| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(176.))
                            .p(px(14.))
                            .overflow_hidden()
                            .bg(ink(0.05))
                            .border_t(px(3.))
                            .border_color(tone(item.tone))
                            .child(heading(&item.title, 16., 22.))
                            .child(
                                div()
                                    .mt(px(8.))
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .text_color(ink(0.75))
                                    .child(item.text.clone()),
                            )
                    })),
            ),
        Look::Steps | Look::List => {
            let steps = look(&slide.layout) == Look::Steps;
            div()
                .flex()
                .flex_col()
                .child(title(28., 34.).mt(px(14.)))
                .child(
                    div()
                        .mt(px(18.))
                        .flex()
                        .flex_col()
                        .gap(px(if steps { 10. } else { 12. }))
                        .children(slide.items.iter().enumerate().map(|(i, item)| {
                            let mark = match steps {
                                true => div()
                                    .size(px(26.))
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded(px(13.))
                                    .bg(good())
                                    .text_color(paper())
                                    .text_size(px(12.))
                                    .child((i + 1).to_string()),
                                false => div().size(px(8.)).flex_none().bg(tone(item.tone)),
                            };
                            div()
                                .flex()
                                .gap(px(12.))
                                .items_center()
                                .child(mark)
                                .child(
                                    heading(&item.title, 16., 22.)
                                        .w(px(if steps { 120. } else { 160. }))
                                        .flex_none(),
                                )
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(ink(0.75))
                                        .child(item.text.clone()),
                                )
                        })),
                )
        }
    };
    let aria = t_with(
        "hub.decks.slide.label",
        &[
            ("n", &(at + 1).to_string()),
            ("total", &total.to_string()),
            ("layout", &slide.layout),
            ("title", &slide.title),
        ],
    );
    div()
        .id("hub-decks-slide")
        .role(Role::Image)
        .aria_label(SharedString::from(aria))
        .relative()
        .w(px(640.))
        .h(px(360.))
        .flex_none()
        .flex()
        .flex_col()
        .px(px(40.))
        .py(px(30.))
        .overflow_hidden()
        .rounded(px(6.))
        .border_1()
        .border_color(ink(0.18))
        .bg(paper())
        .text_color(rgb(INK))
        .child(
            div()
                .h(px(14.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(10.))
                .text_color(ink(0.55))
                .child(div().size(px(6.)).rounded(px(3.)).bg(good()))
                .child(slide.layout.clone())
                .child(div().ml_auto().child(format!("{} / {total}", at + 1))),
        )
        .child(body)
        .child(
            div()
                .absolute()
                .left(px(40.))
                .bottom(px(14.))
                .text_size(px(10.))
                .text_color(ink(0.4))
                .child(t_with("hub.decks.slide.footer", &[("stem", stem)])),
        )
}

/// One thumbnail: the slide's shape in miniature, its layout under it.
fn thumb(
    i: usize,
    slide: &Slide,
    current: bool,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let (row, blocks) = thumb_shape(&slide.layout);
    let color = match look(&slide.layout) {
        Look::Cover | Look::Closing => good(),
        _ => ink(0.45),
    };
    let aria = t_with(
        "hub.decks.slide.thumb",
        &[("n", &(i + 1).to_string()), ("layout", &slide.layout)],
    );
    let shape = div()
        .w(px(64.))
        .h(px(36.))
        .px(px(6.))
        .py(px(5.))
        .flex()
        .flex_col()
        .gap(px(3.))
        .overflow_hidden()
        .rounded(px(3.))
        .bg(paper())
        .border_color(if current { good() } else { c.border })
        .when(current, |d| d.border_2())
        .when(!current, |d| d.border_1())
        .child(div().w(px(24.)).h(px(3.)).bg(rgb(INK)))
        .child(
            div()
                .flex()
                .when(!row, |d| d.flex_col())
                .gap(px(2.))
                .children(
                    blocks
                        .iter()
                        .map(|&(w, h)| div().w(px(w)).h(px(h)).flex_none().bg(color)),
                ),
        );
    div()
        .id(SharedString::from(format!("hub-decks-thumb-{i}")))
        .role(Role::Button)
        .aria_label(SharedString::from(aria))
        .w(px(64.))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(3.))
        .on_click(cx.listener(move |this, _, _, cx| this.pick_slide(i, cx)))
        .child(shape)
        .child(
            div()
                .font_family(MONO)
                .text_size(px(10.))
                .line_height(px(13.))
                .text_center()
                .text_color(if current { c.fg } else { c.muted })
                .child(slide.layout.clone()),
        )
}

/// The strip under the preview.
pub fn thumbs(
    slides: &[Slide],
    at: usize,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    div()
        .id("hub-decks-thumbs")
        .role(Role::List)
        .aria_label(t("hub.decks.slide.list"))
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .children(
            slides
                .iter()
                .enumerate()
                .map(|(i, s)| thumb(i, s, i == at, c, cx)),
        )
}

/// A spec core rejects: its message and the way to Revisar, where the check runs.
pub fn invalid(why: &str, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(c.warn)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(c.warn)
                .child(t_with("hub.decks.slide.invalid", &[("why", why)])),
        )
        .child(
            div()
                .id("hub-decks-invalid-go")
                .role(Role::Button)
                .aria_label(t("hub.decks.slide.invalid_go"))
                .h(px(32.))
                .px(px(14.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .font_weight(FontWeight::MEDIUM)
                .hover(|s| s.bg(c.hover))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.pick_deck_tab(super::decks::DeckTab::Review, cx)
                }))
                .child(t("hub.decks.slide.invalid_go")),
        )
}
