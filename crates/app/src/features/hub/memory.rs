//! Memoria (#20): search what agents learned before, through core's `memory.search`; read
//! only. The search is injected like the other hub reads, so tests never touch a socket.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use aval_desktop_core::hub::{Load, serves};
use aval_desktop_core::hub_memory::{self, Chip, DEBOUNCE_MS, Hit};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::types::{MemorySearch, MemoryStatus};
use gpui::{
    ClipboardItem, Context, Div, FontWeight, KeyDownEvent, Role, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use super::shell::HubView;
use crate::assets::Icon;
use crate::features::settings::field;
use crate::theme::colors::Colors;

/// How many entries one search asks core for.
const LIMIT: u32 = 50;

/// `(query, core type)` to the hits; none when core does not serve `memory.search`.
type Search = Arc<dyn Fn(&str, Option<&str>) -> Result<Option<Vec<Hit>>, String> + Send + Sync>;

/// What `memory.status` says about core's memory store.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Backend {
    /// Not asked yet, or core cannot say (an older core, a failed read): the page searches.
    Unknown,
    /// Core has no memory store: the page searches nothing.
    Missing,
    /// The store core uses, as it names it (`sqlite`, `engram`).
    Store(String),
}

/// The reads of the page.
#[derive(Clone)]
pub struct MemoryReads {
    pub search: Search,
    /// Core's `memory.status`; any failure is read as [`Backend::Unknown`].
    pub status: Arc<dyn Fn() -> Result<Backend, String> + Send + Sync>,
}

/// What the page shows: the query, the chip and the answer to them.
pub struct Memory {
    pub reads: MemoryReads,
    pub query: String,
    pub chip: Chip,
    pub backend: Backend,
    /// `Ready([])` while the query is blank: nothing was asked.
    pub results: Load<Vec<Hit>>,
    /// The result that shows its content and buttons.
    pub open: usize,
    /// Counts every query change; an answer or a pause from an older one is dropped.
    seq: u64,
}

impl Memory {
    /// Nothing asked yet; `open_hub` swaps in the real reads before the page shows.
    pub fn unread() -> Memory {
        Memory {
            reads: MemoryReads {
                search: Arc::new(|_, _| Err("no reads".to_string())),
                status: Arc::new(|| Ok(Backend::Unknown)),
            },
            query: String::new(),
            chip: Chip::All,
            backend: Backend::Unknown,
            results: Load::Ready(Vec::new()),
            open: 0,
            seq: 0,
        }
    }
}

/// The real read: core at `socket`.
pub fn real(socket: Option<PathBuf>) -> MemoryReads {
    let sock_search = socket.clone();
    let search = Arc::new(move |query: &str, kind: Option<&str>| {
        let sock = sock_search.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "memory.search") {
            return Ok(None);
        }
        let hits = conn
            .call(&MemorySearch {
                query: query.to_string(),
                kind: kind.map(str::to_string),
                limit: Some(LIMIT),
                ..Default::default()
            })
            .map_err(|e| e.to_string())?;
        Ok(Some(
            hits.into_iter()
                .map(|h| Hit {
                    id: h.id,
                    project: h.project,
                    kind: h.kind,
                    title: h.title,
                    content: h.content,
                    created_at: h.created_at,
                })
                .collect(),
        ))
    });
    let status = Arc::new(move || {
        let sock = socket.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "memory.status") {
            return Ok(Backend::Unknown);
        }
        let got = conn.call(&MemoryStatus {}).map_err(|e| e.to_string())?;
        Ok(match (got.backend, got.store) {
            (true, Some(store)) => Backend::Store(store),
            (true, None) => Backend::Unknown,
            (false, _) => Backend::Missing,
        })
    });
    MemoryReads { search, status }
}

/// The page's description: the store core names, then "todos los proyectos", as the board's header.
pub fn description(backend: &Backend) -> String {
    match backend {
        Backend::Store(store) => {
            // A store this client has no name for shows as core says it.
            let name = match store.as_str() {
                "engram" => t("hub.memory.store.engram"),
                "sqlite" => t("hub.memory.store.sqlite"),
                other => other.to_string(),
            };
            t_with("hub.memory.desc.store", &[("store", &name)])
        }
        _ => t("hub.memory.desc"),
    }
}

impl HubView {
    /// Asks core whether it has a memory store; the page shows what the answer says.
    pub fn read_memory_status(&mut self, cx: &mut Context<Self>) {
        let status = self.memory.reads.status.clone();
        let task = cx.background_spawn(async move { status() });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                view.memory.backend = read.unwrap_or_else(|why| {
                    tracing::warn!("hub: memory status not read: {why}");
                    Backend::Unknown
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Typed `text` into the field; the search runs after a pause.
    pub fn memory_type(&mut self, text: &str, cx: &mut Context<Self>) {
        self.memory.query.push_str(text);
        self.memory_later(cx);
    }

    pub fn memory_erase(&mut self, cx: &mut Context<Self>) {
        self.memory.query.pop();
        self.memory_later(cx);
    }

    pub fn memory_pick_chip(&mut self, chip: Chip, cx: &mut Context<Self>) {
        self.memory.chip = chip;
        self.memory_search(cx);
    }

    /// Searches once typing has paused; a newer keystroke cancels it.
    fn memory_later(&mut self, cx: &mut Context<Self>) {
        self.memory.seq += 1;
        let seq = self.memory.seq;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(DEBOUNCE_MS))
                .await;
            let _ = this.update(cx, |view, cx| {
                if view.memory.seq == seq {
                    view.memory_search(cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Asks core now; a blank query asks nothing.
    pub fn memory_search(&mut self, cx: &mut Context<Self>) {
        self.memory.seq += 1;
        let seq = self.memory.seq;
        self.memory.open = 0;
        let query = self.memory.query.trim().to_string();
        // No store to ask: the message stands in for the results.
        if query.is_empty() || self.memory.backend == Backend::Missing {
            self.memory.results = Load::Ready(Vec::new());
            cx.notify();
            return;
        }
        self.memory.results = Load::Loading;
        let search = self.memory.reads.search.clone();
        let kind = self.memory.chip.core_type();
        let task = cx.background_spawn(async move { search(&query, kind) });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                if view.memory.seq != seq {
                    return;
                }
                view.memory.results = match read {
                    Ok(Some(hits)) => Load::Ready(hits),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: memory not searched: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn memory_open(&mut self, index: usize, cx: &mut Context<Self>) {
        self.memory.open = index;
        cx.notify();
    }

    /// Copiar: the content of the open result.
    pub fn memory_copy(&mut self, cx: &mut Context<Self>) {
        if let Load::Ready(hits) = &self.memory.results
            && let Some(hit) = hits.get(self.memory.open)
        {
            cx.write_to_clipboard(ClipboardItem::new_string(hit.content.clone()));
        }
    }

    /// The keys of the field while the page is on show.
    pub(super) fn memory_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let m = &ks.modifiers;
        match ks.key.as_str() {
            "backspace" => self.memory_erase(cx),
            "enter" => self.memory_search(cx),
            _ => match ks.key_char.as_deref() {
                Some(text)
                    if !(m.control || m.platform || m.function)
                        && !text.chars().any(char::is_control) =>
                {
                    self.memory_type(text, cx)
                }
                _ => {}
            },
        }
    }

    pub(super) fn memory_page(
        &self,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        div().child(self.memory_column(520., window, c, cx))
    }

    /// Search field, chips and results in a column `width` px wide: the hub page gives it 520,
    /// the Memory board's sidebar panel 242 (the visual check draws that one).
    pub fn memory_column(
        &self,
        width: f32,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let chips = Chip::ALL
            .into_iter()
            .map(|chip| chip_button(chip, chip == self.memory.chip, c, cx));
        div()
            .w(px(width))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(search_field(&self.memory.query, &self.focus, window, c))
            .child(
                div()
                    .id("hub-memory-chips")
                    .role(Role::Group)
                    .aria_label(SharedString::from(t("hub.memory.chips")))
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(chips),
            )
            .child(self.memory_results(c, cx))
    }

    fn memory_results(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let muted = |text: String| div().text_color(c.muted).child(text);
        let query = self.memory.query.trim();
        if self.memory.backend == Backend::Missing {
            return muted(t("hub.memory.unconfigured"));
        }
        let hits = match &self.memory.results {
            Load::Loading => return muted("…".into()),
            Load::Unsupported => return muted(t("hub.memory.unconfigured")),
            Load::Failed(why) => return self.memory_failed(why, c, cx),
            Load::Ready(_) if query.is_empty() => return muted(t("hub.memory.hint")),
            Load::Ready(hits) if hits.is_empty() => {
                return muted(t_with("hub.memory.none", &[("query", query)]));
            }
            Load::Ready(hits) => hits,
        };
        let count = crate::features::hub::maintenance::counted("hub.memory.count", hits.len());
        let open = self.memory.open.min(hits.len() - 1);
        let rows = hits
            .iter()
            .enumerate()
            .map(|(i, hit)| result_row(i, hit, i == open, c, cx));
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(16.))
                    .px(px(4.))
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(count),
            )
            .child(
                div()
                    .id("hub-memory-results")
                    .role(Role::List)
                    .aria_label(SharedString::from(t("hub.memory.results")))
                    .mt(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .children(rows),
            )
    }

    fn memory_failed(&self, why: &str, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_color(c.fail).child(t("hub.memory.failed")))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(why.to_string()),
            )
            .child(
                button("hub-memory-retry", t("hub.retry"), c)
                    .on_click(cx.listener(|this, _, _, cx| this.memory_search(cx))),
            )
    }
}

/// The search field: the icon, the query with a caret, and the board's strong border.
fn search_field(
    query: &str,
    focus: &gpui::FocusHandle,
    window: &Window,
    c: &'static Colors,
) -> Div {
    div()
        .h(px(34.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(c.strong)
        .bg(c.win)
        .child(Icon::Search.view(14.).text_color(c.muted))
        .child(
            field::line(
                "hub-memory-search",
                query,
                &t("hub.memory.search"),
                focus,
                window,
                c,
            )
            .role(Role::SearchInput)
            .aria_label(SharedString::from(t("hub.memory.search"))),
        )
}

fn chip_button(
    chip: Chip,
    on: bool,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let label = t(chip.label_key());
    div()
        .id(SharedString::from(format!(
            "hub-memory-chip-{}",
            chip.label_key()
        )))
        .role(Role::Button)
        .aria_label(SharedString::from(label.clone()))
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(if on { c.strong } else { c.border })
        .when(on, |d| d.bg(c.sel))
        .text_color(if on { c.fg } else { c.muted })
        .hover(|s| s.bg(c.hover))
        .on_click(cx.listener(move |this, _, _, cx| this.memory_pick_chip(chip, cx)))
        .child(label)
}

/// The type word of a hit: the chip's own, or core's when this client does not know it.
fn kind_word(kind: &str) -> String {
    Chip::of_type(kind).map_or_else(|| kind.to_string(), |chip| t(chip.label_key()))
}

fn date_word(created_at: Option<&str>) -> Option<String> {
    let (day, month) = hub_memory::day_month(created_at?)?;
    Some(t_with(
        "hub.memory.date",
        &[
            ("day", &day.to_string()),
            ("month", &t(&format!("hub.memory.month.{month}"))),
        ],
    ))
}

/// One result: title and sub-line; the open one also shows its content and Copiar.
fn result_row(
    i: usize,
    hit: &Hit,
    open: bool,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let sub = hub_memory::sub_line(
        &kind_word(&hit.kind),
        &hit.project,
        date_word(hit.created_at.as_deref()).as_deref(),
    );
    div()
        .id(SharedString::from(format!("hub-memory-hit-{i}")))
        .role(Role::ListItem)
        .aria_label(SharedString::from(hit.title.clone()))
        .px(px(10.))
        .py(px(8.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(8.))
        .border_1()
        .border_color(if open { c.border } else { gpui::rgba(0) })
        .when(open, |d| d.bg(c.raised))
        .when(!open, |d| {
            d.hover(|s| s.bg(c.hover))
                .on_click(cx.listener(move |this, _, _, cx| this.memory_open(i, cx)))
        })
        .child(
            div()
                .truncate()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .child(hit.title.clone()),
        )
        .child(
            div()
                .truncate()
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(c.muted)
                .child(sub),
        )
        .when(open, |d| {
            d.child(
                div()
                    .mt(px(4.))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(c.muted)
                    .child(hit.content.clone()),
            )
            .child(
                div().mt(px(4.)).flex().child(
                    button("hub-memory-copy", t("hub.memory.copy"), c)
                        .on_click(cx.listener(|this, _, _, cx| this.memory_copy(cx))),
                ),
            )
        })
}

fn button(id: &'static str, label: String, c: &'static Colors) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(label.clone()))
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(c.border)
        .hover(|s| s.bg(c.hover))
        .child(label)
}
