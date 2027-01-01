//! The window frame: which panes the body holds, which one is focused and
//! the core-state banner (`FrameModel`).

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::workspace::{Dir, Node, Terminal, Tree};
use aval_desktop_protocol::link::LinkState;

use aval_desktop_core::settings::Theme;
use gpui::{
    App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Hsla, IntoElement,
    KeyDownEvent, MouseButton, Render, Role, SharedString, Subscription, WeakEntity, Window, div,
    prelude::*, px,
};

use aval_desktop_core::keys::{Context as KeysContext, terminal_bytes};

mod actions;
mod asks;
mod checklist;
mod closing;
mod conversation;
mod diagram;
mod empty;
mod folder;
mod git;
mod hub;
mod inbox;
mod kanban;
mod links;
pub mod onboarding;
mod plan;
mod review;
mod shell;
mod table;
mod tabs;
mod terminal;
mod usage;
mod water;

use super::link::Workspace;
use super::panes;
use super::sidebar::{Pick, SidebarModel, SidebarView, space_name};
use super::titlebar::{self, Control, TitleBarEvent, TitleBarModel, TitleBarView, Tone};
use crate::assets::Icon;
use crate::features::app_life::dialogs as guard_dialogs;
use crate::features::app_life::guard::{Done, Found, Guard, Pending};
use crate::features::app_life::updater::{Updater, unix_now};
use aval_desktop_core::app_life::{
    self, CLOSED_NOTICE_SECS, Close, Closed, ClosedStack, Folder, Kind, Quit, Summary, close_pane,
    reopen_plan, resolve_folder,
};
use aval_desktop_core::decisions::{CardView, Choice, Decision, Queue, SHOWN_FOR};
use aval_desktop_core::dialogs::Request;
use aval_desktop_core::inbox::{Inbox, Toasts, Watch};
use aval_desktop_core::nav::{Rename, Target};
use aval_desktop_core::update::{Context as UpdateContext, Event as UpdateEvent, Update};
use futures::channel::mpsc::UnboundedReceiver;
use futures::future::Either;

use crate::features::agents::focus::FocusReporter;
use crate::features::agents::panel::{PanelEvent, PanelView};
use crate::features::decisions::card::{self, OnAnswer};
use crate::features::decisions::queue::{self, QueueEvent, QueueView};
use crate::features::dialogs::host::Host;
use crate::features::dialogs::view::{self as dialog, Content, DialogEvent, DialogView};
use crate::features::inbox::toast::stack;
use crate::features::keys::island::island;
use crate::features::keys::palette::{PaletteEvent, PaletteView};
use crate::features::keys::state::{Keys, Press};
use crate::features::panels::PinsState;
use crate::features::panels::store::{Held, pins_path};
use crate::features::settings::dialog::{self as settings_dialog, SettingsDialog, SettingsEvent};
use crate::features::settings::sections::Section;
use crate::features::settings::sections::UpdateAction;
use crate::features::settings::store::{Store, config_path};
use crate::features::terminal::view::TerminalView;
use crate::theme::colors::Colors;
use crate::theme::motion::Prefs;
use crate::theme::palette;
use crate::theme::palettes;

/// What had the focus when a guard dialog opened (the view restores real focus).
const OPENER: &str = "frame";

/// What `probe_core` did with an ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Probing {
    /// No core is wired: the caller decides at once.
    NotWired,
    /// A probe is already running: this ask is dropped.
    Busy,
    Started,
}

/// The board's left pane and right column, in px of its 1002 px pane area.
const LEFT: u32 = 556;
const RIGHT: u32 = 440;

/// A pane's box: terminals draw inside it (PR 4); until then it is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaneBox {
    pub id: String,
    /// The core terminal the box shows.
    pub terminal: String,
    /// What a screen reader calls it.
    pub label: String,
    pub focused: bool,
}

/// A tab's layout as core draws it (G1): a pane, or two halves. `ratio` is
/// the first half's share in thousandths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layout {
    Pane(PaneBox),
    Split {
        dir: Dir,
        ratio: u16,
        a: Box<Layout>,
        b: Box<Layout>,
    },
}

/// A column of panes; columns share the width by `weight`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub weight: u32,
    pub panes: Vec<PaneBox>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Details,
    RetryNow,
    CopyCommand,
    Update,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub act: Act,
    pub label: String,
}

/// The card over the pane area while core is not Ready.
#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub glyph: &'static str,
    pub tone: Tone,
    pub title: String,
    pub hint: String,
    pub secondary: Option<Button>,
    pub primary: Button,
}

/// What the user picked: the tab shown and the pane focused; none leaves the
/// frame's own choice (the first).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub tab: Option<String>,
    pub pane: Option<String>,
}

impl Selection {
    /// Shows tab `id`, on its first pane.
    pub fn pick_tab(&mut self, id: &str) {
        if self.tab.as_deref() != Some(id) {
            self.tab = Some(id.to_string());
            self.pane = None;
        }
    }

    /// Shows the first tab of space `id`; false, and nothing changes, when
    /// the space has none.
    pub fn pick_space(&mut self, tree: &Tree, id: &str) -> bool {
        let Some(tab) = tree.first_tab(id) else {
            return false;
        };
        self.pick_tab(tab);
        true
    }

    /// Focuses pane `id` of the tab shown.
    pub fn pick_pane(&mut self, id: &str) {
        self.pane = Some(id.to_string());
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameModel {
    pub titlebar: TitleBarModel,
    pub sidebar: SidebarModel,
    pub columns: Vec<Column>,
    /// Core's layout of the tab shown; none before G1, when `columns` draws.
    pub layout: Option<Layout>,
    /// The space and tab shown: where a new tab goes.
    pub space: Option<String>,
    pub tab: Option<String>,
    pub banner: Option<Banner>,
    /// What the main area asks for when it has nothing to draw.
    pub empty: Option<aval_desktop_core::shell::Empty>,
}

/// Now in epoch seconds, the clock the agents' times are on.
fn wall_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn button(act: Act, key: &str) -> Button {
    Button { act, label: t(key) }
}

/// The card CoreStates draws for `link`; none when core is Ready.
pub fn banner(link: &LinkState) -> Option<Banner> {
    let details = || button(Act::Details, "core.state.details");
    Some(match link {
        LinkState::Ready => return None,
        LinkState::Connecting => Banner {
            glyph: "…",
            tone: Tone::Muted,
            title: t("core.state.starting"),
            hint: t("core.state.starting.hint"),
            secondary: None,
            primary: details(),
        },
        LinkState::Reconnecting { retry_in } => Banner {
            glyph: "!",
            tone: Tone::Warn,
            title: t("core.state.unreachable"),
            hint: t_with(
                "core.state.unreachable.hint",
                &[("seconds", &retry_in.as_secs().to_string())],
            ),
            secondary: Some(details()),
            primary: button(Act::RetryNow, "core.state.retry_now"),
        },
        LinkState::Mismatch => Banner {
            glyph: "×",
            tone: Tone::Fail,
            title: t("core.state.mismatch.title"),
            hint: t("core.state.mismatch.hint"),
            secondary: Some(button(Act::CopyCommand, "core.state.copy_command")),
            primary: button(Act::Update, "core.state.update"),
        },
        LinkState::Unresponsive => Banner {
            glyph: "×",
            tone: Tone::Fail,
            title: t("core.state.unreachable"),
            hint: t("core.state.unreachable.static"),
            secondary: None,
            primary: details(),
        },
    })
}

/// The board's layout: one pane fills the area; more put the first on the
/// left and the rest stacked in a column on the right.
pub fn columns(panes: &[PaneBox]) -> Vec<Column> {
    match panes {
        [] => Vec::new(),
        [only] => vec![Column {
            weight: 1,
            panes: vec![only.clone()],
        }],
        [first, rest @ ..] => vec![
            Column {
                weight: LEFT,
                panes: vec![first.clone()],
            },
            Column {
                weight: RIGHT,
                panes: rest.to_vec(),
            },
        ],
    }
}

/// `node` with each leaf swapped for its box; none when a leaf names a pane
/// the tab does not have (the tree and the layout disagree).
fn layout(node: &Node, panes: &[PaneBox]) -> Option<Layout> {
    Some(match node {
        Node::Pane { pane } => Layout::Pane(panes.iter().find(|p| p.id == *pane)?.clone()),
        Node::Split { dir, ratio, a, b } => Layout::Split {
            dir: *dir,
            ratio: *ratio,
            a: Box::new(layout(a, panes)?),
            b: Box::new(layout(b, panes)?),
        },
    })
}

impl FrameModel {
    /// The frame of `ws`: `active` names the tab shown (the first one of the
    /// first space when none), `focused` the focused pane (the first one).
    pub fn new(ws: &Workspace, active: Option<&str>, focused: Option<&str>) -> Self {
        let shown = ws.tree.shown();
        let spaces = || shown.iter().copied();
        let found = active.and_then(|id| {
            spaces().find_map(|s| s.tabs.iter().position(|t| t.id == id).map(|i| (s, i)))
        });
        let (space, index) = found
            .or_else(|| spaces().find(|s| !s.tabs.is_empty()).map(|s| (s, 0)))
            .or_else(|| spaces().next().map(|s| (s, 0)))
            .map_or((None, 0), |(s, i)| (Some(s), i));
        let tabs = space.map_or(&[][..], |s| &s.tabs[..]);
        let tab = tabs.get(index);
        let mut titlebar = TitleBarModel::new(
            &ws.link,
            titlebar::Space {
                name: space.map(space_name).unwrap_or_default(),
                needs_you: false,
            },
            tabs.iter()
                .map(|t| titlebar::Tab {
                    title: t.name.clone(),
                    icon: Icon::SquareTerminal,
                    needs_you: false,
                })
                .collect(),
            index,
        );
        let mut sidebar = SidebarModel::new(
            &ws.tree,
            &ws.link,
            tab.map(|t| t.id.as_str()),
            &BTreeSet::new(),
            &HashMap::new(),
        );
        // Only core's model can make a tab or a space (G1).
        if ws.tree.model {
            titlebar.new_tab = Control::available();
            titlebar.close_tab = Control::available();
            sidebar.new_space = Control::available();
        }
        let mut panes: Vec<PaneBox> = tab
            .map(|t| {
                t.panes
                    .iter()
                    .map(|(id, terminal)| PaneBox {
                        id: id.clone(),
                        terminal: terminal.id.clone(),
                        label: t_with("frame.pane", &[("name", &program(terminal))]),
                        focused: false,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let at = panes
            .iter()
            .position(|p| Some(p.id.as_str()) == focused)
            .unwrap_or(0);
        if let Some(p) = panes.get_mut(at) {
            p.focused = true;
        }
        // From core's model the layout is core's; the boxes stay in one column
        // so every pane keeps its terminal view.
        let layout = tab
            .filter(|_| ws.tree.model)
            .and_then(|t| layout(&t.layout, &panes));
        let columns = match layout {
            Some(_) => vec![Column {
                weight: 1,
                panes: panes.clone(),
            }],
            None => columns(&panes),
        };
        FrameModel {
            titlebar,
            sidebar,
            columns,
            layout,
            space: space.map(|s| s.id.clone()),
            tab: tab.map(|t| t.id.clone()),
            banner: banner(&ws.link),
            empty: aval_desktop_core::shell::empty(&ws.tree)
                .filter(|_| ws.tree.model && matches!(ws.link, LinkState::Ready)),
        }
    }
}

/// The program a terminal runs, as the board names its panes.
fn program(terminal: &Terminal) -> String {
    let program = terminal.command.first().map_or("", String::as_str);
    program.rsplit('/').next().unwrap_or(program).to_string()
}

/// CoreStates draws the scrim at 45% black over the pane area.
const SCRIM_ALPHA: f32 = 0.45;

/// The window: title bar, then sidebar and pane boxes, then the banner.
pub struct FrameView {
    pub model: FrameModel,
    /// Pinned by the caller: the window's `appearance.theme` setting.
    pub theme: Theme,
    titlebar: Option<Entity<TitleBarView>>,
    sidebar: Option<Entity<SidebarView>>,
    /// Core's socket and the terminal font size; none opens no terminals.
    core: Option<(PathBuf, u8)>,
    /// One view per terminal the boxes show.
    terminals: HashMap<String, Entity<TerminalView>>,
    /// Repaints on an OS appearance change; kept for as long as the view lives.
    appearance: Option<Subscription>,
    /// The last state of core the model was built from.
    ws: Workspace,
    /// The tab and pane the user picked; none leaves the model's own (the first).
    selection: Selection,
    /// The next render moves GPUI focus to the focused pane's terminal.
    focus_pending: bool,
    /// The agents panel takes the keys on its next frame (opened by key).
    panel_focus: bool,
    /// The keymap, the leader island and what ran last (#8).
    keys: Keys,
    palette: Option<Entity<PaletteView>>,
    history: Option<Entity<crate::features::history::picker::PickerView>>,
    history_store: crate::features::history::store::Held,
    /// The picker's search when a test fakes it; else core's.
    history_search: Option<crate::features::history::read::Search>,
    /// The window's own focus: what a dialog returns to when nothing else opened it.
    focus: Option<FocusHandle>,
    /// The dialog over the scrim, if any (Settings today).
    host: Host,
    /// The agents blocked now, oldest first.
    decisions: Queue,
    /// The clock the decision ages read, in seconds.
    now: u64,
    /// Quit and close-pane protection (#37).
    guard: Guard,
    /// The panes closed this run, the last on top.
    closed: ClosedStack,
    /// The agent named by the notice on screen, and which notice it is.
    notice: Option<String>,
    notice_id: u64,
    /// The update machine, the version that runs and the one the user skipped.
    update: Update,
    version: String,
    skipped: Option<String>,
    updater: Updater,
    /// The open Settings dialog, to keep Ajustes > App current.
    settings: Option<WeakEntity<SettingsDialog>>,
    /// The agents panel (#5): shown on the right when toggled.
    agents_open: bool,
    panel: Option<Entity<PanelView>>,
    /// The git panel (#19): takes the right column while open.
    git: Option<git::Mount>,
    git_gen: u64,
    /// Tells core when the window gains or loses the focus.
    reporter: Option<FocusReporter>,
    /// The sound switch of notify.toml, read when the panel opened.
    sounds: Option<bool>,
    activation: Option<Subscription>,
    active: bool,
    /// Core's socket for the review view, and the review open now (#6).
    review_socket: Option<PathBuf>,
    review: Option<review::Mount>,
    review_gen: u64,
    /// The review being opened: its calls are on the background executor.
    review_opening: Option<u64>,
    plan: plan::Slot,
    /// The Mermaid view of a Markdown file (#18).
    diagram: Option<diagram::Mount>,
    /// The agents' checklist panels (#11, view B).
    checklist: checklist::Slot,
    /// The agents' table panels (#15).
    table: table::Slot,
    /// What agents ask through core (#14), oldest first.
    asks: asks::Slot,
    /// The kanban of agents (#13).
    kanban: kanban::Wiring,
    /// The conversation over `aval acp` (#39).
    conversation: conversation::Wiring,
    /// The hub sheet (#46) while it is open.
    hub: Option<Entity<crate::features::hub::shell::HubView>>,
    /// The reads the hub reads with; the real one unless a test sets it.
    hub_reads: Option<crate::features::hub::reads::Reads>,
    hub_runner: Option<crate::features::hub::runner::Runner>,
    hub_backup_reads: Option<crate::features::hub::backups::BackupReads>,
    hub_notes_reads: Option<crate::features::hub::notes::NotesReads>,
    hub_deck_reads: Option<crate::features::hub::decks::DeckReads>,
    hub_memory_reads: Option<crate::features::hub::memory::MemoryReads>,
    /// The bell's notices, what feeds them, and the toasts on screen (#10).
    inbox: Inbox,
    watch: Watch,
    toasts: Toasts,
    pins: PinsState,
    notices: inbox::Wiring,
    shell: shell::Shell,
    /// The name typed over a tab or a space, if any.
    rename: Option<Rename>,
    /// The first-run welcome (#24).
    welcome: onboarding::Welcome,
    /// The water reminder (#26).
    water: crate::features::water::Water,
}

impl FrameView {
    pub fn new(model: FrameModel, theme: Theme) -> Self {
        FrameView {
            model,
            theme,
            titlebar: None,
            sidebar: None,
            core: None,
            terminals: HashMap::new(),
            appearance: None,
            ws: Workspace::default(),
            selection: Selection::default(),
            focus_pending: false,
            panel_focus: false,
            keys: Keys::default(),
            palette: None,
            history: None,
            history_store: crate::features::history::store::Held::open(None),
            history_search: None,
            focus: None,
            host: Host::default(),
            decisions: Queue::default(),
            now: 0,
            guard: Guard::default(),
            closed: ClosedStack::default(),
            notice: None,
            notice_id: 0,
            update: Update::Idle,
            version: env!("CARGO_PKG_VERSION").to_string(),
            skipped: None,
            updater: Updater::off(),
            settings: None,
            agents_open: false,
            panel: None,
            git: None,
            git_gen: 0,
            reporter: None,
            sounds: None,
            activation: None,
            active: false,
            review_socket: None,
            review: None,
            review_gen: 0,
            review_opening: None,
            plan: Default::default(),
            diagram: None,
            checklist: Default::default(),
            table: Default::default(),
            asks: Default::default(),
            kanban: kanban::Wiring::default(),
            conversation: conversation::Wiring::default(),
            hub: None,
            hub_reads: None,
            hub_runner: None,
            hub_backup_reads: None,
            hub_notes_reads: None,
            hub_deck_reads: None,
            hub_memory_reads: None,
            inbox: Inbox::default(),
            watch: Watch::default(),
            toasts: Toasts::default(),
            pins: PinsState::default(),
            notices: inbox::Wiring::default(),
            shell: shell::Shell::default(),
            rename: None,
            welcome: onboarding::Welcome::default(),
            water: Default::default(),
        }
    }

    /// Where the review view reaches core; `with_core` sets it too.
    pub fn set_review_socket(&mut self, socket: PathBuf) {
        self.review_socket = Some(socket);
    }

    /// Guards quit and close with `guard`.
    pub fn with_guard(mut self, guard: Guard) -> Self {
        self.guard = guard;
        self
    }

    /// Asks core what runs without blocking the window: `then` runs with the
    /// answer, or with `Found::Unknown` once the guard's time is out.
    fn probe_core(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Found, &mut Window, &mut Context<Self>) + 'static,
    ) -> Probing {
        let Some(probe) = &self.guard.probe else {
            return Probing::NotWired;
        };
        if self.guard.probing {
            return Probing::Busy;
        }
        self.guard.probing = true;
        let task = probe(cx.background_executor());
        let limit = self.guard.timeout;
        cx.spawn_in(window, async move |this, cx| {
            let timer = cx.background_executor().timer(limit);
            let found = match futures::future::select(task, timer).await {
                Either::Left((Some(running), _)) => Found::Known(running),
                Either::Left((None, _)) => Found::Unreachable,
                Either::Right(_) => Found::Unknown,
            };
            this.update_in(cx, |view, window, cx| {
                view.guard.probing = false;
                then(view, found, window, cx);
            })
            .ok();
        })
        .detach();
        Probing::Started
    }

    /// True when the app may quit now, because no core is wired. Otherwise it
    /// asks core in the background and the answer decides: quit, or the
    /// dialog. The window stays alive meanwhile.
    pub fn guard_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let asked = self.probe_core(window, cx, |view, found, window, cx| {
            if view.settle_quit(found, window, cx) {
                cx.quit();
            }
        });
        asked == Probing::NotWired
    }

    /// What `found` means for quitting: true to quit now, else the dialog is
    /// open. A core that did not answer is unknown, never "nothing runs".
    pub fn settle_quit(
        &mut self,
        found: Found,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (request, content) = match found {
            Found::Unreachable => return true,
            Found::Unknown => (
                app_life::ask_quit(false, OPENER),
                guard_dialogs::quit_unknown(),
            ),
            Found::Known(running) => {
                let summary = Summary::of(&running.ls, &running.agents);
                match app_life::quit(&summary, false, OPENER) {
                    Quit::Now => return true,
                    Quit::Ask(request) => (request, guard_dialogs::quit(&summary)),
                }
            }
        };
        self.guard.pending = Some(Pending::Quit);
        self.show_dialog(request, content, window, cx);
        false
    }

    /// True when pane `pane` may close now, because nothing is to be asked.
    /// Otherwise core is asked in the background and the answer decides.
    pub fn guard_close(&mut self, pane: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let terminal = self
            .model
            .columns
            .iter()
            .flat_map(|c| &c.panes)
            .find(|p| p.id == pane)
            .map(|p| p.terminal.clone());
        let Some(terminal) = terminal else {
            return true;
        };
        let pane = pane.to_string();
        let asked = self.probe_core(window, cx, move |view, found, window, cx| {
            // With core's model, clearing the close is a `pane.close` call.
            if view.settle_close(&terminal, found, window, cx) && view.ws.tree.model {
                view.close_pane(&pane, false, window, cx);
            }
        });
        asked == Probing::NotWired
    }

    /// What `found` means for closing the pane of `terminal`: true to close
    /// now, else a dialog asks or the pane stays. A core that did not answer
    /// keeps the pane: nothing is stopped on a guess.
    pub fn settle_close(
        &mut self,
        terminal: &str,
        found: Found,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let running = match found {
            Found::Known(running) => running,
            Found::Unreachable => return true,
            Found::Unknown => {
                tracing::warn!("core did not say if {terminal} works: the pane stays");
                return false;
            }
        };
        let state = running
            .agents
            .iter()
            .find(|a| a.terminal == terminal)
            .map(|a| a.state);
        match close_pane(state, OPENER) {
            Close::Now => true,
            Close::Ask(request) => {
                let name = self
                    .program_of(terminal)
                    .unwrap_or_else(|| terminal.to_string());
                let pane = self.pane_of(terminal).filter(|_| self.ws.tree.model);
                self.guard.pending = Some(match pane {
                    Some(pane) => Pending::ClosePaneTree {
                        pane,
                        terminal: terminal.to_string(),
                    },
                    None => Pending::ClosePane {
                        terminals: vec![terminal.to_string()],
                    },
                });
                self.show_dialog(request, guard_dialogs::close_pane(&name), window, cx);
                false
            }
        }
    }

    /// The box of the tab shown that holds `terminal`.
    fn pane_of(&self, terminal: &str) -> Option<String> {
        let mut boxes = self.model.columns.iter().flat_map(|c| &c.panes);
        boxes.find(|p| p.terminal == terminal).map(|p| p.id.clone())
    }

    /// The program terminal `id` runs, as the board names panes.
    fn program_of(&self, id: &str) -> Option<String> {
        let tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        let mut terminals = tabs.flat_map(|t| t.panes.values());
        terminals.find(|t| t.id == id).map(program)
    }

    /// A button of a guard dialog ran. Quitting stops nothing: core keeps
    /// running (docs/core-contract.md section 3); only "stop" kills.
    pub fn dialog_activate(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Done {
        let done = match (self.guard.pending.take(), id) {
            (Some(Pending::Quit), "quit") => Done::Quit,
            (Some(Pending::Restart), "quit") => Done::Restart,
            (Some(Pending::ClosePane { terminals }), "stop") => {
                if let Some(stop) = &self.guard.stopper {
                    stop(&terminals);
                }
                let closed = terminals.first().and_then(|t| self.closed_of(t));
                if let Some(closed) = closed {
                    self.show_notice(closed.name.clone(), cx);
                    self.closed.push(closed);
                }
                Done::Stopped
            }
            (Some(Pending::ClosePaneTree { pane, .. }), "stop") => {
                // The close is remembered when core answers `Done`.
                self.close_pane(&pane, true, window, cx);
                Done::Stopped
            }
            (
                Some(Pending::TabFolder {
                    tab,
                    workspace,
                    panes,
                }),
                id,
            ) if matches!(id, "close" | "new" | "retry") => {
                self.folder_card_done(id, tab, workspace, panes, window, cx);
                self.host.close(window, cx);
                cx.notify();
                return if id == "close" {
                    Done::Stopped
                } else {
                    Done::Reopened
                };
            }
            (Some(Pending::CloseTab { panes }), "stop") => {
                for pane in panes {
                    self.close_pane(&pane, true, window, cx);
                }
                Done::Stopped
            }
            (Some(Pending::Folder { closed }), "retry") => {
                self.host.close(window, cx);
                self.open_closed(closed, window, cx);
                cx.notify();
                return Done::Reopened;
            }
            (Some(Pending::Folder { closed }), "new") => {
                let cwd = self.workspace_folder(&closed.workspace);
                self.host.close(window, cx);
                self.open_closed(Closed { cwd, ..closed }, window, cx);
                cx.notify();
                return Done::Reopened;
            }
            _ => Done::Nothing,
        };
        if done != Done::Nothing {
            self.host.close(window, cx);
            cx.notify();
        }
        done
    }

    /// Tells the window which version runs.
    pub fn with_version(mut self, version: &str) -> Self {
        self.version = version.to_string();
        self
    }

    /// Wires the live update flow and reads the skipped version it remembers.
    pub fn with_updater(mut self, updater: Updater) -> Self {
        self.skipped = updater.skipped();
        self.updater = updater;
        self
    }

    /// Looks for a newer version; a recent result is reused (6 h).
    pub fn check_update(&mut self, cx: &mut Context<Self>) {
        self.run_updater(cx, |updater| updater.check(false, unix_now()));
    }

    /// Starts one of the updater's jobs and feeds its events to the machine
    /// as they arrive.
    fn run_updater(
        &mut self,
        cx: &mut Context<Self>,
        job: impl FnOnce(&Updater) -> Option<UnboundedReceiver<UpdateEvent>>,
    ) {
        let Some(mut events) = job(&self.updater) else {
            return;
        };
        cx.spawn(async move |this, cx| {
            while let Some(event) = futures::StreamExt::next(&mut events).await {
                if this
                    .update(cx, |view, cx| view.update_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    /// Feeds the update machine one event and redraws the button.
    pub fn update_event(&mut self, event: UpdateEvent, cx: &mut Context<Self>) {
        let ctx = UpdateContext {
            current: &self.version,
            skipped: self.skipped.as_deref(),
        };
        self.update = std::mem::replace(&mut self.update, Update::Idle).step(event, &ctx);
        self.rebuild(cx);
        self.show_update_in_settings(cx);
    }

    /// True when the app may restart now, because no core is wired.
    /// Otherwise core is asked in the background; the primary of the dialog
    /// restarts (`Done::Restart`).
    pub fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let asked = self.probe_core(window, cx, |view, found, window, cx| {
            if view.settle_restart(found, window, cx) {
                cx.restart();
            }
        });
        asked == Probing::NotWired
    }

    /// What `found` means for restarting: true to restart now, else the
    /// dialog is open.
    pub fn settle_restart(
        &mut self,
        found: Found,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let version = match &self.update {
            Update::Ready(v) => v.clone(),
            _ => self.version.clone(),
        };
        let (request, content) = match found {
            Found::Unreachable => return true,
            Found::Unknown => (
                app_life::ask_quit(true, OPENER),
                guard_dialogs::restart_unknown(&version),
            ),
            Found::Known(running) => {
                let summary = Summary::of(&running.ls, &running.agents);
                match app_life::quit(&summary, true, OPENER) {
                    Quit::Now => return true,
                    Quit::Ask(request) => (request, guard_dialogs::restart(&summary, &version)),
                }
            }
        };
        self.guard.pending = Some(Pending::Restart);
        self.show_dialog(request, content, window, cx);
        false
    }

    /// A button of Ajustes > App.
    pub fn update_action(
        &mut self,
        action: UpdateAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            UpdateAction::Check => {
                self.update = Update::Idle;
                self.run_updater(cx, |updater| updater.check(true, unix_now()));
            }
            UpdateAction::Start => {
                self.update_event(UpdateEvent::Start, cx);
                if let Update::Downloading { version, .. } = self.update.clone() {
                    self.run_updater(cx, |updater| updater.download(&version));
                }
            }
            UpdateAction::Skip => {
                if let Update::Available(version) = &self.update {
                    self.updater.remember_skip(version);
                    self.skipped = Some(version.clone());
                    self.update = Update::Idle;
                    self.rebuild(cx);
                }
            }
            UpdateAction::Restart => {
                if self.restart(window, cx) {
                    cx.restart();
                }
            }
        }
        self.show_update_in_settings(cx);
    }

    /// Ajustes > App shows the machine as it is now.
    fn show_update_in_settings(&self, cx: &mut Context<Self>) {
        let (version, update, skipped) = (&self.version, &self.update, &self.skipped);
        if let Some(dialog) = self.settings.as_ref().and_then(|d| d.upgrade()) {
            dialog.update(cx, |d, cx| {
                d.set_update(version.clone(), update.clone(), skipped.clone(), cx)
            });
        }
    }

    /// The update button: a finished update restarts; the others open Settings,
    /// where the progress and the failures show.
    fn update_clicked(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.update {
            Update::Ready(_) => {
                if self.restart(window, cx) {
                    cx.restart();
                }
            }
            _ => self.open_settings(window, cx),
        }
    }

    /// A pane closed this run can come back.
    pub fn can_reopen(&self) -> bool {
        self.closed.can_reopen()
    }

    /// The title of the notice on screen, if any.
    pub fn notice(&self) -> Option<String> {
        let agent = self.notice.as_deref()?;
        Some(t_with("app_life.closed.title", &[("agent", agent)]))
    }

    /// Brings the last closed pane back.
    pub fn reopen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        if let Some(closed) = self.closed.pop() {
            self.open_closed(closed, window, cx);
        }
        cx.notify();
    }

    /// Opens `closed` where it was, or asks when its folder is gone. Only
    /// agents come back this way, so a missing folder is always the card.
    fn open_closed(&mut self, closed: Closed, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace_folder(&closed.workspace);
        let exists = |path: &str| self.guard.folder_exists(path);
        match resolve_folder(&closed.cwd, &workspace, Kind::Agent, exists) {
            Folder::Here(_) => self.run_plan(&closed),
            Folder::Card { path } | Folder::Fallback { cwd: path } => {
                self.guard.pending = Some(Pending::Folder { closed });
                let request = guard_dialogs::folder_request(OPENER);
                self.show_dialog(request, guard_dialogs::folder(&path), window, cx);
            }
        }
    }

    fn run_plan(&self, closed: &Closed) {
        if let Some(run) = &self.guard.runner {
            run(&reopen_plan(closed, false));
        }
    }

    /// A folder of workspace `id` that exists: the first pane's that does.
    fn workspace_folder(&self, id: &str) -> String {
        let space = self.ws.tree.workspaces.iter().find(|w| w.id == id);
        let panes = space.into_iter().flat_map(|w| &w.tabs);
        let mut cwds = panes.flat_map(|t| t.panes.values()).map(|t| &t.cwd);
        cwds.find(|cwd| self.guard.folder_exists(cwd))
            .cloned()
            .unwrap_or_default()
    }

    /// What closing terminal `id` leaves to reopen it.
    fn closed_of(&self, id: &str) -> Option<Closed> {
        self.ws.tree.workspaces.iter().find_map(|space| {
            space.tabs.iter().find_map(|tab| {
                let terminal = tab.panes.values().find(|t| t.id == id)?;
                Some(Closed {
                    name: program(terminal),
                    tab: tab.id.clone(),
                    workspace: space.id.clone(),
                    command: terminal.command.clone(),
                    cwd: terminal.cwd.clone(),
                })
            })
        })
    }

    /// Shows the "closed" notice for six seconds.
    fn show_notice(&mut self, agent: String, cx: &mut Context<Self>) {
        self.notice = Some(agent);
        self.notice_id += 1;
        let id = self.notice_id;
        cx.spawn(async move |this, cx| {
            let wait = std::time::Duration::from_secs(CLOSED_NOTICE_SECS);
            cx.background_executor().timer(wait).await;
            this.update(cx, |view, cx| {
                if view.notice_id == id {
                    view.notice = None;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The window's focus handle, made on first use.
    pub fn opener_focus(&mut self, cx: &mut Context<Self>) -> FocusHandle {
        self.focus.get_or_insert_with(|| cx.focus_handle()).clone()
    }

    pub fn dialog_open(&self) -> bool {
        self.host.is_open()
    }

    /// The agents blocked now; the pill counts them and ⌘J walks them.
    pub fn set_decisions(&mut self, items: Vec<Decision>, now: u64, cx: &mut Context<Self>) {
        self.sync_decisions(items, now);
        self.rebuild(cx);
    }

    fn sync_decisions(&mut self, items: Vec<Decision>, now: u64) {
        self.now = now;
        self.decisions.sync(items, now);
        self.decisions.tick(now);
    }

    /// The pane that holds the open decision card, and what the card shows.
    pub fn docked_card(&self) -> Option<(String, CardView)> {
        let pane = self.decisions.card()?.pane.clone();
        Some((pane, self.decisions.card_view(self.now)?))
    }

    /// A press on an answer button. The key goes to the agent through `send`
    /// off the UI thread; the receipt shows once core took it. A refused
    /// send leaves the card as it was.
    pub fn answer(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let on = self
            .docked_card()
            .is_some_and(|(_, card)| card.buttons.iter().any(|b| b.choice == choice && b.enabled));
        let terminal = self.docked_card().and_then(|(pane, _)| {
            let mut boxes = self.model.columns.iter().flat_map(|c| &c.panes);
            boxes.find(|p| p.id == pane).map(|p| p.terminal.clone())
        });
        let (Some(terminal), Some(send), true) = (terminal, &self.guard.answerer, on) else {
            return;
        };
        let task = send(cx.background_executor(), &terminal, choice);
        cx.spawn(async move |this, cx| {
            let sent = task.await;
            this.update(cx, |view, cx| match sent {
                Ok(()) => view.receipt(choice, cx),
                Err(code) => tracing::warn!("answer not sent: {code}"),
            })
            .ok();
        })
        .detach();
    }

    /// Core took the key: the card shows its receipt for a few seconds.
    fn receipt(&mut self, choice: Choice, cx: &mut Context<Self>) {
        if self.decisions.answer(choice, self.now).is_err() {
            return;
        }
        cx.notify();
        let until = self.now + SHOWN_FOR;
        cx.spawn(async move |this, cx| {
            let wait = std::time::Duration::from_secs(SHOWN_FOR);
            cx.background_executor().timer(wait).await;
            this.update(cx, |view, cx| {
                view.now = wall_now().max(until);
                view.decisions.tick(view.now);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Core went away or came back: the answers follow.
    pub fn set_core_connected(&mut self, connected: bool, cx: &mut Context<Self>) {
        self.decisions.set_connected(connected);
        self.asks.set_connected(connected);
        if let Some(view) = self.conversation_session() {
            view.update(cx, |session, cx| session.set_offline(!connected, cx));
        }
        cx.notify();
    }

    /// Opens the decision queue over the scrim.
    pub fn show_queue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let binding = self.keys.keymap.chord_of("decisions.next");
        let binding = binding
            .map(|c| c.glyphs(self.keys.keymap.mac))
            .unwrap_or_default();
        let (items, now, theme) = (self.decisions.items().to_vec(), self.now, self.theme);
        let queue = cx.new(|cx| QueueView::new(items, now, binding, theme, cx));
        let focus = queue.read(cx).focus_handle(cx);
        cx.subscribe_in(&queue, window, |this, _, ev: &QueueEvent, window, cx| {
            this.host.close(window, cx);
            if let QueueEvent::Pick(pane) = ev {
                this.click(pane, cx);
            }
            cx.notify();
        })
        .detach();
        let opener = window.focused(cx).unwrap_or_else(|| self.opener_focus(cx));
        self.host.open_anchored(
            queue.into(),
            queue::WIDTH,
            (queue::ANCHOR_TOP, queue::ANCHOR_RIGHT),
            &focus,
            opener,
            window,
            cx,
        );
    }

    /// ⌘J: focuses the pane of the decision after the focused pane's own, the oldest when it has none.
    fn next_decision(&mut self, cx: &mut Context<Self>) {
        let focused = self
            .model
            .columns
            .iter()
            .flat_map(|c| &c.panes)
            .find(|p| p.focused)
            .map(|p| p.id.clone());
        let next = self
            .decisions
            .next(focused.as_deref())
            .map(|d| d.pane.clone());
        if let Some(pane) = next {
            self.click(&pane, cx);
        }
    }

    /// Hosts a dialog request over the scrim. Its own focus trap keeps the
    /// keys; Esc closes it. Running a button is not wired yet (no opener runs one).
    pub fn show_dialog(
        &mut self,
        request: Request,
        content: Content,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let theme = self.theme;
        let dialog = cx.new(|cx| DialogView::new(request, content, theme, cx));
        let focus = dialog.read(cx).focus_handle(cx);
        cx.subscribe_in(&dialog, window, |this, _, ev: &DialogEvent, window, cx| {
            match ev {
                DialogEvent::Closed(_) => {
                    this.guard.pending = None;
                    this.host.close(window, cx)
                }
                DialogEvent::Activate(id) => match this.dialog_activate(id, window, cx) {
                    Done::Quit => cx.quit(),
                    Done::Stopped => tracing::info!("stopped"),
                    Done::Restart => cx.restart(),
                    Done::Reopened => {}
                    Done::Nothing => tracing::info!("dialog button {id} has no handler yet"),
                },
            }
            cx.notify();
        })
        .detach();
        let opener = window.focused(cx).unwrap_or_else(|| self.opener_focus(cx));
        self.host.open(
            dialog.into(),
            (dialog::WIDTH, None),
            &focus,
            opener,
            window,
            cx,
        );
    }

    /// The open Settings dialog.
    pub fn settings_dialog(&self) -> Option<Entity<SettingsDialog>> {
        self.settings.as_ref()?.upgrade()
    }

    /// The agents footer's sounds line; none while the panel is closed.
    pub fn footer_sounds(&self) -> Option<bool> {
        self.sounds
    }

    /// Opens Settings over the scrim; Esc or its close button gives the focus back.
    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = config_path(|k| std::env::var(k).ok()) else {
            tracing::warn!("no HOME: settings cannot open");
            return;
        };
        let store = match Store::open(&path) {
            Ok(store) => store,
            Err(err) => {
                tracing::warn!("{} not read: {err}", path.display());
                return;
            }
        };
        let dialog = cx.new(|cx| {
            let mut dialog = SettingsDialog::new(Section::Appearance, store, cx);
            dialog.set_sounds(crate::features::agents::sounds::on_disk(), cx);
            dialog.read_sounds(self.review_socket.clone(), cx);
            dialog.set_update(
                self.version.clone(),
                self.update.clone(),
                self.skipped.clone(),
                cx,
            );
            dialog
        });
        self.settings = Some(dialog.downgrade());
        let focus = dialog.read(cx).focus_handle(cx);
        cx.subscribe_in(
            &dialog,
            window,
            |this, _, ev: &SettingsEvent, window, cx| {
                match ev {
                    SettingsEvent::Changed(settings) => {
                        this.theme = settings.appearance.theme;
                        palettes::set_active(settings.appearance.colors);
                        crate::i18n::apply(settings, crate::i18n::os_locale().as_deref());
                        cx.refresh_windows();
                        this.apply_font_size(settings.terminal.font_size.get(), cx);
                        Prefs::apply(&settings.motion, cx);
                        this.notices.settings = settings.notifications.clone();
                        this.set_water(settings.water.clone(), cx);
                        this.rebuild(cx);
                    }
                    SettingsEvent::Dismissed => this.host.close(window, cx),
                    SettingsEvent::WaterPreview => this.show_water_now(cx),
                    SettingsEvent::Update(action) => this.update_action(*action, window, cx),
                    SettingsEvent::Sounds(on) => this.sounds = this.sounds.map(|_| *on),
                }
                cx.notify();
            },
        )
        .detach();
        let opener = window.focused(cx).unwrap_or_else(|| self.opener_focus(cx));
        let size = (settings_dialog::WIDTH, Some(settings_dialog::HEIGHT));
        self.host
            .open(dialog.into(), size, &focus, opener, window, cx);
    }

    /// Binds keys by `keys` (the window passes the user's keymap file).
    pub fn with_keys(mut self, keys: Keys) -> Self {
        self.keys = keys;
        self
    }

    /// The state the enabled predicates read. No agent state yet: no agent is in the pane.
    fn keys_context(&self) -> KeysContext {
        KeysContext {
            agent_in_pane: false,
            can_reopen: self.closed.can_reopen(),
            model: self.ws.tree.model,
        }
    }

    /// Every key reaches here before the terminal; what is not a binding goes on.
    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some()
            || self.host.is_open()
            || self.help_open()
            || self.usage_open()
            || self.hub_open()
            || self.history.is_some()
        {
            return;
        }
        if self.git_card_key(&ev.keystroke.key, window, cx) {
            cx.stop_propagation();
            return;
        }
        if self.rename_key(ev, window, cx) {
            cx.stop_propagation();
            return;
        }
        if ev.keystroke.key == "escape" && self.ws.agents.stop_view().is_some() {
            cx.stop_propagation();
            self.on_panel(&PanelEvent::Cancel, window, cx);
            return;
        }
        match self.keys.on_key(&ev.keystroke, &self.keys_context()) {
            Press::Pass => {}
            Press::Handled => {
                cx.stop_propagation();
                cx.notify();
            }
            Press::Run(id) => {
                cx.stop_propagation();
                self.run(id, window, cx);
            }
        }
    }

    /// Runs action `id` as a key or the palette would.
    pub fn act(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.run(id, window, cx)
    }

    /// Runs action `id`. Actions without a handler yet are logged; the registry
    /// gates them off in the palette and the leader.
    fn run(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "leader.open" => self.keys.leader.open(),
            "app.palette" => self.open_palette(window, cx),
            "decisions.next" => self.next_decision(cx),
            "review.open" => self.toggle_review(window, cx),
            "plan.open" => self.toggle_plan(window, cx),
            "kanban.open" => self.toggle_kanban(window, cx),
            "conversation.open" => self.toggle_conversation(window, cx),
            "history.open" => self.open_history(window, cx),
            hub if hub == aval_desktop_core::hub::OPEN => {
                self.open_hub(aval_desktop_core::hub::Page::Overview, window, cx)
            }
            hub if aval_desktop_core::hub::Page::from_action(hub).is_some() => {
                if let Some(page) = aval_desktop_core::hub::Page::from_action(hub) {
                    self.open_hub(page, window, cx)
                }
            }
            "inbox.open" => self.show_inbox(window, cx),
            "git.open" => self.toggle_git(window, cx),
            "app.settings" => self.open_settings(window, cx),
            "onboarding.open" => self.reopen_welcome(window, cx),
            "app.quit" => {
                if self.guard_quit(window, cx) {
                    cx.quit()
                }
            }
            "pane.reopen" => self.reopen(window, cx),
            "agent.list" | "layout.toggle_right" => self.toggle_right(cx),
            "layout.toggle_sidebar" => self.toggle_sidebar(cx),
            "app.help" => self.open_help(window, cx),
            "agent.usage" => self.open_usage(window, cx),
            "window.minimize" => window.minimize_window(),
            "app.hide" => cx.hide(),
            "agent.stop" => self.ask_stop(),
            _ if self.model_action(id, window, cx) => {}
            _ if self.terminal_action(id, cx) => {}
            _ if self.tab_action(id, window, cx) => {}
            "pane.close" => {
                let mut panes = self.model.columns.iter().flat_map(|c| &c.panes);
                let focused = panes.find(|p| p.focused).map(|p| p.id.clone());
                if let Some(pane) = focused
                    && self.guard_close(&pane, window, cx)
                    && self.ws.tree.model
                {
                    self.close_pane(&pane, false, window, cx);
                }
            }
            _ => match terminal_bytes(id) {
                Some(bytes) => self.send_to_focused(bytes, cx),
                None => tracing::info!("action {id} has no handler yet"),
            },
        }
        if id != "leader.open" {
            self.keys.ran(id);
        }
        cx.notify();
    }

    fn send_to_focused(&self, bytes: &[u8], cx: &Context<Self>) {
        let focused = self
            .model
            .columns
            .iter()
            .flat_map(|c| &c.panes)
            .find(|p| p.focused);
        if let Some(view) = focused.and_then(|p| self.terminals.get(&p.terminal)) {
            view.read(cx).wired.send(bytes.to_vec());
        }
    }

    /// Whether the command palette is open, for the tests.
    pub fn palette_open(&self) -> bool {
        self.palette.is_some()
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ctx = self.keys_context();
        let errors = self
            .keys
            .errors()
            .iter()
            .map(|e| {
                let key = if e.key.is_empty() { &e.action } else { &e.key };
                t_with(
                    "keys.palette.error",
                    &[("file", Keys::file_name()), ("key", key)],
                )
            })
            .collect();
        let (entries, recent, theme) = (
            self.keys.entries(&ctx),
            self.keys.recent().to_vec(),
            self.theme,
        );
        let palette = cx.new(|cx| PaletteView::new(entries, recent, errors, theme, cx));
        window.focus(&palette.read(cx).focus_handle(cx), cx);
        cx.subscribe_in(
            &palette,
            window,
            |this, _, ev: &PaletteEvent, window, cx| {
                this.palette = None;
                this.focus_pending = true;
                if let PaletteEvent::Run(id) = ev {
                    this.run(id, window, cx);
                }
                cx.notify();
            },
        )
        .detach();
        self.palette = Some(palette);
    }

    /// Whether the past conversations picker is open, for the tests.
    pub fn history_open(&self) -> bool {
        self.history.is_some()
    }

    /// Keeps the history in the file at `path`; without it the history ends with the window.
    pub fn with_history(mut self, path: Option<PathBuf>) -> Self {
        self.history_store = crate::features::history::store::Held::open(path);
        self
    }

    /// Replaces the records and the search of the picker (tests fake them).
    pub fn set_history(
        &mut self,
        store: crate::features::history::store::Held,
        search: crate::features::history::read::Search,
    ) {
        self.history_store = store;
        self.history_search = Some(search);
    }

    /// The open picker, for the tests.
    pub fn history_view(&self) -> Option<Entity<crate::features::history::picker::PickerView>> {
        self.history.clone()
    }

    /// Opens the past conversations picker over this workspace.
    fn open_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::features::history::{
            self,
            picker::{PickerEvent, PickerView},
            read,
        };
        if self.history.is_some() {
            return;
        }
        let store = self.history_store.store.clone();
        let workspace = self.shell.home.clone().unwrap_or_default();
        let search = self
            .history_search
            .clone()
            .unwrap_or_else(|| read::real(self.review_socket.clone(), &workspace));
        let (clock, theme) = (history::clock(), self.theme);
        let view = cx.new(|cx| PickerView::new(store, search, &workspace, clock, theme, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        cx.subscribe_in(&view, window, |this, view, ev: &PickerEvent, window, cx| {
            let changed = match ev {
                PickerEvent::Rename { record, title } => {
                    this.history_store.edit(|s| s.rename(record, title));
                    true
                }
                PickerEvent::Delete(id) => {
                    this.history_store.edit(|s| s.delete(id));
                    true
                }
                PickerEvent::Close | PickerEvent::Resume(_) | PickerEvent::NewWith(_) => false,
            };
            if changed {
                let store = this.history_store.store.clone();
                return view.update(cx, |v, cx| v.set_store(store, cx));
            }
            this.history = None;
            match ev {
                PickerEvent::Resume(past) => this.resume_conversation(past, window, cx),
                PickerEvent::NewWith(text) => this.converse(text, window, cx),
                _ => this.focus_pending = true,
            }
            cx.notify();
        })
        .detach();
        self.history = Some(view);
    }

    /// Tells core the window's focus; sent only when it changed.
    fn report_focus(&mut self) {
        if let Some(reporter) = &mut self.reporter {
            reporter.report(self.active);
        }
    }

    /// Makes the boxes host terminals opened over the socket at `socket`.
    pub fn with_core(mut self, socket: PathBuf, font_size: u8) -> Self {
        self.guard = Guard::over(socket.clone());
        self.checklist.over(socket.clone());
        self.asks.over(socket.clone());
        self.review_socket = Some(socket.clone());
        self.reporter = Some(FocusReporter::new(socket.clone()));
        self.core = Some((socket, font_size));
        self.pins.held = Held::open(pins_path(|k| std::env::var(k).ok()));
        self
    }

    /// A click on pane `id` focuses its box and its terminal.
    fn click(&mut self, id: &str, cx: &mut Context<Self>) {
        if panes::focus(&mut self.model, id) {
            let asks = self.decisions.items().iter().any(|d| d.pane == id);
            if asks && self.decisions.card().is_none_or(|c| c.pane != id) {
                self.decisions.open(id);
            }
            self.selection.pick_pane(id);
            self.focus_pending = true;
            cx.notify();
        }
    }

    /// Opens the views the boxes need and drops the ones they do not.
    fn sync_terminals(&mut self, cx: &mut Context<Self>) {
        let Some((socket, font_size)) = self.core.clone() else {
            return;
        };
        let have: Vec<String> = self.terminals.keys().cloned().collect();
        let plan = panes::plan(&have, &panes::wanted(&self.model));
        for id in &plan.drop {
            self.terminals.remove(id);
        }
        for id in &plan.open {
            match TerminalView::spawn(&socket, id, self.theme, font_size, cx) {
                Ok(view) => {
                    self.wire_links(id, &view, cx);
                    self.terminals.insert(id.clone(), view);
                    self.focus_pending = true;
                }
                Err(err) => tracing::warn!("terminal {id} did not open: {err}"),
            }
        }
    }

    /// Draws core's state `ws`, on the tab and pane the user picked, from the
    /// next frame on.
    pub fn set_workspace(&mut self, mut ws: Workspace, cx: &mut Context<Self>) {
        ws.agents.keep_stop_of(&self.ws.agents);
        let up = matches!(ws.link, LinkState::Ready);
        ws.agents.follow_link(&self.ws.agents, up, wall_now());
        if panes::reopen(&self.ws.link, &ws.link) {
            // Their streams ended with the old core; `sync_terminals` opens them anew.
            self.terminals.clear();
            if let Some(reporter) = &mut self.reporter {
                reporter.lost();
            }
        }
        // Core cannot remove an exited terminal: the window does not list it.
        ws.tree = ws.tree.live();
        self.ws = ws;
        // Core forgets the focus with a link; a retry after a failed send lands here too.
        self.report_focus();
        self.feed_decisions();
        self.feed_inbox(cx);
        self.feed_conversation(cx);
        self.rebuild(cx);
    }

    /// The blocked agents of the roster become the queue, and the link says
    /// whether an answer can go out.
    fn feed_decisions(&mut self) {
        let now = wall_now();
        let (pane, name) = (
            |terminal: &str| self.tab_of(terminal).map(|(_, _, pane)| pane.to_string()),
            |terminal: &str| {
                let tab = self.tab_of(terminal).map(|(_, name, _)| name.to_string());
                tab.unwrap_or_else(|| terminal.to_string())
            },
        );
        let items = self.ws.agents.blocked(&pane, &name);
        self.sync_decisions(items, now);
        let up = matches!(self.ws.link, LinkState::Ready);
        self.decisions.set_connected(up);
        self.asks.set_connected(up);
        self.decisions
            .set_sendable(up && self.guard.answerer.is_some());
    }

    /// A click on a sidebar row shows that tab, or that space's first one, and
    /// focuses its pane like a click on the pane does.
    fn pick(&mut self, pick: &Pick, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.take().is_some() {
            self.rebuild(cx);
        }
        let picked = match pick {
            Pick::Tab(id) => {
                self.selection.pick_tab(id);
                true
            }
            Pick::Space(id) => self.selection.pick_space(&self.ws.tree, id),
            Pick::RenameTab(id) => {
                self.rename_picked(Target::Tab(id.clone()), cx);
                false
            }
            Pick::RenameSpace(id) => {
                self.rename_picked(Target::Space(id.clone()), cx);
                false
            }
            Pick::NewSpace => {
                self.run("space.new", window, cx);
                false
            }
            Pick::Hub => {
                self.run(aval_desktop_core::hub::OPEN, window, cx);
                false
            }
        };
        if picked {
            self.focus_pending = true;
            self.rebuild(cx);
        }
    }

    /// The tab that holds terminal `id`, as the agents list names it, and the
    /// pane that shows it.
    fn tab_of(&self, id: &str) -> Option<(&str, &str, &str)> {
        let mut tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        tabs.find_map(|tab| {
            let (pane, _) = tab.panes.iter().find(|(_, t)| t.id == id)?;
            Some((tab.id.as_str(), tab.name.as_str(), pane.as_str()))
        })
    }

    /// `agent.stop`: asks before stopping the agent of the focused pane.
    fn ask_stop(&mut self) {
        let mut panes = self.model.columns.iter().flat_map(|c| &c.panes);
        let Some(terminal) = panes.find(|p| p.focused).map(|p| p.terminal.clone()) else {
            return;
        };
        let name = self.tab_of(&terminal).map(|(_, name, _)| name.to_string());
        if let Some(name) = name {
            self.agents_open = true;
            self.ws.agents.ask_stop(&terminal, &name);
        }
    }

    /// The agents panel, made on first use and fed the roster every frame.
    fn agents_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<PanelView> {
        let names: HashMap<String, String> = self
            .ws
            .tree
            .workspaces
            .iter()
            .flat_map(|w| &w.tabs)
            .flat_map(|tab| tab.panes.values().map(|t| (t.id.clone(), tab.name.clone())))
            .collect();
        let mut panes = self.model.columns.iter().flat_map(|c| &c.panes);
        let current = panes.find(|p| p.focused).map(|p| p.terminal.clone());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (roster, theme, sounds) = (self.ws.agents.clone(), self.theme, self.sounds);
        let feed = move |v: &mut PanelView| {
            v.roster = roster;
            v.theme = theme;
            v.now = now;
            v.sounds = sounds;
            v.current = current;
            v.names = Box::new(move |id| names.get(id).cloned().unwrap_or_else(|| id.to_string()));
        };
        if let Some(panel) = &self.panel {
            panel.update(cx, |v, cx| {
                feed(v);
                cx.notify();
            });
            return panel.clone();
        }
        let mut view = PanelView {
            roster: Default::default(),
            theme,
            now,
            names: Box::new(|id| id.to_string()),
            sounds: None,
            current: None,
            cursor: None,
            focus: cx.focus_handle(),
        };
        feed(&mut view);
        let panel = cx.new(|_| view);
        cx.subscribe_in(&panel, window, |this, _, ev: &PanelEvent, window, cx| {
            this.on_panel(ev, window, cx)
        })
        .detach();
        self.panel = Some(panel.clone());
        panel
    }

    fn on_panel(&mut self, ev: &PanelEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            PanelEvent::Show(id) => {
                let found = self
                    .tab_of(id)
                    .map(|(tab, _, pane)| (tab.to_string(), pane.to_string()));
                if let Some((tab, pane)) = found {
                    self.selection.pick_tab(&tab);
                    self.selection.pick_pane(&pane);
                    self.focus_pending = true;
                    self.rebuild(cx);
                }
            }
            PanelEvent::Cancel => self.ws.agents.cancel_stop(),
            PanelEvent::Dismiss => self.ws.agents.dismiss_result(),
            PanelEvent::Confirm => {
                if let Some(id) = self.ws.agents.confirm_stop() {
                    let answer = match &self.guard.killer {
                        Some(kill) => kill(&id),
                        None => Err("peer".to_string()),
                    };
                    self.ws
                        .agents
                        .stopped(answer.as_ref().map(|_| ()).map_err(String::as_str));
                }
            }
            PanelEvent::NewTab => self.run("tab.new", window, cx),
            PanelEvent::Close => self.agents_open = false,
            PanelEvent::Leave => {
                self.focus_pending = true;
                cx.notify();
            }
        }
        cx.notify();
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let Selection { tab, pane } = &self.selection;
        let model = FrameModel::new(&self.ws, tab.as_deref(), pane.as_deref());
        self.show(model, cx);
    }

    fn show(&mut self, mut model: FrameModel, cx: &mut Context<Self>) {
        model.titlebar.decisions = (self.decisions.items().len() + self.asks.waiting()) as u32;
        model.titlebar.bell = self.bell();
        model.titlebar.update = titlebar::update_pill(&self.update);
        self.apply_edit(&mut model);
        if let Some(bar) = &self.titlebar {
            bar.update(cx, |v, cx| {
                v.model = model.titlebar.clone();
                cx.notify();
            });
        }
        if let Some(side) = &self.sidebar {
            side.update(cx, |v, cx| {
                v.model = model.sidebar.clone();
                cx.notify();
            });
        }
        self.model = model;
        self.sync_terminals(cx);
        cx.notify();
    }
}

impl Render for FrameView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focus = self.opener_focus(cx);
        let c = palette(self.theme, window.appearance()).colors;
        let checklist = self.checklist_card(window, cx);
        let table = self.table_card(window, cx);
        if self.appearance.is_none() && self.theme == Theme::System {
            // Every view reads the palette in `render`; a refresh redraws them all.
            self.appearance = Some(window.observe_window_appearance(|window, _| window.refresh()));
        }
        if self.activation.is_none() && self.reporter.is_some() {
            self.active = window.is_window_active();
            self.report_focus();
            self.activation = Some(cx.observe_window_activation(window, |this, window, cx| {
                this.active = window.is_window_active();
                this.report_focus();
                if this.active {
                    this.refresh_git(cx);
                }
            }));
        }
        if let Some(mount) = self.diagram.as_mut() {
            mount.take_focus(window, cx);
        }
        if std::mem::take(&mut self.focus_pending) {
            let focused = self
                .model
                .columns
                .iter()
                .flat_map(|c| &c.panes)
                .find(|p| p.focused);
            let terminal = focused.and_then(|p| self.terminals.get(&p.terminal));
            match (self.conversation_view(), terminal) {
                // It covers the panes: the keys are its own.
                (Some(talk), _) => window.focus(&talk.read(cx).focus_handle(cx), cx),
                (_, Some(view)) => window.focus(&view.read(cx).focus_handle(), cx),
                // No terminal to give it to (a window with no core): the window keeps it.
                (None, None) => window.focus(&focus, cx),
            }
        }
        self.focus_ask(window, cx);
        self.mount_welcome(window, cx);
        self.check_folder_card(window, cx);
        let agents =
            (self.agents_open && self.git.is_none()).then(|| self.agents_panel(window, cx));
        if let Some(panel) = agents
            .as_ref()
            .filter(|_| std::mem::take(&mut self.panel_focus))
        {
            window.focus(&panel.read(cx).focus_handle(cx), cx);
        }
        let (model, theme) = (&self.model, self.theme);
        let titlebar = match &self.titlebar {
            Some(titlebar) => titlebar.clone(),
            None => {
                let titlebar = cx.new(|_| TitleBarView {
                    model: model.titlebar.clone(),
                    theme,
                });
                cx.subscribe_in(
                    &titlebar,
                    window,
                    |this, _, ev: &TitleBarEvent, window, cx| match ev {
                        TitleBarEvent::Decisions => this.show_queue(window, cx),
                        TitleBarEvent::Bell => this.act("inbox.open", window, cx),
                        TitleBarEvent::Update => this.update_clicked(window, cx),
                        TitleBarEvent::NewTab => this.run("tab.new", window, cx),
                        TitleBarEvent::PickTab(n) => this.pick_tab_at(*n, cx),
                        TitleBarEvent::CloseTab(n) => this.close_tab_at(*n, window, cx),
                        TitleBarEvent::RenameTab(n) => this.rename_tab_at(*n, cx),
                        TitleBarEvent::RenameSpace => this.run("space.rename", window, cx),
                        TitleBarEvent::RightPanel => this.run("agent.list", window, cx),
                        TitleBarEvent::Sidebar => this.run("layout.toggle_sidebar", window, cx),
                    },
                )
                .detach();
                self.titlebar = Some(titlebar.clone());
                titlebar
            }
        };
        let sidebar = match &self.sidebar {
            Some(sidebar) => sidebar.clone(),
            None => {
                let sidebar = cx.new(|_| SidebarView {
                    model: model.sidebar.clone(),
                    theme,
                });
                cx.subscribe_in(&sidebar, window, |this, _, pick: &Pick, window, cx| {
                    this.pick(pick, window, cx)
                })
                .detach();
                self.sidebar = Some(sidebar.clone());
                sidebar
            }
        };
        let docked = self.docked_card();
        let reduce = cx.reduce_motion();
        // An ask names no pane: it docks over the main area, under a decision.
        let ask = match (&docked, self.ask_card(), self.ask_parts()) {
            (None, Some(view), Some(parts)) => Some(asks::dock(&view, &parts, reduce, c, cx)),
            _ => None,
        };
        let review = self.review.as_ref().map(|m| m.view.clone());
        let board = self.kanban_view(cx);
        let talk = self.conversation_view();
        let empty = self.empty_view(c, cx);
        let pins_bar = self.pins_bar(c, cx);
        let columns: Vec<_> = match &model.layout {
            Some(layout) => vec![
                split(
                    layout,
                    &mut 0,
                    &self.terminals,
                    docked.as_ref(),
                    reduce,
                    c,
                    cx,
                )
                .flex_1(),
            ],
            None => model
                .columns
                .iter()
                .enumerate()
                .map(|(i, col)| column(i, col, &self.terminals, docked.as_ref(), reduce, c, cx))
                .collect(),
        };
        // Only a tint: the git card needs no `features::scrim` (#220 guard test) and the banner takes no keys; the host uses it.
        let mut scrim = Hsla::from(c.scrim);
        scrim.a = SCRIM_ALPHA;
        let island = self.keys.leader.is_open().then(|| {
            let lead = self.keys.keymap.chord_of("leader.open");
            let lead = lead
                .map(|l| l.glyphs(self.keys.keymap.mac))
                .unwrap_or_default();
            island(&self.keys.leader, &self.keys_context(), &lead, c)
        });
        let reduce_toasts = Prefs::get(cx).fade().is_zero();
        let toast = self.notice().map(|title| {
            let chord = self.keys.keymap.chord_of("pane.reopen");
            let keys = chord.map(|k| k.glyphs(self.keys.keymap.mac));
            let reopen = cx.listener(|this, _, window, cx| this.reopen(window, cx));
            toast(title, keys.unwrap_or_default(), c, reopen)
        });
        let toasts = stack(
            self.toasts.items(),
            c,
            reduce_toasts,
            &self.toast_handlers(),
            cx,
        );
        div()
            .relative()
            .size_full()
            .track_focus(&focus)
            .capture_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.on_key(ev, window, cx)),
            )
            .flex()
            .flex_col()
            .bg(c.win)
            .text_color(c.fg)
            .font_family("Inter")
            .text_size(px(12.))
            .child(titlebar)
            .child(
                div()
                    .flex_1()
                    .p(px(6.))
                    .flex()
                    .gap(px(6.))
                    .children(
                        self.sidebar_shown()
                            .then(|| div().w(px(260.)).h_full().flex_none().child(sidebar)),
                    )
                    .child(with_bar(
                        pins_bar,
                        div()
                            .relative()
                            .flex_1()
                            .h_full()
                            .flex()
                            .gap(px(6.))
                            .children(self.plan.panel())
                            .children(self.diagram.as_ref().map(diagram::Mount::panel))
                            .children(checklist)
                            .children(table)
                            .children(match (talk, review, board, empty) {
                                (Some(view), ..) => vec![div().flex_1().h_full().child(view)],
                                (None, Some(view), ..) => vec![div().flex_1().h_full().child(view)],
                                (None, None, Some(view), _) => {
                                    vec![div().flex_1().h_full().child(view)]
                                }
                                (None, None, None, Some(empty)) => vec![empty],
                                (None, None, None, None) => columns,
                            })
                            .children(ask)
                            .children(model.banner.as_ref().map(|b| {
                                div()
                                    .absolute()
                                    .size_full()
                                    .rounded(px(12.))
                                    .bg(scrim)
                                    .child(banner_card(b, c))
                            })),
                    ))
                    .children(agents.map(|p| div().w(px(260.)).h_full().flex_none().child(p)))
                    .children(
                        self.git
                            .as_ref()
                            .map(|g| div().w(px(260.)).h_full().flex_none().child(g.view.clone())),
                    ),
            )
            .children(island)
            .children(self.git_card_overlay(scrim, cx))
            .children(self.host.overlay(scrim))
            .children(self.palette.clone())
            .children(self.history.clone())
            .children(self.help_view())
            .children(self.usage_view())
            .children(self.hub_view())
            .children(toast)
            .children(self.folder_notice().map(|text| folder::notice(text, c)))
            .children(self.water_layer(c, cx))
            .children(toasts)
            .children(self.welcome.mount.as_ref().map(|m| m.view.clone()))
    }
}

/// The notice after a pane closes: what happened, that it is kept, and how to undo it.
fn toast(
    title: String,
    keys: String,
    c: &'static Colors,
    reopen: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(24.))
        .w_full()
        .flex()
        .justify_center()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(c.border)
                .bg(c.raised)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::MEDIUM).child(title))
                        .child(div().text_color(c.muted).child(t("app_life.closed.saved"))),
                )
                .child(
                    div()
                        .id("reopen")
                        .role(Role::Button)
                        .aria_label(SharedString::from(t("app_life.closed.reopen")))
                        .h(px(28.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .px(px(12.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(c.border)
                        .on_click(reopen)
                        .child(t("app_life.closed.reopen"))
                        .child(div().text_color(c.muted).child(keys)),
                ),
        )
}

fn column(
    i: usize,
    col: &Column,
    terminals: &HashMap<String, Entity<TerminalView>>,
    docked: Option<&(String, CardView)>,
    reduce: bool,
    c: &'static Colors,
    cx: &mut Context<FrameView>,
) -> Div {
    let weight = col.weight as f32;
    div()
        .w(px(weight))
        .flex_basis(px(weight))
        .flex_grow(weight)
        .flex_shrink(weight)
        .h_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .children(
            col.panes
                .iter()
                .enumerate()
                .map(|(j, pane)| pane_box(i * 100 + j, pane, terminals, docked, reduce, c, cx)),
        )
}

/// Core's layout, drawn as it is: each split shares its space by the ratio
/// (thousandths for the first side), a `row` side by side, a `column` stacked.
fn split(
    node: &Layout,
    next: &mut usize,
    terminals: &HashMap<String, Entity<TerminalView>>,
    docked: Option<&(String, CardView)>,
    reduce: bool,
    c: &'static Colors,
    cx: &mut Context<FrameView>,
) -> Div {
    match node {
        Layout::Pane(pane) => {
            *next += 1;
            div()
                .size_full()
                .flex()
                .child(pane_box(*next, pane, terminals, docked, reduce, c, cx))
        }
        Layout::Split { dir, ratio, a, b } => {
            let side =
                |share: u16, node: &Layout, next: &mut usize, cx: &mut Context<FrameView>| {
                    let share = f32::from(share);
                    split(node, next, terminals, docked, reduce, c, cx)
                        .flex_basis(px(share))
                        .flex_grow(share)
                        .flex_shrink(share)
                        .min_w(px(0.))
                        .min_h(px(0.))
                };
            let first = side(*ratio, a, next, cx);
            let second = side(1000u16.saturating_sub(*ratio), b, next, cx);
            let base = div().size_full().flex().gap(px(6.));
            match dir {
                Dir::Row => base.flex_row(),
                Dir::Column => base.flex_col(),
            }
            .child(first)
            .child(second)
        }
    }
}

fn pane_box(
    n: usize,
    pane: &PaneBox,
    terminals: &HashMap<String, Entity<TerminalView>>,
    docked: Option<&(String, CardView)>,
    reduce: bool,
    c: &'static Colors,
    cx: &mut Context<FrameView>,
) -> gpui::Stateful<Div> {
    let id = pane.id.clone();
    let card = docked.filter(|(p, _)| *p == pane.id).map(|(_, view)| {
        let press = |choice| -> OnAnswer {
            Box::new(cx.listener(move |this, _, _, cx| this.answer(choice, cx)))
        };
        card::dock(view, reduce, c, press)
    });
    div()
        .id(("pane", n))
        .relative()
        .role(Role::Group)
        .aria_label(SharedString::from(pane.label.clone()))
        .flex_1()
        .rounded(px(12.))
        .border_1()
        .border_color(if pane.focused { c.strong } else { c.border })
        .bg(c.panel)
        .overflow_hidden()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| this.click(&id, cx)),
        )
        .children(terminals.get(&pane.terminal).cloned())
        .children(card)
}

fn banner_card(b: &Banner, c: &'static Colors) -> impl IntoElement {
    let tone = match b.tone {
        Tone::Muted => c.muted,
        Tone::Warn => c.warn,
        Tone::Fail => c.fail,
    };
    div()
        .id("core-banner")
        .role(Role::Status)
        .aria_label(SharedString::from(b.title.clone()))
        .aria_description(SharedString::from(b.hint.clone()))
        .absolute()
        .top(px(12.))
        .left(px(12.))
        .right(px(12.))
        .flex()
        .items_center()
        .gap(px(12.))
        .py(px(12.))
        .pl(px(16.))
        .pr(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(c.border)
        .bg(c.raised)
        .child(
            div()
                .w(px(16.))
                .flex_none()
                .flex()
                .justify_center()
                .text_color(tone)
                .font_family("JetBrains Mono")
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(b.glyph),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(b.title.clone()),
                )
                .child(
                    div()
                        .line_height(px(16.))
                        .text_color(c.muted)
                        .child(b.hint.clone()),
                ),
        )
        .children(
            b.secondary
                .as_ref()
                .map(|s| action("secondary", s, false, c)),
        )
        .child(action("primary", &b.primary, true, c))
}

fn action(id: &'static str, b: &Button, primary: bool, c: &'static Colors) -> impl IntoElement {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(SharedString::from(b.label.clone()))
        .h(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .px(px(12.))
        .rounded(px(8.))
        .when(primary, |d| {
            d.bg(c.fg)
                .text_color(c.win)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!primary, |d| d.border_1().border_color(c.border))
        .child(div().relative().top(px(1.)).child(b.label.clone()))
}

/// The pane area, under the "Fijados" bar when the repo has pins.
fn with_bar(bar: Option<gpui::Stateful<gpui::Div>>, area: gpui::Div) -> gpui::Div {
    match bar {
        None => area,
        Some(bar) => div()
            .flex_1()
            .h_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(bar)
            .child(area.w_full()),
    }
}
