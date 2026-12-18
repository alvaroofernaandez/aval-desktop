//! Resumen: the Versión, Doctor, Conexión and Hooks cards. Version and doctor are
//! read off the UI thread; a card that cannot be read says so and offers Reintentar.

use aval_desktop_core::hub::{Check, HookCounts, Load, Status, checked_ago, summary, uptime};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    Context, Div, FontWeight, IntoElement, Role, SharedString, Stateful, div, prelude::*, px,
};

use super::maintenance::Kind;
use super::reads::{self, Reads, Update, VersionCard};
use super::shell::HubView;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

/// What Resumen has read so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overview {
    pub version: Load<VersionCard>,
    pub doctor: Load<Vec<Check>>,
    pub hooks: Load<HookCounts>,
    /// When core started (RFC 3339), if it says.
    pub conn: Load<Option<String>>,
}

/// The cards that read something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Version,
    Doctor,
    Hooks,
    Conn,
}

/// What a background read brought back.
enum Done {
    Version(Load<VersionCard>),
    Doctor(Load<Vec<Check>>),
    Hooks(Load<HookCounts>),
    Conn(Load<Option<String>>),
}

impl Overview {
    pub fn loading() -> Self {
        Overview {
            version: Load::Loading,
            doctor: Load::Loading,
            hooks: Load::Loading,
            conn: Load::Loading,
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
            Card::Hooks => self.overview.hooks = Load::Loading,
            Card::Conn => self.overview.conn = Load::Loading,
        }
        let task = cx.background_spawn(async move {
            match card {
                Card::Version => Done::Version(reads::version(&reads)),
                Card::Doctor => Done::Doctor(reads::doctor(&reads)),
                Card::Hooks => Done::Hooks(reads::hooks(&reads)),
                Card::Conn => Done::Conn(reads::conn(&reads)),
            }
        });
        cx.spawn(async move |this, cx| {
            let done = task.await;
            let _ = this.update(cx, |view, cx| {
                match done {
                    Done::Version(v) => view.overview.version = v,
                    Done::Doctor(d) => view.overview.doctor = d,
                    Done::Hooks(h) => view.overview.hooks = h,
                    Done::Conn(c) => view.overview.conn = c,
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn cards(&self, c: &'static Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let column = || div().flex_1().min_w_0().flex().flex_col().gap(px(16.));
        let mut actions = div().flex().gap(px(8.));
        if self.folder.is_some() {
            actions = actions.child(action("hub-init", t("hub.init.open"), Kind::Init, c, cx));
        }
        let actions = actions.child(action("hub-sync", t("hub.sync.open"), Kind::Sync, c, cx));
        let grid = div()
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
                    .child(card("hub-conn", "hub.conn.title", c).child(self.conn(c, cx)))
                    .child(card("hub-hooks", "hub.hooks.title", c).child(self.hooks(c, cx))),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(grid)
            .child(actions)
            .children(self.sync_card(c, cx))
    }

    fn version(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        match &self.overview.version {
            Load::Loading => placeholder(c),
            Load::Failed(why) => failed(Card::Version, why, c, cx),
            Load::Unsupported => muted("hub.needs_newer", c),
            Load::Ready(card) => {
                let mut body = div().flex().flex_col().gap(px(6.)).child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("aval {}", card.version)),
                );
                if let Update::Known {
                    latest: Some(next), ..
                } = &card.update
                {
                    body = body
                        .child(
                            div()
                                .text_color(c.warn)
                                .child(t_with("hub.update.available", &[("version", next)])),
                        )
                        .child(action(
                            "hub-update",
                            t("hub.update.open"),
                            Kind::Update,
                            c,
                            cx,
                        ));
                }
                if let Update::Known { channel, .. } = &card.update
                    && !channel.is_empty()
                {
                    body = body.child(small(
                        t_with("hub.version.channel", &[("channel", channel)]),
                        c,
                    ));
                }
                if let Some(build) = &card.build {
                    body = body.child(
                        div()
                            .text_size(px(12.))
                            .text_color(c.muted)
                            .child(t_with("hub.version.build", &[("build", build)])),
                    );
                }
                match &card.update {
                    Update::Known { checked, .. } => {
                        // The cache only refreshes with `aval install`: say how stale it is.
                        let line = match checked_ago(checked.as_deref(), unix_now()) {
                            Some(ago) => t_with("hub.version.checked", &[("time", &ago)]),
                            None => t("hub.version.never"),
                        };
                        body = body.child(small(line, c));
                    }
                    Update::NeedsNewerCore => body = body.child(muted("hub.needs_newer", c)),
                    Update::Hidden => {}
                }
                body
            }
        }
    }

    fn doctor(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        match &self.overview.doctor {
            Load::Loading => placeholder(c),
            Load::Failed(why) => failed(Card::Doctor, why, c, cx),
            Load::Unsupported => muted("hub.needs_newer", c),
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
                let fix = aval_desktop_core::hub::fixable(checks);
                if fix > 0 {
                    let label = t_with("hub.doctor.fix", &[("count", &fix.to_string())]);
                    body = body.child(action("hub-doctor-fix", label, Kind::Repair, c, cx));
                }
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

    fn conn(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let started = match &self.overview.conn {
            Load::Loading => return placeholder(c),
            Load::Failed(why) => return failed(Card::Conn, why, c, cx),
            Load::Unsupported => return muted("hub.needs_newer", c),
            Load::Ready(started) => started,
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().text_color(c.ok).child(t("hub.conn.ready")))
            .child(muted("hub.conn.desc", c));
        if let Some(up) = started.as_deref().and_then(|s| uptime(s, unix_now())) {
            body = body.child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(t_with("hub.conn.uptime", &[("time", &up)])),
            );
        }
        body.child(
            div()
                .flex()
                .gap(px(8.))
                .text_size(px(12.))
                .child(div().text_color(c.muted).child(t("hub.conn.access")))
                .child(t("hub.conn.access_value")),
        )
    }

    fn hooks(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let counts = match &self.overview.hooks {
            Load::Loading => return placeholder(c),
            Load::Failed(why) => return failed(Card::Hooks, why, c, cx),
            Load::Unsupported => return muted("hub.needs_newer", c),
            Load::Ready(counts) => counts,
        };
        if counts.total() == 0 {
            return muted("hub.hooks.empty", c);
        }
        let rows = [
            ("hub.hooks.user", counts.user),
            ("hub.hooks.project", counts.project),
            ("hub.hooks.local", counts.local),
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .children(rows.map(|(key, n)| {
                div()
                    .flex()
                    .gap(px(10.))
                    .child(
                        div()
                            .w(px(84.))
                            .flex_none()
                            .text_color(c.muted)
                            .child(t(key)),
                    )
                    .child(n.to_string())
            }))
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

fn small(text: String, c: &'static Colors) -> Div {
    div().text_size(px(12.)).text_color(c.muted).child(text)
}

fn muted(key: &'static str, c: &'static Colors) -> Div {
    div().text_color(c.muted).line_height(px(20.)).child(t(key))
}

/// The grey bars a card shows while it reads.
pub(super) fn placeholder(c: &'static Colors) -> Div {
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
                    Card::Hooks => "hub-retry-hooks",
                    Card::Conn => "hub-retry-conn",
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

/// A card button that opens the dialog `kind` (Arreglar N, Actualizar).
fn action(
    id: &'static str,
    label: String,
    kind: Kind,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Div {
    div().flex().child(
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(SharedString::from(label.clone()))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .border_1()
            .border_color(c.border)
            .hover(|s| s.bg(c.hover))
            .on_click(cx.listener(move |this, _, _, cx| this.open_dialog(kind, cx)))
            .child(label),
    )
}
