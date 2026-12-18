//! Secretos (#47): the names core knows and where each stands; never a value. Generar runs
//! `aval secrets gen`; Pasar un .env opens the dialog of #46.

use aval_desktop_core::hub::Load;
use aval_desktop_core::hub_destroy::Destroy;
use aval_desktop_core::hub_secrets::{Entry, State};
use aval_desktop_core::i18n::t;
use gpui::{Context, Div, PathPromptOptions, Role, SharedString, Stateful, div, prelude::*, px};

use super::reads;
use super::shell::HubView;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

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
        let list = match &self.secrets {
            Load::Loading => return div().text_color(c.muted).child("…"),
            Load::Failed(why) => {
                return self.read_failed(why, "hub-retry-secrets", Self::read_secrets, c, cx);
            }
            Load::Unsupported => return muted("hub.needs_newer"),
            Load::Ready(list) => list,
        };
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
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised);
        if !asked.is_empty() {
            table = table.child(section("hub.secrets.requested", asked));
        }
        if !stored.is_empty() {
            table = table.child(section("hub.secrets.stored", stored));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .items_start()
            .child(import)
            .child(table.w_full())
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
            .child(div().text_color(tone).child(t(key)))
            .children(gen_button)
            .children((e.state == State::Stored).then(|| {
                let id = SharedString::from(format!("secret-rm-{del}"));
                action(id, t("hub.destroy.secret.button"), c).on_click(cx.listener(
                    move |this, _, _, cx| this.open_destroy(Destroy::Secret(del.clone()), cx),
                ))
            }))
    }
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
