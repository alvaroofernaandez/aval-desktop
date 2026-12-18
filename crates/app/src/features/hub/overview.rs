//! Resumen: the Versión, Doctor, Conexión and Hooks cards. Version and doctor are
//! read off the UI thread; a card that cannot be read says so and offers Reintentar.

use aval_desktop_core::hub::{Check, Load, Status, summary};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    Context, Div, FontWeight, IntoElement, Role, SharedString, Stateful, div, prelude::*, px,
};

use super::reads::{self, Reads, VersionCard};
use super::shell::HubView;
use crate::theme::colors::Colors;

/// What Resumen has read so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overview {
    pub version: Load<VersionCard>,
    pub doctor: Load<Vec<Check>>,
}

/// The cards that read something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Version,
    Doctor,
}

impl Overview {
    pub fn loading() -> Self {
        Overview {
            version: Load::Loading,
            doctor: Load::Loading,
        }
    }
}

impl HubView {
    /// Reads one card in the background; the card shows its placeholder meanwhile.
    pub fn read(&mut self, card: Card, reads: &Reads, cx: &mut Context<Self>) {
        let reads = reads.clone();
        match card {
            Card::Version => self.overview.version = Load::Loading,
            Card::Doctor => self.overview.doctor = Load::Loading,
        }
        let task = cx.background_spawn(async move {
            match card {
                Card::Version => (Some(reads::version(&reads)), None),
                Card::Doctor => (None, Some(reads::doctor(&reads))),
            }
        });
        cx.spawn(async move |this, cx| {
            let (version, doctor) = task.await;
            let _ = this.update(cx, |view, cx| {
                if let Some(v) = version {
                    view.overview.version = v;
                }
                if let Some(d) = doctor {
                    view.overview.doctor = d;
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn cards(&self, c: &'static Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let column = || div().flex_1().min_w_0().flex().flex_col().gap(px(16.));
        div()
            .flex()
            .items_start()
            .gap(px(16.))
            .child(
                column()
                    .child(card("hub-version", "hub.version.title", c).child(self.version(c, cx)))
                    .child(card("hub-doctor", "hub.doctor.title", c).child(self.doctor(c, cx))),
            )
            .child(
                column()
                    .child(card("hub-conn", "hub.conn.title", c).child(self.conn(c)))
                    .child(
                        card("hub-hooks", "hub.hooks.title", c).child(muted("hub.hooks.desc", c)),
                    ),
            )
    }

    fn version(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        match &self.overview.version {
            Load::Loading => placeholder(c),
            Load::Failed(why) => failed(Card::Version, why, c, cx),
            Load::Ready(card) => {
                let mut body = div().flex().flex_col().gap(px(6.)).child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("aval {}", card.version)),
                );
                if let Some(next) = &card.update {
                    body = body.child(
                        div()
                            .text_color(c.warn)
                            .child(t_with("hub.update.available", &[("version", next)])),
                    );
                }
                if let Some(build) = &card.build {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(c.muted)
                            .child(t_with("hub.version.build", &[("build", build)])),
                    );
                }
                if !card.checked.is_empty() {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(c.muted)
                            .child(t_with("hub.version.checked", &[("time", &card.checked)])),
                    );
                }
                body
            }
        }
    }

    fn doctor(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        match &self.overview.doctor {
            Load::Loading => placeholder(c),
            Load::Failed(why) => failed(Card::Doctor, why, c, cx),
            Load::Ready(checks) => {
                let Some((ok, todo)) = summary(checks) else {
                    return muted("hub.doctor.empty", c);
                };
                let mut body = div().flex().flex_col().gap(px(6.)).child(
                    div().font_weight(FontWeight::SEMIBOLD).child(t_with(
                        "hub.doctor.summary",
                        &[("ok", &ok.to_string()), ("todo", &todo.to_string())],
                    )),
                );
                for check in checks {
                    let (tone, key) = match check.status {
                        Status::Ok => (c.ok, "hub.doctor.ok"),
                        Status::Warn => (c.warn, "hub.doctor.todo"),
                        Status::Fail => (c.fail, "hub.doctor.todo"),
                    };
                    body = body.child(
                        div()
                            .flex()
                            .gap(px(10.))
                            .child(div().w(px(84.)).flex_none().text_color(tone).child(t(key)))
                            .child(div().child(check.message.clone())),
                    );
                }
                body
            }
        }
    }

    fn conn(&self, c: &'static Colors) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().text_color(c.ok).child(t("hub.conn.ready")))
            .child(muted("hub.conn.desc", c))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .child(div().text_color(c.muted).child(t("hub.conn.access")))
                    .child(t("hub.conn.access_value")),
            )
    }
}

fn card(id: &'static str, title: &'static str, c: &'static Colors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .p(px(16.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .rounded(px(10.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(div().text_size(px(12.)).text_color(c.muted).child(t(title)))
}

fn muted(key: &'static str, c: &'static Colors) -> Div {
    div().text_color(c.muted).line_height(px(20.)).child(t(key))
}

/// The grey bars a card shows while it reads.
fn placeholder(c: &'static Colors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children([140., 100.].map(|w| div().h(px(12.)).w(px(w)).rounded(px(4.)).bg(c.hover)))
}

fn failed(card: Card, why: &str, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().text_color(c.fail).child(t("hub.read_failed")))
        .child(
            div()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(why.to_string()),
        )
        .child(
            div()
                .id(match card {
                    Card::Version => "hub-retry-version",
                    Card::Doctor => "hub-retry-doctor",
                })
                .role(Role::Button)
                .aria_label(SharedString::from(t("hub.retry")))
                .h(px(28.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(c.border)
                .hover(|s| s.bg(c.hover))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let reads = this.reads.clone();
                    this.read(card, &reads, cx);
                }))
                .child(t("hub.retry")),
        )
}
