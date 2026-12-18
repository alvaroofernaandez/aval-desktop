//! Notes y lecciones (#50): the notes of the project's `.aval/notes.md`, by kind. The
//! reads are injected, like the other pages', so tests never touch a socket.

use std::path::PathBuf;
use std::sync::Arc;

use aval_desktop_core::hub::{Load, serves};
use aval_desktop_core::hub_notes::{Kind, MAX_BYTES, MAX_DAYS, MAX_NOTES, Notes, days};
use aval_desktop_core::i18n::{active_locale, format_date, format_number, t, t_with};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::NotesLs;
use gpui::{Context, Div, FontWeight, div, prelude::*, px, relative};

use super::overview::placeholder;
use super::shell::HubView;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

type Read<T> = Arc<dyn Fn() -> Result<T, String> + Send + Sync>;

/// The reads of the page.
#[derive(Clone)]
pub struct NotesReads {
    /// None when core does not serve `notes.ls`.
    pub notes: Read<Option<Notes>>,
}

/// What the page has read so far.
pub struct NotesPage {
    pub reads: NotesReads,
    pub list: Load<Notes>,
}

impl NotesPage {
    /// Nothing read yet; `open_hub` swaps in the real reads before the page shows.
    pub fn unread() -> NotesPage {
        NotesPage {
            reads: NotesReads {
                notes: Arc::new(|| Err("no reads".to_string())),
            },
            list: Load::Loading,
        }
    }
}

/// The real reads: core at `socket`, for the repository holding `cwd`.
pub fn real(socket: Option<PathBuf>, cwd: Option<String>) -> NotesReads {
    let notes = Arc::new(move || {
        let sock = socket.as_deref().ok_or("no-socket")?;
        let cwd = cwd.clone().ok_or("no folder")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "notes.ls") {
            return Ok(None);
        }
        let rows = conn.call(&NotesLs { cwd }).map_err(|e| e.to_string())?;
        Ok(Some(Notes::new(
            rows.into_iter()
                .map(|r| (r.date, r.kind, r.text, r.evidence)),
        )))
    });
    NotesReads { notes }
}

impl HubView {
    /// Reads `notes.ls` in the background; the page shows a placeholder meanwhile.
    pub fn read_notes(&mut self, cx: &mut Context<Self>) {
        self.notes.list = Load::Loading;
        let read = self.notes.reads.notes.clone();
        let task = cx.background_spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                view.notes.list = match read {
                    Ok(Some(list)) => Load::Ready(list),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: notes not read: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The card of the project's notes: by kind, then how full the file is.
    pub(super) fn notes_page(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let body = match &self.notes.list {
            Load::Loading => placeholder(c),
            Load::Failed(why) => self.read_failed(why, "hub-retry-notes", Self::read_notes, c, cx),
            Load::Unsupported => div().text_color(c.muted).child(t("hub.needs_newer")),
            Load::Ready(list) if list.notes.is_empty() => {
                div().text_color(c.muted).child(t("hub.notes.empty"))
            }
            Load::Ready(list) => div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .children(Kind::ALL.map(|kind| group(list, kind, c)))
                .child(limits(list, c)),
        };
        div().flex().child(
            div()
                .w(px(500.))
                .p(px(16.))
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
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t("hub.notes.title")),
                        )
                        .child(mono(".aval/notes.md", c))
                        .child(small(t("hub.notes.ignored"), c)),
                )
                .child(small(t("hub.notes.lede"), c))
                .child(body),
        )
    }
}

fn small(text: String, c: &'static Colors) -> Div {
    div().text_size(px(12.)).text_color(c.muted).child(text)
}

fn mono(text: &str, c: &'static Colors) -> Div {
    div()
        .font_family(MONO)
        .text_size(px(11.))
        .text_color(c.muted)
        .child(text.to_string())
}

/// One kind: its title with a dot and the count, then its notes newest first.
fn group(list: &Notes, kind: Kind, c: &'static Colors) -> Div {
    let notes = list.of(kind);
    if notes.is_empty() {
        return div();
    }
    let dot = match kind {
        Kind::Next => c.warn,
        Kind::Gotcha => c.fail,
        Kind::Decision => c.ok,
    };
    let rows = notes.iter().map(|n| {
        let at = days(&n.date).map_or(0, |d| d * 86_400);
        div()
            .h(px(22.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .w(px(48.))
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(format_date(active_locale(), at, 0)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .child(n.text.clone()),
            )
            .children(n.evidence.as_deref().map(|e| {
                mono(e, c)
                    .max_w(px(160.))
                    .truncate()
                    .px(px(6.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(c.border)
            }))
    });
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(20.))
                .mt(px(4.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().size(px(6.)).rounded_full().bg(dot))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(kind.label()),
                )
                .child(small(notes.len().to_string(), c)),
        )
        .children(rows)
}

/// How full the file is: notes, bytes and the age of the oldest, each with its bar.
fn limits(list: &Notes, c: &'static Colors) -> Div {
    let today = (unix_now() / 86_400) as i64;
    let l = list.limits(today);
    let locale = active_locale();
    let kib = format_number(locale, l.bytes as f64 / 1024., 1);
    let mut cols = vec![
        (
            t_with(
                "hub.notes.limit.count",
                &[
                    ("count", &l.count.to_string()),
                    ("max", &MAX_NOTES.to_string()),
                ],
            ),
            l.count as f32 / MAX_NOTES as f32,
        ),
        (
            t_with("hub.notes.limit.bytes", &[("kb", &kib)]),
            l.bytes as f32 / MAX_BYTES as f32,
        ),
    ];
    if let Some(age) = l.oldest {
        cols.push((
            t_with(
                "hub.notes.limit.age",
                &[("days", &age.to_string()), ("max", &MAX_DAYS.to_string())],
            ),
            age as f32 / MAX_DAYS as f32,
        ));
    }
    let cols = cols.into_iter().map(|(text, full)| {
        // Past two thirds the bar turns warn: the CLI is about to drop the oldest.
        let fill = if full >= 2. / 3. { c.warn } else { c.fg };
        div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .whitespace_nowrap()
                    .child(text),
            )
            .child(
                div()
                    .mt(px(3.))
                    .h(px(4.))
                    .rounded(px(2.))
                    .bg(c.border)
                    .overflow_hidden()
                    .child(div().h(px(4.)).w(relative(full.min(1.))).bg(fill)),
            )
    });
    div()
        .mt(px(6.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(div().flex().gap(px(12.)).children(cols))
        .child(small(t("hub.notes.stale"), c))
}
