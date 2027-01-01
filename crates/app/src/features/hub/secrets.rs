//! Secretos (#47): the names core knows and where each stands; never a value. Generar runs
//! `aval secrets gen`; Pasar un .env opens the dialog of #46.

use aval_desktop_core::hub::{Load, checked_ago};
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::hub_run::Env;
use aval_desktop_core::hub_secrets::{Entry, Secrets, State};
use aval_desktop_core::i18n::{t, t_with};
use gpui::{
    Context, Div, FontWeight, PathPromptOptions, Role, SharedString, Stateful, div, prelude::*, px,
};

use super::reads;
use super::shell::HubView;
use crate::assets::Icon;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";
/// The width of the buttons cell of a row, so the columns line up.
const ACTIONS: f32 = 84.;

impl HubView {
    /// Reads `secrets.ls` in the background; the page shows a placeholder meanwhile.
    pub fn read_secrets(&mut self, cx: &mut Context<Self>) {
        self.secrets = Load::Loading;
        let reads = self.reads.clone();
        let task = cx.background_spawn(async move { reads::secrets(&reads) });
        cx.spawn(async move |this, cx| {
            let secrets = task.await;
            let _ = this.update(cx, |view, cx| {
                view.secrets = secrets;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Pasar un .env: ask for the file, then the dialog of #46 shows its names.
    fn pick_env(&mut self, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = picked.await
                && let Some(file) = paths.first()
            {
                let _ = this.update(cx, |view, cx| view.open_import_env(file, cx));
            }
        })
        .detach();
    }

    pub(super) fn secrets_page(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let muted = |key: &str| div().text_color(c.muted).child(t(key));
        let all = match &self.secrets {
            Load::Loading => return div().text_color(c.muted).child("…"),
            Load::Failed(why) => {
                return self.read_failed(why, "hub-retry-secrets", Self::read_secrets, c, cx);
            }
            Load::Unsupported => return muted("hub.needs_newer"),
            Load::Ready(list) => list,
        };
        let list = &all.in_env(self.secrets_env);
        let import = action("hub-secrets-import", t("hub.secrets.import"), c)
            .on_click(cx.listener(|this, _, _, cx| this.pick_env(cx)));
        if list.entries.is_empty() {
            return div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .items_start()
                .child(muted("hub.secrets.empty"))
                .child(import);
        }
        let section = |key: &str, rows: Vec<Div>| {
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px(px(12.))
                        .py(px(6.))
                        .text_size(px(11.))
                        .text_color(c.muted)
                        .child(t(key)),
                )
                .children(rows)
        };
        let asked: Vec<Div> = list.requested().map(|e| self.row(e, c, cx)).collect();
        let stored: Vec<Div> = list.stored().map(|e| self.row(e, c, cx)).collect();
        let mut table = div()
            .flex_1()
            .min_w_0()
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(self.env_bar(c, cx))
            .child(columns(c));
        if !asked.is_empty() {
            table = table.child(section("hub.secrets.requested", asked));
        }
        if !stored.is_empty() {
            table = table.child(section("hub.secrets.stored", stored));
        }
        let side = self.send_card(all, c, cx);
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .items_start()
            .child(import)
            .child(
                div()
                    .w_full()
                    .flex()
                    .gap(px(12.))
                    .items_start()
                    .child(table)
                    .children(side),
            )
    }

    /// dev | prod, and where the values live.
    fn env_bar(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let tabs = [(Env::Dev, "dev"), (Env::Prod, "prod")].map(|(env, word)| {
            let on = self.secrets_env == env;
            div()
                .id(SharedString::from(format!("secrets-env-{word}")))
                .role(Role::Button)
                .aria_label(SharedString::from(word))
                .h(px(22.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_size(px(12.))
                .when(on, |d| d.bg(c.sel).text_color(c.fg))
                .when(!on, |d| {
                    d.text_color(c.muted)
                        .hover(|s| s.bg(c.hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.secrets_env = env;
                            cx.notify();
                        }))
                })
                .child(word)
        });
        div()
            .px(px(12.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.panel)
                    .children(tabs),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .justify_end()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(Icon::Lock.view(12.).text_color(c.muted))
                    .child(t("hub.secrets.keychain")),
            )
    }

    /// Enviar al servidor: only once core knows where this repository was pushed before.
    fn send_card(&self, all: &Secrets, c: &'static Colors, cx: &mut Context<Self>) -> Option<Div> {
        let target = all.dokploy.clone()?;
        let env = self.secrets_env;
        let names = all.push_names(env);
        let n = names.len();
        let label = t_with("hub.secrets.send", &[("count", &n.to_string())]);
        let sent = checked_ago(target.pushed.as_deref(), unix_now()).map(|time| {
            div()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(t_with("hub.secrets.sent", &[("time", &time)]))
        });
        let (url, app) = (target.url.clone(), target.app.clone());
        let button = action("hub-secrets-send", label, c)
            .w_full()
            .justify_center()
            .when(n == 0, |b| b.opacity(0.5))
            .when(n > 0, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| {
                    this.open_dokploy(&url, &app, env, names.clone(), cx)
                }))
            });
        Some(
            div()
                .w(px(284.))
                .flex_none()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(c.border)
                .bg(c.raised)
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t("hub.secrets.server")),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(c.muted)
                                .child(t("hub.secrets.dokploy")),
                        ),
                )
                .child(
                    div()
                        .font_family(MONO)
                        .text_size(px(11.))
                        .text_color(c.muted)
                        .overflow_hidden()
                        .child(format!("{} · {}", target.url, target.app)),
                )
                .children(sent)
                .child(button)
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(c.muted)
                        .child(Icon::ShieldCheck.view(12.).text_color(c.muted).mt(px(2.)))
                        .child(div().flex_1().min_w_0().child(t("hub.secrets.guard_asks"))),
                ),
        )
    }

    fn row(&self, e: &Entry, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let (key, tone) = match e.state {
            State::Pending => ("hub.secrets.state.pending", c.warn),
            State::Missing => ("hub.secrets.state.missing", c.fail),
            State::Stored => ("hub.secrets.state.stored", c.ok),
        };
        let (name, del) = (e.name.clone(), e.name.clone());
        let gen_id = SharedString::from(format!("secret-gen-{name}"));
        let gen_button = (e.state != State::Stored).then(|| {
            action(gen_id, t("hub.secrets.gen"), c)
                .on_click(cx.listener(move |this, _, _, cx| this.open_gen(&name, cx)))
        });
        div()
            .px(px(12.))
            .py(px(8.))
            .flex()
            .items_center()
            .gap(px(12.))
            .border_t_1()
            .border_color(c.border)
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(div().font_family(MONO).child(e.name.clone()))
                    .children(
                        e.reason
                            .clone()
                            .map(|r| div().text_size(px(12.)).text_color(c.muted).child(r)),
                    ),
            )
            .child(div().w(px(86.)).text_color(tone).child(t(key)))
            .child(div().w(px(44.)).text_color(c.muted).child(env_label(e.env)))
            .child(
                div()
                    .w(px(84.))
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(last_use(e)),
            )
            .child(
                div()
                    .w(px(ACTIONS))
                    .flex()
                    .justify_end()
                    .children(gen_button)
                    .children((e.state == State::Stored).then(|| {
                        let id = SharedString::from(format!("secret-rm-{del}"));
                        action(id, t("hub.destroy.secret.button"), c).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.open_destroy(Destroy::Secret(del.clone()), cx)
                            },
                        ))
                    })),
            )
    }
}

/// The environment a secret is for, as the manifest writes it, or "todos".
pub(super) fn env_label(env: Option<Env>) -> String {
    match env {
        Some(Env::Dev) => "dev".into(),
        Some(Env::Prod) => "prod".into(),
        None => t("hub.secrets.env.all"),
    }
}

/// "hace 4 min", or "nunca" when core logged no use.
fn last_use(e: &Entry) -> String {
    match checked_ago(e.last_used.as_deref(), unix_now()) {
        Some(ago) => t_with("hub.secrets.ago", &[("time", &ago)]),
        None => t("hub.secrets.never"),
    }
}

/// The header of the table's columns.
fn columns(c: &'static Colors) -> Div {
    let col = |key: &str, w: f32| div().w(px(w)).child(t(key));
    div()
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_t_1()
        .border_color(c.border)
        .text_size(px(11.))
        .text_color(c.muted)
        .child(div().flex_1().child(t("hub.secrets.col.name")))
        .child(col("hub.secrets.col.state", 86.))
        .child(col("hub.secrets.col.env", 44.))
        .child(col("hub.secrets.col.used", 84.))
        .child(div().w(px(ACTIONS)))
}

fn action(id: impl Into<SharedString>, label: String, c: &'static Colors) -> Stateful<Div> {
    div()
        .id(id.into())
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
        .child(label)
}
