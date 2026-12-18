//! Decks (#12): the plans of the repository with the chip of their deck, the PDF opened in
//! the system viewer, and the slide types `aval deck` knows. The reads are injected, like
//! Copias de seguridad's, so tests never touch a socket or spawn anything.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use aval_desktop_core::hub::{Load, checked_ago, serves};
use aval_desktop_core::hub_decks::{
    self, Build, Chip, Deck, End, LAYOUTS, Plan, PlanDeck, Preview, Problem, Row, STEPS, Slide,
    SlideItem, Tone, relative, viewer,
};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_protocol::client::ClientError;
use aval_desktop_protocol::client::{Closer, Connection, NO_TERMINAL};
use aval_desktop_protocol::errors::CoreError;
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::{
    DeckProblem, DecksBuild, DecksCheck, DecksGet, DecksLs, PlanLs, Subscribe, build_problems,
};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};

use super::deck_preview;
use super::maintenance::{Kind, counted};
use super::shell::HubView;
use crate::assets::Icon;
use crate::features::app_life::updater::unix_now;
use crate::theme::colors::Colors;

const MONO: &str = "JetBrains Mono";

type Read<T> = Arc<dyn Fn() -> Result<T, String> + Send + Sync>;
type Slides = Arc<dyn Fn(&str) -> Result<Option<Preview>, String> + Send + Sync>;
type Check = Arc<dyn Fn(&str) -> Result<Option<Vec<Problem>>, String> + Send + Sync>;
/// Builds a deck by name, sending each step core reports; none when core has no `decks.build`.
type Builder = Arc<dyn Fn(&str, UnboundedSender<String>) -> Option<End> + Send + Sync>;
type Open = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

/// The reads and the one effect of the page.
#[derive(Clone)]
pub struct DeckReads {
    /// The plans joined to their decks; none when core serves neither `decks.ls` nor `plan.ls`.
    pub rows: Read<Option<Vec<Row>>>,
    /// The slides of a deck by name; none when core does not serve `decks.get`.
    pub slides: Slides,
    /// The problems of a deck's spec by name; none when core does not serve `decks.check`.
    pub check: Check,
    /// Builds a deck on connections of its own: `decks.build` holds its connection to the end.
    pub build: Builder,
    /// Opens a PDF in the system viewer.
    pub open: Open,
}

/// The board's three views of a plan's deck.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckTab {
    Deck,
    Review,
    Create,
}

/// What the page has read so far.
pub struct Decks {
    pub reads: DeckReads,
    pub rows: Load<Vec<Row>>,
    /// The plan whose deck the right side shows.
    pub picked: usize,
    pub tab: DeckTab,
    /// The slides of the picked plan's built deck, under the name they were asked for.
    pub slides: Option<(String, Load<Preview>)>,
    /// The slide the preview shows.
    pub slide: usize,
    /// The problems of the picked plan's spec, under the name they were asked for.
    pub check: Option<(String, Load<Vec<Problem>>)>,
    /// The last build started from Crear.
    pub build: Option<Build>,
}

impl Decks {
    /// Nothing read yet; `open_hub` swaps in the real reads before the page shows.
    pub fn unread() -> Decks {
        Decks {
            reads: DeckReads {
                rows: Arc::new(|| Err("no reads".to_string())),
                slides: Arc::new(|_| Err("no reads".to_string())),
                check: Arc::new(|_| Err("no reads".to_string())),
                build: Arc::new(|_, _| None),
                open: Arc::new(|_| Err("no reads".to_string())),
            },
            rows: Load::Loading,
            picked: 0,
            tab: DeckTab::Deck,
            slides: None,
            slide: 0,
            check: None,
            build: None,
        }
    }
}

/// The real reads: core at `socket`, for the repository holding `cwd`.
pub fn real(socket: Option<PathBuf>, cwd: Option<String>) -> DeckReads {
    let (socket2, cwd2) = (socket.clone(), cwd.clone());
    let (socket3, cwd3) = (socket.clone(), cwd.clone());
    let (socket4, cwd4) = (socket.clone(), cwd.clone());
    let rows = Arc::new(move || {
        let sock = socket.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        let methods = &conn.hello().methods;
        if !serves(methods, "decks.ls") || !serves(methods, "plan.ls") {
            return Ok(None);
        }
        let cwd = cwd.clone().ok_or("no-folder")?;
        let plans = conn
            .call(&PlanLs { cwd: cwd.clone() })
            .map_err(|e| e.to_string())?;
        let decks = conn.call(&DecksLs { cwd }).map_err(|e| e.to_string())?;
        let plans = plans.into_iter().map(|p| Plan {
            file: p.file,
            deck: match p.deck.state.as_str() {
                "ok" => PlanDeck::Ok,
                "stale" => PlanDeck::Stale,
                _ => PlanDeck::None,
            },
            slides: p.deck.slides,
        });
        let decks = decks.into_iter().map(|d| Deck {
            name: d.name,
            spec: d.spec,
            pdf: d.pdf,
            stale: d.stale,
            built: d.built,
        });
        Ok(Some(hub_decks::join(plans.collect(), decks.collect())))
    });
    let slides = Arc::new(move |name: &str| {
        let sock = socket2.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "decks.get") {
            return Ok(None);
        }
        let cwd = cwd2.clone().ok_or("no-folder")?;
        let req = DecksGet {
            cwd,
            name: name.to_string(),
        };
        match conn.call(&req) {
            Ok(deck) => Ok(Some(Preview::Slides(
                deck.slides.into_iter().map(slide).collect(),
            ))),
            // The spec fails validation: core's message is the preview.
            Err(ClientError::Core(e)) if e.code == ErrorCode::BadRequest => {
                Ok(Some(Preview::Invalid(e.message)))
            }
            Err(e) => Err(e.to_string()),
        }
    });
    let check = Arc::new(move |name: &str| {
        let sock = socket3.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        if !serves(&conn.hello().methods, "decks.check") {
            return Ok(None);
        }
        let cwd = cwd3.clone().ok_or("no-folder")?;
        let req = DecksCheck {
            cwd,
            name: name.to_string(),
        };
        let found = conn.call(&req).map_err(|e| e.to_string())?;
        Ok(Some(found.problems.into_iter().map(problem).collect()))
    });
    let build = Arc::new(move |name: &str, steps: UnboundedSender<String>| {
        let Some(sock) = socket4.as_deref() else {
            return Some(End::Failed("no-socket".into()));
        };
        let mut conn = match Connection::open(sock) {
            Ok(conn) => conn,
            Err(e) => return Some(End::Failed(e.to_string())),
        };
        if !serves(&conn.hello().methods, "decks.build") {
            return None;
        }
        let Some(cwd) = cwd4.clone() else {
            return Some(End::Failed("no-folder".into()));
        };
        let follow = follow_steps(sock, name, steps);
        let reply = conn.call(&DecksBuild {
            cwd,
            name: name.to_string(),
        });
        if let Some(follow) = follow {
            follow.close();
        }
        Some(match reply {
            Ok(built) => End::Done(built.pdf),
            Err(ClientError::Core(e)) => failure(e),
            Err(e) => End::Failed(e.to_string()),
        })
    });
    let open = Arc::new(|pdf: &str| {
        let status = Command::new(viewer(std::env::consts::OS))
            .arg(pdf)
            .stdin(Stdio::null())
            .status()
            .map_err(|e| e.to_string())?;
        status.success().then_some(()).ok_or(status.to_string())
    });
    DeckReads {
        rows,
        slides,
        check,
        build,
        open,
    }
}

fn problem(p: DeckProblem) -> Problem {
    Problem {
        slide: p.slide,
        text: p.text,
    }
}

/// A refused build: the problems core put in `data`, else its message.
fn failure(e: CoreError) -> End {
    match build_problems(&e) {
        found if found.is_empty() => End::Failed(e.message),
        found => End::Problems(found.into_iter().map(problem).collect()),
    }
}

/// Sends the steps of `name`'s build as `deck.progress` reports them, from a connection that
/// only subscribes; the closer ends it.
fn follow_steps(sock: &Path, name: &str, steps: UnboundedSender<String>) -> Option<Closer> {
    let conn = Connection::open(sock).ok()?;
    let closer = conn.closer().ok()?;
    let events = conn
        .subscribe(&Subscribe {
            terminals: vec![NO_TERMINAL.to_string()],
            replay: false,
        })
        .ok()?;
    let name = name.to_string();
    std::thread::spawn(move || {
        for event in events {
            if let Event::DeckProgress { name: n, step, .. } = event
                && n == name
                && steps.unbounded_send(step).is_err()
            {
                return;
            }
        }
    });
    Some(closer)
}

fn slide(s: aval_desktop_protocol::types::DeckSlide) -> Slide {
    Slide {
        layout: s.layout,
        title: s.title.unwrap_or_default(),
        lede: s.lede.unwrap_or_default(),
        items: s
            .items
            .into_iter()
            .map(|i| SlideItem {
                title: i.title.unwrap_or_default(),
                text: i.text.unwrap_or_default(),
                tone: Tone::parse(i.tone.as_deref()),
            })
            .collect(),
    }
}

impl HubView {
    /// Reads the plans and decks in the background; the page shows a placeholder meanwhile.
    pub fn read_decks(&mut self, cx: &mut Context<Self>) {
        self.read_decks_at(0, cx);
    }

    /// Reads them again and shows the plan at `picked`, or the last one if there are fewer.
    fn read_decks_at(&mut self, picked: usize, cx: &mut Context<Self>) {
        self.decks.rows = Load::Loading;
        let read = self.decks.reads.rows.clone();
        let task = cx.background_spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                view.decks.rows = match read {
                    Ok(Some(rows)) => Load::Ready(rows),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: decks not read: {why}");
                        Load::Failed(why)
                    }
                };
                view.decks.picked = match &view.decks.rows {
                    Load::Ready(rows) => picked.min(rows.len().saturating_sub(1)),
                    _ => 0,
                };
                view.read_slides(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn pick_plan(&mut self, index: usize, cx: &mut Context<Self>) {
        self.decks.picked = index;
        self.read_slides(cx);
        cx.notify();
    }

    pub fn pick_slide(&mut self, index: usize, cx: &mut Context<Self>) {
        self.decks.slide = index;
        cx.notify();
    }

    /// Asks core for the slides of the picked plan's spec; a plan without a spec has none.
    fn read_slides(&mut self, cx: &mut Context<Self>) {
        self.decks.slide = 0;
        if self.decks.tab == DeckTab::Review {
            self.read_check(cx);
        }
        let name = self.picked_spec_name();
        let Some(name) = name else {
            self.decks.slides = None;
            return;
        };
        self.decks.slides = Some((name.clone(), Load::Loading));
        let read = self.decks.reads.slides.clone();
        let asked = name.clone();
        let task = cx.background_spawn(async move { read(&asked) });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                // Another plan was picked meanwhile: its answer is not for this one.
                let Some((_, slides)) = view.decks.slides.as_mut().filter(|(n, _)| *n == name)
                else {
                    return;
                };
                *slides = match read {
                    Ok(Some(preview)) => Load::Ready(preview),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: slides not read: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks core for the problems of the picked plan's spec; a plan without a spec has none.
    fn read_check(&mut self, cx: &mut Context<Self>) {
        let Some(name) = self.picked_spec_name() else {
            self.decks.check = None;
            return;
        };
        self.decks.check = Some((name.clone(), Load::Loading));
        let read = self.decks.reads.check.clone();
        let asked = name.clone();
        let task = cx.background_spawn(async move { read(&asked) });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            let _ = this.update(cx, |view, cx| {
                // Another plan was picked meanwhile: its answer is not for this one.
                let Some((_, check)) = view.decks.check.as_mut().filter(|(n, _)| *n == name) else {
                    return;
                };
                *check = match read {
                    Ok(Some(problems)) => Load::Ready(problems),
                    Ok(None) => Load::Unsupported,
                    Err(why) => {
                        tracing::warn!("hub: deck not checked: {why}");
                        Load::Failed(why)
                    }
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// The name of the picked plan's deck when it has a spec.
    fn picked_spec_name(&self) -> Option<String> {
        let Load::Ready(rows) = &self.decks.rows else {
            return None;
        };
        Some(rows.get(self.decks.picked)?.deck.as_ref()?.name.clone())
    }

    /// "Ir a la N": the Deck tab with slide `slide` (1-based) selected; slide 0 is the whole
    /// deck and goes nowhere.
    pub fn jump_to_slide(&mut self, slide: u32, cx: &mut Context<Self>) {
        let Some(index) = (slide as usize).checked_sub(1) else {
            return;
        };
        self.decks.tab = DeckTab::Deck;
        self.pick_slide(index, cx);
    }

    pub fn pick_deck_tab(&mut self, tab: DeckTab, cx: &mut Context<Self>) {
        self.decks.tab = tab;
        if tab == DeckTab::Review {
            self.read_check(cx);
        }
        cx.notify();
    }

    /// The PDF of the picked plan, in the system viewer; a plan without one opens nothing.
    pub fn open_pdf(&mut self, cx: &mut Context<Self>) {
        let Load::Ready(rows) = &self.decks.rows else {
            return;
        };
        let pdf = rows
            .get(self.decks.picked)
            .and_then(|r| r.deck.as_ref()?.pdf.clone());
        let Some(pdf) = pdf else {
            return;
        };
        let open = self.decks.reads.open.clone();
        let task = cx.background_spawn(async move { open(&pdf) });
        cx.spawn(async move |_, _| {
            if let Err(why) = task.await {
                tracing::warn!("hub: pdf not opened: {why}");
            }
        })
        .detach();
    }

    pub(super) fn decks_page(&self, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let muted = |key: &str| div().text_color(c.muted).child(t(key));
        let rows = match &self.decks.rows {
            Load::Loading => return div().text_color(c.muted).child("…"),
            Load::Failed(why) => {
                return self.read_failed(why, "hub-retry-decks", Self::read_decks, c, cx);
            }
            Load::Unsupported => return muted("hub.needs_newer"),
            Load::Ready(rows) if rows.is_empty() => return muted("hub.decks.empty"),
            Load::Ready(rows) => rows,
        };
        let picked = self.decks.picked.min(rows.len() - 1);
        let list = rows
            .iter()
            .enumerate()
            .map(|(i, row)| plan_row(i, row, i == picked, c, cx));
        let left = div()
            .w(px(260.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .h(px(20.))
                    .font_family(MONO)
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child("odd/tasks"),
            )
            .children(list)
            .child(layouts(c));
        div()
            .flex()
            .gap(px(16.))
            .items_start()
            .child(left)
            .child(self.deck_detail(&rows[picked], c, cx))
    }

    fn deck_detail(&self, row: &Row, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let name = row.file.rsplit('/').next().unwrap_or(&row.file).to_string();
        let head = div()
            .h(px(28.))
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
                    .child(tab_button(
                        "hub-decks-tab-deck",
                        DeckTab::Deck,
                        self.decks.tab,
                        c,
                        cx,
                    ))
                    .child(tab_button(
                        "hub-decks-tab-review",
                        DeckTab::Review,
                        self.decks.tab,
                        c,
                        cx,
                    ))
                    .child(tab_button(
                        "hub-decks-tab-create",
                        DeckTab::Create,
                        self.decks.tab,
                        c,
                        cx,
                    )),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_color(c.muted)
                    .child(name.clone()),
            );
        let body = match row.deck.as_ref() {
            Some(deck) if deck.pdf.is_some() => self
                .preview_top(deck, &row.stem, c, cx)
                .child(self.pdf_facts(row, deck, c, cx)),
            Some(deck) => self
                .preview_top(deck, &row.stem, c, cx)
                .child(self.no_deck(row, &name, c, cx)),
            None => self.no_deck(row, &name, c, cx),
        };
        let body = match self.decks.tab {
            DeckTab::Deck => body,
            DeckTab::Review => self
                .problems_card(row, c, cx)
                .unwrap_or_else(|| self.job_card(row, true, c, cx)),
            DeckTab::Create => self
                .build_card(row, c, cx)
                .unwrap_or_else(|| self.job_card(row, false, c, cx)),
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(head)
            .child(body)
    }

    /// The Revisar (`check`) or Crear (`build`) tab: the command it runs and one button for it.
    fn job_card(&self, row: &Row, check: bool, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let spec = row.deck.as_ref().map_or_else(
            || format!("docs/decks/{}.deck.json", row.stem),
            |d| d.spec.clone(),
        );
        let (title, args, id, label) = match check {
            true => (
                "hub.decks.review_title",
                hub_decks::check_args(&spec),
                "hub-decks-run-review",
                "hub.decks.review",
            ),
            false => (
                "hub.decks.create",
                hub_decks::build_args(&spec, None, &row.file),
                "hub-decks-run-create",
                "hub.decks.create",
            ),
        };
        let nothing = check && row.deck.is_none();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(div().font_weight(FontWeight::SEMIBOLD).child(t(title)))
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(hub_decks::command_line(&args)),
            )
            .child(match nothing {
                true => div().text_color(c.muted).child(t("hub.decks.check.none")),
                false => div().child(self.deck_button(id, label, !check, c, cx)),
            })
    }

    /// Rehacer / Crear (`build`) or Revisar; off while the plan has no spec.
    fn deck_button(
        &self,
        id: &'static str,
        label: &str,
        build: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let enabled = self.picked_deck().is_some();
        let button = action(id, t(label), c);
        if !enabled {
            return button.opacity(0.5).cursor_not_allowed();
        }
        button.on_click(cx.listener(move |this, _, _, cx| match build {
            true => this.build_deck(cx),
            false => this.check_deck(cx),
        }))
    }

    /// The board's "Aún no hay deck" card with its Crear el deck button.
    fn no_deck(&self, row: &Row, name: &str, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        div()
            .h(px(200.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.strong)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t_with("hub.decks.none.title", &[("file", name)])),
            )
            .child(div().text_color(c.muted).child(t("hub.decks.none.lede")))
            .child(self.deck_button(
                "hub-decks-create",
                "hub.decks.create",
                row.deck.is_some(),
                c,
                cx,
            ))
    }

    /// The Revisar tab of `decks.check`: every problem with its "Ir a la N", or the valid
    /// state. None while core cannot say (older core, failed read, no spec): the runner card.
    fn problems_card(&self, row: &Row, c: &'static Colors, cx: &mut Context<Self>) -> Option<Div> {
        let (name, Load::Ready(problems)) = self.decks.check.as_ref()? else {
            return None;
        };
        if *name != row.deck.as_ref()?.name {
            return None;
        }
        let (summary, tone) = match problems.len() {
            0 => (t("hub.decks.check.clear"), c.ok),
            n => (counted("hub.decks.check.count", n), c.fail),
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(24.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("hub.decks.review_title")),
            )
            .child(
                div()
                    .font_family(MONO)
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(format!("{}.deck.json", row.stem)),
            )
            .child(
                div()
                    .ml_auto()
                    .text_size(px(12.))
                    .text_color(tone)
                    .child(summary),
            );
        let body = match problems.is_empty() {
            true => div()
                .mt(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_color(c.ok)
                .child(Icon::Check.view(14.))
                .child(t("hub.decks.check.ok")),
            false => problem_list(problems, c, cx),
        };
        Some(
            div()
                .p(px(14.))
                .rounded(px(10.))
                .border_1()
                .border_color(c.border)
                .bg(c.raised)
                .child(head)
                .child(body),
        )
    }

    /// The Crear tab of a build started here: the five steps, then how it ended. None before
    /// the first build of this deck: the runner card.
    fn build_card(&self, row: &Row, c: &'static Colors, cx: &mut Context<Self>) -> Option<Div> {
        let build = self.decks.build.as_ref()?;
        if build.name != row.deck.as_ref()?.name {
            return None;
        }
        let failed = matches!(build.end, Some(End::Problems(_) | End::Failed(_)));
        let steps = STEPS.iter().enumerate().map(|(i, step)| {
            let (icon, tone) = match (i < build.reached, failed && i == build.reached) {
                (true, _) => (Some(Icon::Check), c.ok),
                (_, true) => (Some(Icon::X), c.fail),
                _ => (None, c.muted),
            };
            div()
                .h(px(28.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_t_1()
                .border_color(c.border)
                .text_color(if i < build.reached { c.fg } else { c.muted })
                .child(
                    div()
                        .w(px(14.))
                        .flex_none()
                        .text_color(tone)
                        .children(icon.map(|icon| icon.view(14.))),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .child(t(&format!("hub.decks.step.{step}"))),
                )
        });
        let root = self
            .folder
            .as_deref()
            .and_then(|f| f.to_str())
            .unwrap_or("");
        let end = match &build.end {
            None => Some(div().text_color(c.muted).child(t("hub.decks.running"))),
            Some(End::Done(pdf)) => Some(div().text_color(c.ok).child(t_with(
                "hub.decks.build.ready",
                &[("path", relative(pdf, root))],
            ))),
            Some(End::Problems(found)) => Some(problem_list(found, c, cx)),
            Some(End::Failed(why)) => Some(div().text_color(c.fail).child(why.clone())),
        };
        let spec = row.deck.as_ref()?.spec.clone();
        let args = hub_decks::build_args(&spec, row.deck.as_ref()?.pdf.as_deref(), &row.file);
        let again = build
            .end
            .is_some()
            .then(|| self.deck_button("hub-decks-run-create", "hub.decks.rebuild", true, c, cx));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .p(px(14.))
                .rounded(px(10.))
                .border_1()
                .border_color(if failed { c.fail } else { c.border })
                .bg(c.raised)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .h(px(24.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t("hub.decks.create")),
                        )
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(11.))
                                .text_color(c.muted)
                                .child(hub_decks::command_line(&args)),
                        ),
                )
                .child(
                    div()
                        .id("hub-decks-steps")
                        .role(Role::List)
                        .aria_label(t("hub.decks.build.steps"))
                        .children(steps),
                )
                .children(end)
                .children(again),
        )
    }

    /// The preview and its thumbnails, or why the spec is invalid; empty until core answers.
    fn preview_top(
        &self,
        deck: &Deck,
        stem: &str,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let shown = match &self.decks.slides {
            Some((name, Load::Ready(preview))) if *name == deck.name => Some(preview),
            _ => None,
        };
        let top = match shown {
            Some(Preview::Slides(slides)) if !slides.is_empty() => {
                let at = self.decks.slide.min(slides.len() - 1);
                Some(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(deck_preview::slide_card(
                            &slides[at],
                            at,
                            slides.len(),
                            stem,
                        ))
                        .child(deck_preview::thumbs(slides, at, c, cx)),
                )
            }
            Some(Preview::Invalid(why)) => Some(deck_preview::invalid(why, c, cx)),
            _ => None,
        };
        div().flex().flex_col().gap(px(8.)).children(top)
    }

    /// Where the PDF is, when it was made, what it comes from, and Abrir PDF.
    fn pdf_facts(&self, row: &Row, deck: &Deck, c: &'static Colors, cx: &mut Context<Self>) -> Div {
        let root = self
            .folder
            .as_deref()
            .and_then(|f| f.to_str())
            .unwrap_or("");
        let pdf = deck.pdf.as_deref().unwrap_or("");
        let spec = deck.spec.rsplit('/').next().unwrap_or(&deck.spec);
        let (note, tone) = match row.chip {
            Chip::Stale => ("hub.decks.note.stale", c.warn),
            _ => ("hub.decks.note.fresh", c.ok),
        };
        let made = checked_ago(deck.built.as_deref(), unix_now())
            .map(|ago| t_with("hub.decks.built", &[("time", &ago)]));
        let facts = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .font_family(MONO)
                    .child(relative(pdf, root).to_string()),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .text_color(c.muted)
                    .children(made.map(|m| div().child(format!("{m} ·"))))
                    .child(div().text_color(tone).child(t(note))),
            )
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(c.muted)
                    .child(format!("{} {spec}", t("hub.decks.origin"))),
            );
        let open = action("hub-decks-open", t("hub.decks.open"), c)
            .on_click(cx.listener(|this, _, _, cx| this.open_pdf(cx)));
        div()
            .flex()
            .items_center()
            .gap(px(12.))
            .p(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(c.border)
            .bg(c.raised)
            .child(facts)
            .child(open)
            .child(self.deck_button("hub-decks-rebuild", "hub.decks.rebuild", true, c, cx))
            .child(self.deck_button("hub-decks-review", "hub.decks.review", false, c, cx))
    }
}

/// The hint and every problem of a spec, each with its "Ir a la N".
fn problem_list(problems: &[Problem], c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    div()
        .child(
            div()
                .mt(px(2.))
                .mb(px(8.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(c.muted)
                .child(t("hub.decks.check.hint")),
        )
        .child(
            div()
                .id("hub-decks-problems")
                .role(Role::List)
                .aria_label(t("hub.decks.check.list"))
                .children(
                    problems
                        .iter()
                        .enumerate()
                        .map(|(i, p)| problem_row(i, p, c, cx)),
                ),
        )
}

/// One problem of Revisar: its text and, when it belongs to a slide, "Ir a la N".
fn problem_row(i: usize, p: &Problem, c: &'static Colors, cx: &mut Context<HubView>) -> Div {
    let slide = p.slide;
    let go = (slide > 0).then(|| {
        let label = t_with("hub.decks.check.goto", &[("n", &slide.to_string())]);
        div()
            .id(SharedString::from(format!("hub-decks-goto-{i}")))
            .role(Role::Button)
            .aria_label(SharedString::from(label.clone()))
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(c.border)
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .hover(|s| s.bg(c.hover))
            .on_click(cx.listener(move |this, _, _, cx| this.jump_to_slide(slide, cx)))
            .child(Icon::ArrowRight.view(12.))
            .child(label)
    });
    div()
        .min_h(px(48.))
        .py(px(6.))
        .flex()
        .items_center()
        .gap(px(10.))
        .border_t_1()
        .border_color(c.border)
        .child(Icon::X.view(14.).text_color(c.fail))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .line_height(px(18.))
                .child(p.text.clone()),
        )
        .children(go)
}

fn tab_button(
    id: &'static str,
    tab: DeckTab,
    current: DeckTab,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let label = t(match tab {
        DeckTab::Deck => "hub.decks.tab.deck",
        DeckTab::Review => "hub.decks.tab.review",
        DeckTab::Create => "hub.decks.tab.create",
    });
    let on = tab == current;
    div()
        .id(id)
        .role(Role::Tab)
        .aria_label(SharedString::from(label.clone()))
        .h(px(22.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if on { c.fg } else { c.muted })
        .when(on, |d| d.bg(c.sel))
        .hover(|s| s.bg(c.hover))
        .on_click(cx.listener(move |this, _, _, cx| this.pick_deck_tab(tab, cx)))
        .child(label)
}

fn chip_word(chip: Chip) -> &'static str {
    match chip {
        Chip::Stale => "hub.decks.chip.stale",
        Chip::Fresh => "hub.decks.chip.fresh",
        Chip::Missing => "hub.decks.chip.missing",
    }
}

/// One plan of the list: its file, how many slides, and the chip of its deck.
fn plan_row(
    i: usize,
    row: &Row,
    current: bool,
    c: &'static Colors,
    cx: &mut Context<HubView>,
) -> Stateful<Div> {
    let (fg, bg, border) = match row.chip {
        Chip::Stale => (c.warn, c.warn_bg, gpui::rgba(0)),
        Chip::Fresh => (c.ok, c.ok_bg, gpui::rgba(0)),
        Chip::Missing => (c.muted, gpui::rgba(0), c.border),
    };
    let sub = match row.slides {
        Some(n) => counted("hub.decks.slides", n as usize),
        None => t("hub.decks.chip.missing"),
    };
    let name = row.file.rsplit('/').next().unwrap_or(&row.file).to_string();
    div()
        .id(SharedString::from(format!("hub-plan-{i}")))
        .role(Role::Button)
        .aria_label(SharedString::from(name.clone()))
        .h(px(48.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(if current { c.strong } else { gpui::rgba(0) })
        .when(current, |d| d.bg(c.sel))
        .hover(|s| s.bg(c.hover))
        .on_click(cx.listener(move |this, _, _, cx| this.pick_plan(i, cx)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().font_family(MONO).text_size(px(12.)).child(name))
                .child(div().text_size(px(11.)).text_color(c.muted).child(sub)),
        )
        .child(
            div()
                .h(px(20.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(10.))
                .border_1()
                .border_color(border)
                .bg(bg)
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .child(t(chip_word(row.chip))),
        )
}

/// "Tipos de diapositiva": what each layout of a deck is for.
fn layouts(c: &'static Colors) -> Div {
    let rows = LAYOUTS.map(|id| {
        div()
            .h(px(16.))
            .flex()
            .gap(px(8.))
            .items_center()
            .text_size(px(11.))
            .child(div().w(px(68.)).flex_none().font_family(MONO).child(id))
            .child(
                div()
                    .text_color(c.muted)
                    .child(t(&format!("hub.decks.layout.{id}"))),
            )
    });
    div()
        .mt(px(12.))
        .p(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t("hub.decks.layouts")),
        )
        .children(rows)
}

fn action(id: impl Into<SharedString>, label: String, c: &'static Colors) -> Stateful<Div> {
    div()
        .id(id.into())
        .role(Role::Button)
        .aria_label(SharedString::from(label.clone()))
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .border_1()
        .border_color(c.border)
        .font_weight(FontWeight::MEDIUM)
        .hover(|s| s.bg(c.hover))
        .child(label)
}

impl HubView {
    /// The spec, PDF and plan of the picked row; none when the plan has no spec.
    fn picked_deck(&self) -> Option<(String, Option<String>, String)> {
        let Load::Ready(rows) = &self.decks.rows else {
            return None;
        };
        let row = rows.get(self.decks.picked)?;
        let deck = row.deck.as_ref()?;
        Some((deck.spec.clone(), deck.pdf.clone(), row.file.clone()))
    }

    /// Rehacer / Crear el deck of the picked plan through `decks.build`, its steps drawn in
    /// Crear; a core without it runs `aval deck build` instead. A plan without a spec builds
    /// nothing, and so does a build already running.
    pub fn build_deck(&mut self, cx: &mut Context<Self>) {
        let (Some((spec, pdf, plan)), Some(name)) = (self.picked_deck(), self.picked_spec_name())
        else {
            return;
        };
        if self.decks.build.as_ref().is_some_and(|b| b.end.is_none()) {
            return;
        }
        self.decks.tab = DeckTab::Create;
        self.decks.build = Some(Build::new(&name));
        let (steps, mut seen) = unbounded();
        let build = self.decks.reads.build.clone();
        let asked = name.clone();
        let task = cx.background_spawn(async move { build(&asked, steps) });
        let marked = name.clone();
        cx.spawn(async move |this, cx| {
            while let Some(step) = seen.next().await {
                let _ = this.update(cx, |view, cx| {
                    if let Some(b) = view.decks.build.as_mut().filter(|b| b.name == marked) {
                        b.mark(&step);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let end = task.await;
            let args = hub_decks::build_args(&spec, pdf.as_deref(), &plan);
            let _ = this.update(cx, |view, cx| view.built(&name, end, args, cx));
        })
        .detach();
        cx.notify();
    }

    /// The build of `name` ended; a core without `decks.build` (no `end`) runs the CLI.
    fn built(&mut self, name: &str, end: Option<End>, args: Vec<String>, cx: &mut Context<Self>) {
        let Some(end) = end else {
            self.decks.build = None;
            return self.run_deck_job(Kind::DeckBuild, args, cx);
        };
        let Some(build) = self.decks.build.as_mut().filter(|b| b.name == name) else {
            return;
        };
        let done = matches!(end, End::Done(_));
        build.finish(end);
        if done {
            self.read_decks_at(self.decks.picked, cx);
        }
        cx.notify();
    }

    /// Revisar the spec of the picked plan.
    pub fn check_deck(&mut self, cx: &mut Context<Self>) {
        if let Some((spec, ..)) = self.picked_deck() {
            self.run_deck_job(Kind::DeckCheck, hub_decks::check_args(&spec), cx);
        }
    }
}
