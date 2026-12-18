//! Pasar un .env, Aplicar lecciones and Enviar a Dokploy. Their pages are not built
//! yet (#47 #51), so each opens from a `HubView` method with what its page knows.
//! The .env preview keeps names only: the values are dropped as the file is read.

use std::path::Path;

use aval_desktop_core::hub_run::{self, Env, Outcome, Phase, env_names};
use aval_desktop_core::hub_secrets;
use aval_desktop_core::i18n::{t, t_with};
use gpui::{Context, Div, div, prelude::*, px};

use super::super::runner::Job;
use super::super::shell::HubView;
use super::{Dialog, Kind, buttons, close_row, counted, field, muted, title};
use crate::theme::colors::Colors;

/// What a secrets or lessons dialog shows in its preview.
#[derive(Default)]
pub(super) struct Extra {
    /// The `.env` or the Dokploy server.
    target: String,
    /// `dev` or `prod`, for Dokploy.
    env: String,
    names: Vec<String>,
    lessons: usize,
}

impl HubView {
    /// Pasar un .env al Llavero: the names of `file`, then `aval secrets import`.
    pub fn open_import_env(&mut self, file: &Path, cx: &mut Context<Self>) {
        let path = file.to_string_lossy().into_owned();
        let job = Job::plain(hub_run::import_env(Some(&path)));
        let read = std::fs::read_to_string(file).map(|text| env_names(&text));
        let extra = Extra {
            target: path,
            names: read.as_ref().cloned().unwrap_or_default(),
            ..Extra::default()
        };
        self.open_with(Kind::ImportEnv, extra, job, cx);
        if let (Err(why), Some(d)) = (read, self.dialog.as_mut()) {
            d.phase = Phase::Failed(Outcome {
                code: None,
                stdout: String::new(),
                stderr: why.to_string(),
            });
        }
    }

    /// Generar: a random value for `name`, stored without showing it; runs at once.
    pub fn open_gen(&mut self, name: &str, cx: &mut Context<Self>) {
        let job = Job::plain(hub_secrets::gen_args(name));
        let extra = Extra {
            names: vec![name.to_string()],
            ..Extra::default()
        };
        self.open_with(Kind::Secret, extra, job, cx);
        self.confirm(cx);
    }

    /// Aplicar lecciones: `aval insights --apply` answers its `[y/N]` with the yes.
    pub fn open_lessons(&mut self, count: usize, cx: &mut Context<Self>) {
        let mut job = Job::tty(hub_run::apply_lessons()).answer("y\n");
        job.cwd = self.folder.clone();
        let extra = Extra {
            lessons: count,
            ..Extra::default()
        };
        self.open_with(Kind::Lessons, extra, job, cx);
    }

    /// Enviar secretos a Dokploy: `names` go to app `app` of `url` on `env`.
    pub fn open_dokploy(
        &mut self,
        url: &str,
        app: &str,
        env: Env,
        names: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        let job = Job::plain(hub_run::dokploy(url, app, Some(env)));
        let env = match env {
            Env::Dev => "dev",
            Env::Prod => "prod",
        };
        let extra = Extra {
            target: url.to_string(),
            env: env.to_string(),
            names,
            lessons: 0,
        };
        self.open_with(Kind::Dokploy, extra, job, cx);
    }

    /// The names the open dialog shows.
    pub fn dialog_names(&self) -> Vec<String> {
        self.dialog
            .as_ref()
            .map(|d| d.extra.names.clone())
            .unwrap_or_default()
    }

    pub(super) fn secrets_preview(
        &self,
        body: Div,
        d: &Dialog,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let x = &d.extra;
        let n = x.names.len();
        let names = names(&x.names, c);
        match d.kind {
            Kind::ImportEnv => body
                .child(title(t("hub.env.title")))
                .child(muted(counted("hub.env.lede", n), c))
                .child(field(t("hub.env.file"), x.target.clone(), c))
                .child(field(t("hub.env.dest"), t("hub.env.keychain"), c))
                .child(field(t("hub.env.secrets"), n.to_string(), c))
                .child(names)
                .child(muted(t("hub.env.note"), c))
                .child(buttons(counted("hub.env.confirm", n), c, cx)),
            Kind::Lessons => body
                .child(title(counted("hub.lessons.title", x.lessons)))
                .child(muted(t("hub.lessons.lede"), c))
                .child(muted(t("hub.lessons.note"), c))
                .child(buttons(counted("hub.lessons.confirm", x.lessons), c, cx)),
            _ => body
                .child(title(counted("hub.dokploy.title", n)))
                .child(muted(t("hub.dokploy.lede"), c))
                .child(field(t("hub.dokploy.server"), x.target.clone(), c))
                .child(field(t("hub.dokploy.env"), x.env.clone(), c))
                .child(field(
                    t("hub.dokploy.vars"),
                    counted("hub.dokploy.names", n),
                    c,
                ))
                .child(names)
                .child(muted(t("hub.dokploy.note"), c))
                .child(buttons(
                    t_with("hub.dokploy.confirm", &[("env", &x.env)]),
                    c,
                    cx,
                )),
        }
    }

    pub(super) fn secrets_done(
        &self,
        body: Div,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        body.child(title(t("hub.init.done")))
            .child(close_row(None, c, cx))
    }
}

/// The names in two mono columns.
fn names(names: &[String], c: &'static Colors) -> Div {
    div()
        .p(px(10.))
        .rounded(px(8.))
        .bg(c.panel)
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .font_family(super::MONO)
        .text_size(px(12.))
        .children(names.iter().map(|n| div().w(px(220.)).child(n.clone())))
}
