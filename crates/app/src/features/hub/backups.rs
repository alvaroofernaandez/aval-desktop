//! Copias de seguridad (#48): the backups core lists and the test environments of
//! `aval dev`. The reads are injected, like Resumen's, so tests never touch a socket
//! or spawn anything. Core answers `backups.ls` and `dev.ls`; a core that has no
//! `dev.ls` is read through `aval dev ls`.

use std::path::PathBuf;
use std::sync::Arc;

use aval_desktop_core::hub::{Load, serves};
use aval_desktop_core::hub_backups::{
    self, Backup, Origin, Row, Sandbox, Warn, parse_dev_ls, rows,
};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::{BackupRow, BackupsLs, DevLs};
use gpui::{
    Context, Div, ElementId, FontWeight, Rgba, Role, SharedString, Stateful, div, prelude::*, px,
};

use super::maintenance::counted;
use super::overview::placeholder;
use super::reads::aval_path;
use super::runner::{self, Job};
use super::shell::HubView;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

type Read<T> = Arc<dyn Fn() -> Result<T, String> + Send + Sync>;

/// The reads of the page.
#[derive(Clone)]
pub struct BackupReads {
    /// None when core does not serve `backups.ls`.
    pub backups: Read<Option<Vec<Backup>>>,
    pub sandboxes: Read<Vec<Sandbox>>,
}

/// What the page has read so far.
pub struct Backups {
    pub reads: BackupReads,
    pub list: Load<Vec<Backup>>,
    pub sandboxes: Load<Vec<Sandbox>>,
}

impl Backups {
    /// Nothing read yet; `open_hub` swaps in the real reads before the page shows.
    pub fn unread() -> Backups {
        Backups {
            reads: BackupReads {
                backups: Arc::new(|| Err("no reads".to_string())),
                sandboxes: Arc::new(|| Err("no reads".to_string())),
            },
            list: Load::Loading,
            sandboxes: Load::Loading,
        }
    }
}

fn backup(row: BackupRow) -> Backup {
    Backup {
        id: row.id,
        time: row.time,
        entries: row.entries,
        pinned: row.pinned,
        failed: row.failed,
        pending: row.pending,
        legacy: row.legacy,
        reason: row.reason,
        origin: row.origin,
        size: row.size,
        paths: row.paths,
    }
}

/// The real reads: core at `socket`; `cli` (`aval dev ls`) when core has no `dev.ls`.
pub fn real(socket: Option<PathBuf>, cli: Read<Vec<Sandbox>>) -> BackupReads {
    let open = Arc::new(move || {
        let sock = socket.as_deref().ok_or("no-socket")?;
        Connection::open(sock).map_err(|e| e.to_string())
    });
    let o = open.clone();
    let backups = Arc::new(move || {
        let mut conn = o()?;
        if !serves(&conn.hello().methods, "backups.ls") {
            return Ok(None);
        }
        let rows = conn.call(&BackupsLs {}).map_err(|e| e.to_string())?;
        Ok(Some(rows.into_iter().map(backup).collect()))
    });
    let sandboxes = Arc::new(move || {
        let mut conn = open()?;
        if !serves(&conn.hello().methods, "dev.ls") {
            return cli();
        }
        let rows = conn.call(&DevLs {}).map_err(|e| e.to_string())?;
        Ok(rows
            .into_iter()
            .map(|s| Sandbox {
                name: s.name,
                root: s.root,
                ready: s.ready,
            })
            .collect())
    });
    BackupReads { backups, sandboxes }
}

/// The fallback for a core without `dev.ls`: `aval dev ls`, English text.
pub fn dev_ls_cli() -> Result<Vec<Sandbox>, String> {
    let out = runner::run(&aval_path()?, &Job::plain(hub_backups::dev_ls()));
    match out.ok() {
        true => Ok(parse_dev_ls(&out.stdout)),
        false => Err(out.stderr),
    }
}

impl HubView {
    /// Shows `page`; Copias de seguridad reads its lists each time it opens.
    pub fn show(&mut self, page: aval_desktop_core::hub::Page, cx: &mut Context<Self>) {
        self.page = page;
        if page == aval_desktop_core::hub::Page::Backups {
            self.read_backups(cx);
            self.read_sandboxes(cx);
        }
        cx.notify();
    }

    pub fn read_backups(&mut self, cx: &mut Context<Self>) {
        self.backups.list = Load::Loading;
        let read = self.backups.reads.backups.clone();
        let task = cx.background_spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                view.backups.list = match read {
                    Ok(Some(list)) => Load::Ready(list),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: backups not read: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn read_sandboxes(&mut self, cx: &mut Context<Self>) {
        self.backups.sandboxes = Load::Loading;
        let read = self.backups.reads.sandboxes.clone();
        let task = cx.background_spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                view.backups.sandboxes = match read {
                    Ok(list) => Load::Ready(list),
                    Err(why) => {
                        tracing::warn!("hub: sandboxes not read: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The page: the list of copies, then the test environments.
    pub(super) fn backups_view(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(20.))
            .child(self.copies(c, cx))
            .child(self.sandboxes(c, cx))
    }

    fn copies(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let mut head = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(heading(t("hub.backups.saved")));
        let body = match &self.backups.list {
            Load::Loading => placeholder(c),
            Load::Failed(why) => {
                failed("hub-retry-backups", why, c, cx, |v, cx| v.read_backups(cx))
            }
            Load::Unsupported => muted(t("hub.needs_newer"), c),
            Load::Ready(list) if list.is_empty() => muted(t("hub.backups.empty"), c),
            Load::Ready(list) => {
                head = head
                    .child(small(counted("hub.backups.count", list.len()), c))
                    .child(small(t("hub.backups.store"), c));
                let rows = rows(list, unix_now())
                    .into_iter()
                    .enumerate()
                    .map(|(n, r)| backup_row(n, &r, c, cx))
                    .collect::<Vec<_>>();
                div().flex().flex_col().children(rows)
            }
        };
        section().child(head).child(body)
    }

    fn sandboxes(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let head = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(heading(t("hub.backups.sandboxes")))
            .child(small(t("hub.backups.dev"), c));
        let body = match &self.backups.sandboxes {
            Load::Loading => placeholder(c),
            Load::Failed(why) => failed("hub-retry-sandboxes", why, c, cx, |v, cx| {
                v.read_sandboxes(cx)
            }),
            Load::Unsupported => muted(t("hub.needs_newer"), c),
            Load::Ready(list) if list.is_empty() => muted(t("hub.backups.sandboxes_empty"), c),
            Load::Ready(list) => {
                let rows = list
                    .iter()
                    .enumerate()
                    .map(|(n, s)| sandbox_row(n, s, c, cx))
                    .collect::<Vec<_>>();
                div()
                    .flex()
                    .flex_col()
                    .children(rows)
                    .child(small(t("hub.backups.sandboxes_note"), c))
            }
        };
        section().child(head).child(body)
    }
}

fn section() -> Div {
    div().flex().flex_col().gap(px(10.))
}

fn heading(text: String) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(20.))
        .child(text)
}

fn small(text: String, c: &'static Colors) -> Div {
    div().text_size(px(12.)).text_color(c.muted).child(text)
}

fn muted(text: String, c: &'static Colors) -> Div {
    div().text_color(c.muted).line_height(px(20.)).child(text)
}

fn chip(text: String, fg: Rgba, bg: Rgba) -> Div {
    div()
        .h(px(20.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .text_size(px(11.))
        .text_color(fg)
        .bg(bg)
        .child(text)
}

/// "No se pudo leer", the reason and Reintentar.
fn failed(
    id: &'static str,
    why: &str,
    c: &'static Colors,
    cx: &mut Context<HubView>,
    retry: fn(&mut HubView, &mut Context<HubView>),
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().text_color(c.fail).child(t("hub.read_failed")))
        .child(small(why.to_string(), c))
        .child(
            div().flex().child(
                div()
                    .id(id)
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
                    .on_click(cx.listener(move |this, _, _, cx| retry(this, cx)))
                    .child(t("hub.retry")),
            ),
        )
}

/// A list row: 44 px, a hairline under it.
fn line(c: &'static Colors) -> Div {
    div()
        .min_h(px(44.))
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(12.))
        .border_b_1()
        .border_color(c.border)
}

fn backup_row(n: usize, row: &Row, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let when = match &row.ago {
        Some(ago) => t_with("hub.backups.ago", &[("time", ago)]),
        None => t("hub.backups.no_time"),
    };
    let origin = match &row.origin {
        Origin::None => String::new(),
        Origin::Known(key) => t(key),
        Origin::Other(word) => word.clone(),
    };
    let mut meta = div().flex().items_center().gap(px(8.));
    if let Some(files) = row.files {
        meta = meta.child(small(counted("hub.backups.files", files as usize), c));
    }
    if let Some(size) = &row.size {
        meta = meta.child(small(size.clone(), c));
    }
    line(c)
        .child(div().w(px(120.)).flex_none().child(when))
        .child(div().flex_1().min_w_0().text_color(c.muted).child(origin))
        .children(
            row.latest
                .then(|| chip(t("hub.backups.latest"), c.ok, c.ok_bg)),
        )
        .children(
            row.pinned
                .then(|| chip(t("hub.backups.pinned"), c.muted, c.hover)),
        )
        .children(row.warn.map(|w| {
            let word = match w {
                Warn::Failed => t("hub.run.failed"),
                Warn::Pending => t("hub.backups.pending"),
            };
            chip(word, c.warn, c.warn_bg)
        }))
        .child(meta)
        .children((row.warn != Some(Warn::Failed)).then(|| {
            let id = row.id.clone();
            action(("hub-restore", n), t("hub.restore.button"), c)
                .on_click(cx.listener(move |this, _, _, cx| this.open_restore(&id, cx)))
        }))
}

/// A small outline button of a row.
fn action(id: impl Into<ElementId>, label: String, c: &'static Colors) -> Stateful<Div> {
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
        .child(label)
}

fn sandbox_row(n: usize, s: &Sandbox, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    line(c)
        .child(div().w(px(120.)).flex_none().child(s.name.clone()))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .text_color(c.muted)
                .child(s.root.clone()),
        )
        .children((!s.ready).then(|| chip(t("hub.backups.incomplete"), c.warn, c.warn_bg)))
        .child(sandbox_action(
            ("hub-sandbox-reset", n),
            "hub.sandbox.reset",
            s,
            true,
            c,
            cx,
        ))
        .child(sandbox_action(
            ("hub-sandbox-remove", n),
            "hub.sandbox.remove",
            s,
            false,
            c,
            cx,
        ))
}

fn sandbox_action(
    id: (&'static str, usize),
    label: &str,
    s: &Sandbox,
    reset: bool,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let sandbox = s.clone();
    action(id, t(label), c)
        .on_click(cx.listener(move |this, _, _, cx| this.open_sandbox(&sandbox, reset, cx)))
}
