//! The sheet as the HubOverview board draws it: 1184x744 at (48, 56), a 52 px
//! header, a 220 px nav and the page. Esc closes it; the window takes focus back.

use aval_desktop_core::hub::{Load, NAV, Page, badge, find};
use aval_desktop_core::hub_guard::{Level, Policy};
use aval_desktop_core::hub_relay::Relay;
use aval_desktop_core::hub_run::Env;
use aval_desktop_core::hub_secrets::Secrets;
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::Theme;
use gpui::{
    App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, IntoElement, KeyDownEvent,
    Render, Role, SharedString, Stateful, Window, div, prelude::*, px,
};

use super::backups::Backups;
use super::decks::Decks;
use super::maintenance::Dialog;
use super::memory::Memory;
use super::notes::NotesPage;
use super::overview::{Card, Overview};
use super::probe::Probe;
use super::reads::Reads;
use super::runner::Runner;
use super::skills::SkillsPage;
use crate::assets::Icon;
use crate::features::scrim::scrim;
use crate::features::settings::field::{edit, line};
use crate::theme::colors::Colors;
use crate::theme::palette;

const LEFT: f32 = 48.;
const TOP: f32 = 56.;
const WIDTH: f32 = 1184.;
const HEIGHT: f32 = 744.;
/// The board's sheet radius (D8): the token `radius.panel` is 12, the board's 14 wins.
const RADIUS: f32 = 14.;

/// What the sheet asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HubEvent {
    Close,
    /// Close, and show the pane of this terminal.
    Terminal(String),
}

pub struct HubView {
    pub page: Page,
    pub theme: Theme,
    pub overview: Overview,
    pub reads: Reads,
    pub runner: Runner,
    /// Copias de seguridad: its reads and what they brought.
    pub backups: Backups,
    /// Notes y lecciones: its reads and what they brought.
    pub notes: NotesPage,
    /// Decks: its reads and what they brought.
    pub decks: Decks,
    /// Memoria: its search and what it brought.
    pub memory: Memory,
    /// Skills y herramientas: what its two reads brought.
    pub skills: SkillsPage,
    /// The maintenance dialog over the sheet, if one is open.
    pub dialog: Option<Dialog>,
    /// What Relay reads; read when the page opens.
    pub relay: Load<Relay>,
    /// Why the last Relay write failed, until the next one.
    pub relay_error: Option<String>,
    /// What Guard reads; read when the page opens.
    pub guard: Load<Policy>,
    /// What the last Guard write set, until the page is left.
    pub guard_receipt: Option<Level>,
    /// Probar un comando: what is typed and what guard would do with it.
    pub probe: Probe,
    /// What Secretos reads; read when the page opens.
    pub secrets: Load<Secrets>,
    /// The environment tab of Secretos.
    pub secrets_env: Env,
    /// The safe button of a destructive dialog; it takes the focus as the dialog opens.
    pub cancel: FocusHandle,
    pub focus_cancel: bool,
    /// The header search: what is typed filters the nav.
    pub search: String,
    pub search_focus: FocusHandle,
    pub cancel_focused: bool,
    /// The space's folder: where Preparar runs `aval init`.
    pub folder: Option<std::path::PathBuf>,
    pub(super) focus: FocusHandle,
}

impl EventEmitter<HubEvent> for HubView {}

impl Focusable for HubView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl HubView {
    /// Opens on `page` and starts reading what Resumen shows with `reads`; the
    /// dialogs run their commands with `runner`.
    pub fn new(
        page: Page,
        theme: Theme,
        reads: Reads,
        runner: Runner,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = HubView {
            page,
            theme,
            overview: Overview::loading(),
            reads: reads.clone(),
            runner,
            backups: Backups::unread(),
            notes: NotesPage::unread(
                cx.focus_handle(),
                cx.focus_handle(),
                [cx.focus_handle(), cx.focus_handle(), cx.focus_handle()],
            ),
            decks: Decks::unread(),
            memory: Memory::unread(),
            skills: SkillsPage::unread(),
            dialog: None,
            relay: Load::Loading,
            relay_error: None,
            guard: Load::Loading,
            guard_receipt: None,
            probe: Probe::new(cx.focus_handle()),
            secrets_env: Env::Dev,
            secrets: Load::Loading,
            cancel: cx.focus_handle(),
            focus_cancel: false,
            search: String::new(),
            search_focus: cx.focus_handle(),
            cancel_focused: false,
            folder: None,
            focus: cx.focus_handle(),
        };
        view.read(Card::Version, &reads, cx);
        view.read(Card::Doctor, &reads, cx);
        view.read(Card::Hooks, &reads, cx);
        view.read(Card::Conn, &reads, cx);
        // The page reads when the caller calls `show`, once its reads and folder are set.
        view
    }

    /// Shows `page`; Guard, Relay and Copias de seguridad read afresh each time.
    pub fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        if page == Page::Guard {
            self.guard_receipt = None;
            self.read_guard(cx);
        }
        if page == Page::Secrets {
            self.read_secrets(cx);
        }
        if page == Page::Notes {
            self.read_notes(cx);
        }
        if page == Page::Skills {
            self.show_skills(cx);
        }
        if page == Page::Decks {
            self.read_decks(cx);
        }
        if page == Page::Memory {
            self.read_memory_status(cx);
        }
        if page == Page::Relay {
            self.read_relay(cx);
        }
        if page == Page::Backups {
            self.read_backups(cx);
            self.read_sandboxes(cx);
        }
        cx.notify();
    }
}

impl Render for HubView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = palette(self.theme, window.appearance()).colors;
        let focus = self.focus.clone();
        if std::mem::take(&mut self.focus_cancel) {
            window.focus(&self.cancel, cx);
        }
        // A closed dialog takes its focused button with it: without this no key reaches the sheet.
        if self.dialog.is_none() && self.cancel.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        self.cancel_focused = self.cancel.is_focused(window);
        scrim(&focus).bg(c.scrim).child(
            div()
                .id("hub")
                .occlude()
                .track_focus(&focus)
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    let typing = this.notes.focus.is_focused(window)
                        || this.notes.test_focus.is_focused(window)
                        || this.notes.draft_focus.iter().any(|f| f.is_focused(window));
                    let searching = this.search_focus.is_focused(window);
                    let ks = &ev.keystroke;
                    if ks.key == "f" && ks.modifiers.platform {
                        window.focus(&this.search_focus, cx);
                    } else if searching && ks.key == "enter" {
                        this.open_first_match(window, cx);
                    } else if searching && ks.key != "escape" && edit(&mut this.search, ks) {
                        cx.notify();
                    }
                    if typing && ev.keystroke.key != "escape" {
                        this.notes_key(&ev.keystroke, window, cx);
                    }
                    if this.probe.focus.is_focused(window) && ks.key != "escape" {
                        this.probe_key(ks, cx);
                    }
                    if this.page == Page::Memory && this.dialog.is_none() {
                        this.memory_key(ev, cx);
                    }
                    if ev.keystroke.key == "escape" {
                        // Esc closes the dialog first, then clears the search, the sheet last.
                        match this.dialog.is_some() {
                            true => this.close_dialog(cx),
                            false if searching => {
                                this.search.clear();
                                window.focus(&this.focus, cx);
                                cx.notify();
                            }
                            false if this.dismiss_skills_preview(cx) => {}
                            false => cx.emit(HubEvent::Close),
                        }
                    }
                    cx.stop_propagation();
                }))
                .role(Role::Dialog)
                .aria_label(SharedString::from(t("hub.dialog")))
                .absolute()
                .left(px(LEFT))
                .top(px(TOP))
                .w(px(WIDTH))
                .h(px(HEIGHT))
                .flex()
                .flex_col()
                .rounded(px(RADIUS))
                .border_1()
                .border_color(c.border)
                .bg(c.panel)
                .text_size(px(13.))
                .text_color(c.fg)
                .overflow_hidden()
                .child(self.header(window, c, cx))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .child(self.nav(c, cx))
                        .child(self.main(window, c, cx)),
                )
                .children(self.dialog_layer(c, cx))
                .children(self.skills_preview(c, cx)),
        )
    }
}

impl HubView {
    fn main(
        &self,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex_1()
            .min_w_0()
            .p(px(24.))
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(px(28.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(self.page.title_key())),
            )
            .child(
                div()
                    .mb(px(16.))
                    .text_color(c.muted)
                    .line_height(px(20.))
                    .child(match self.page {
                        Page::Memory => super::memory::description(&self.memory.backend),
                        page => t(match page {
                            Page::Relay => "hub.relay.desc",
                            Page::Backups => "hub.backups.desc",
                            Page::Notes => "hub.notes.desc",
                            Page::Guard => "hub.guard.desc",
                            Page::Secrets => "hub.secrets.desc",
                            Page::Decks => "hub.decks.desc",
                            Page::Skills if self.skills.tab == super::skills::Tab::Tools => {
                                "hub.skills.desc.mcp"
                            }
                            Page::Skills => "hub.skills.desc",
                            _ => "hub.overview.desc",
                        }),
                    }),
            )
            .child(match self.page {
                Page::Relay => self.relay_page(c, cx).into_any_element(),
                Page::Backups => self.backups_view(c, cx).into_any_element(),
                Page::Notes => self.notes_page(window, c, cx).into_any_element(),
                Page::Guard => self.guard_page(window, c, cx).into_any_element(),
                Page::Secrets => self.secrets_page(c, cx).into_any_element(),
                Page::Decks => self.decks_page(c, cx).into_any_element(),
                Page::Memory => self.memory_page(window, c, cx).into_any_element(),
                Page::Skills => self.skills_page(c, cx).into_any_element(),
                _ => self.cards(c, cx).into_any_element(),
            })
    }
}

impl HubView {
    fn header(
        &self,
        window: &Window,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let version = env!("CARGO_PKG_VERSION");
        let build = match &self.overview.version {
            Load::Ready(card) => card.build.as_deref(),
            _ => None,
        };
        div()
            .h(px(52.))
            .flex_none()
            .px(px(16.))
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(c.border)
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t("hub.title")),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(c.muted)
                    .child(match build {
                        Some(build) => t_with(
                            "hub.version_line_core",
                            &[("version", version), ("build", build)],
                        ),
                        None => t_with("hub.version_line", &[("version", version)]),
                    }),
            )
            .child(div().flex_1())
            .child(
                div()
                    .w(px(260.))
                    .h(px(30.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(c.border)
                    .bg(c.raised)
                    .child(Icon::Search.view(14.).text_color(c.muted))
                    .child(
                        line(
                            "hub-search",
                            &self.search,
                            &t("hub.search"),
                            &self.search_focus,
                            window,
                            c,
                        )
                        .text_size(px(12.))
                        .role(Role::SearchInput)
                        .aria_label(SharedString::from(t("hub.search"))),
                    ),
            )
            .child(
                div()
                    .id("hub-close")
                    .role(Role::Button)
                    .aria_label(SharedString::from(t("hub.close")))
                    .h(px(30.))
                    .px(px(6.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .text_color(c.muted)
                    .hover(|s| s.bg(c.hover))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(HubEvent::Close)))
                    .child(Icon::X.view(16.).text_color(c.muted)),
            )
    }
    fn nav(&self, c: &'static Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let shown = find(&self.search, |p| t(p.label_key()));
        let mut groups = Vec::new();
        for group in NAV {
            let mut rows = Vec::new();
            for &page in group.pages.iter().filter(|p| shown.contains(p)) {
                rows.push(self.nav_row(page, c, cx));
            }
            if rows.is_empty() {
                continue;
            }
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .px(px(8.))
                            .pt(px(12.))
                            .pb(px(4.))
                            .text_size(px(11.))
                            .line_height(px(16.))
                            .text_color(c.muted)
                            .child(t(group.key)),
                    )
                    .children(rows),
            );
        }
        div()
            .id("hub-nav")
            .role(Role::Navigation)
            .aria_label(SharedString::from(t("hub.nav")))
            .w(px(220.))
            .flex_none()
            .px(px(8.))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .border_r_1()
            .border_color(c.border)
            .children(groups)
            .when(shown.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(8.))
                        .pt(px(12.))
                        .text_color(c.muted)
                        .child(t_with("hub.search.none", &[("query", self.search.trim())])),
                )
            })
    }
    /// One nav row; a page that does not ship is drawn dim and does nothing.
    fn nav_row(&self, page: Page, c: &'static Colors, cx: &mut Context<Self>) -> Stateful<Div> {
        let current = page == self.page;
        let pill = badge(page, &self.overview.doctor, &self.secrets, &self.decks.rows);
        let row = div()
            .id(page.action())
            .role(Role::Button)
            .aria_label(SharedString::from(t(page.label_key())))
            .h(px(32.))
            .w_full()
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(8.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if current { c.fg } else { c.muted })
            .when(current, |d| d.bg(c.sel))
            .gap(px(8.))
            .child(div().flex_1().child(t(page.label_key())))
            .children(pill.map(|(key, n)| pill_view(key, n, c)));
        if page.built() {
            row.hover(|s| s.bg(c.hover))
                .on_click(cx.listener(move |this, _, _, cx| this.show(page, cx)))
        } else {
            row.opacity(0.5)
                .aria_description(SharedString::from(t("hub.soon")))
        }
    }

    /// Enter in the search: opens the first page it left in the nav.
    fn open_first_match(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let hit = find(&self.search, |p| t(p.label_key()))
            .into_iter()
            .find(|p| p.built());
        if let Some(page) = hit {
            self.search.clear();
            window.focus(&self.focus, cx);
            self.show(page, cx);
        }
    }
}

/// The warn pill the boards draw on a nav row.
fn pill_view(key: &str, n: usize, c: &'static Colors) -> Div {
    let form = if n == 1 { "one" } else { "other" };
    div()
        .h(px(16.))
        .px(px(6.))
        .flex()
        .items_center()
        .flex_none()
        .rounded(px(8.))
        .text_size(px(11.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(c.warn)
        .bg(c.warn_bg)
        .child(t_with(&format!("{key}.{form}"), &[("n", &n.to_string())]))
}
