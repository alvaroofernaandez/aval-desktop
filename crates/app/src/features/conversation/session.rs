//! One conversation in a window: the transcript, the composer line, the
//! permission dock, and the channel pair of the driver thread. The transcript
//! lives here (the reducer is pure); the thread owns the ACP client.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use aval_desktop_core::composer::picker;
use aval_desktop_core::composer::{Action, Composer};
use aval_desktop_core::conversation::changed::Group;
use aval_desktop_core::conversation::chips::{Chip, Kind, Level, ring};
use aval_desktop_core::conversation::{Choice, Transcript, Update};
use aval_desktop_core::i18n::{active_locale, format_cost};
use aval_desktop_core::settings::Theme;
use aval_desktop_protocol::acp::terminals::Observed;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    AnyElement, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    Keystroke, Render, ScrollHandle, Window, div, prelude::*, px,
};

use super::driver::{Command, Event, reduce};
use super::repo::repo_of;
use super::{
    activity, chip_cards, chips as session_chips, context_card, new_session, permission, transcript,
};
use crate::features::composer::{self, chips, files, input};
use crate::features::decisions::card::OnAnswer;
use crate::features::water::local_minutes;
use crate::theme::colors::Colors;
use crate::theme::motion::Clock;
use crate::theme::palette;
use aval_desktop_core::history::Record;
use aval_desktop_core::hub_relay::State as Relay;

/// What the window needs to hear from the conversation.
pub enum SessionEvent {
    /// Esc with nothing to cancel or answer.
    Close,
    /// "Abrir en la terminal": show the pane of this core terminal.
    OpenTerminal(String),
    /// Show the changes of this file, or of the whole folder.
    OpenReview(Option<PathBuf>),
    /// "Ajustes" of the ring's card: the hub's page of relay.
    OpenRelay,
    /// The Tareas chip: show or close the plan of the conversation's folder.
    OpenPlan,
    /// The picker chose another agent: a new conversation with it.
    SwitchAgent(String),
    /// A message left or a turn ended: there is something new to keep.
    Moved,
    /// "Añade o quita agentes en Ajustes".
    OpenSettings,
}

/// What a card hangs from: one shows at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Card {
    Chip(Kind),
    /// The context ring.
    Context,
}

/// How often the clock of a working command card is redrawn.
const TICK: Duration = Duration::from_millis(100);

/// From the end of the box to its card, as the board draws it.
const CONTEXT_RIGHT: f32 = 103.;

impl EventEmitter<SessionEvent> for Session {}

/// Minutes since midnight as "14:32".
fn clock(minutes: &u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

pub struct Session {
    transcript: Transcript,
    composer: Composer,
    /// A paste was refused; the notice stays until the next key.
    refused: bool,
    focus: FocusHandle,
    scroll: ScrollHandle,
    /// The rows of the `/` and `@` menus.
    menu: ScrollHandle,
    theme: Theme,
    /// The agent's name, for the notice and the empty screen.
    agent: String,
    /// What `aval acp -- <id>` runs.
    agent_id: String,
    folder: String,
    /// The agent's id for this session, once it has one.
    id: Option<String>,
    /// The title of the past conversation still loading.
    resuming: Option<String>,
    commands: Option<Sender<Command>>,
    clock: Instant,
    /// The core terminals the workspace can show, for "Abrir en la terminal".
    openable: HashSet<String>,
    ticking: bool,
    /// The card that was opened; `card` says whether it still shows.
    card: Option<Card>,
    /// The rows of the helpers card, and the one Enter opens.
    helpers: ScrollHandle,
    chosen: Option<usize>,
    /// The helper whose activity was opened; `activity` says whether it still shows.
    activity: Option<String>,
    /// When each command began, in local minutes since midnight.
    began: HashMap<String, u16>,
    /// When the agent last finished, in the same minutes; none before it does here.
    settled: Option<u16>,
    /// What the changes card lists, found when it opens and when a turn ends.
    groups: Vec<Group>,
    /// Relay on this folder; none until core says.
    relay: Option<Relay>,
}

impl Session {
    pub fn new(theme: Theme, agent: &str, folder: &str, cx: &mut Context<Self>) -> Self {
        Session {
            transcript: Default::default(),
            composer: Composer::default(),
            refused: false,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            menu: ScrollHandle::new(),
            theme,
            agent: picker::find(agent).map_or(agent, |a| a.name).into(),
            agent_id: agent.into(),
            folder: folder.into(),
            id: None,
            resuming: None,
            commands: None,
            clock: Instant::now(),
            openable: HashSet::new(),
            ticking: false,
            card: None,
            helpers: ScrollHandle::new(),
            chosen: None,
            activity: None,
            began: HashMap::new(),
            settled: None,
            groups: Vec::new(),
            relay: None,
        }
    }

    /// This conversation is the past one `id`, `title`, that its agent still has to load.
    /// What is typed until then waits in the queue.
    pub fn resuming(&mut self, id: &str, title: &str) {
        self.id = Some(id.into());
        self.resuming = Some(title.into());
        self.composer.set_running(true);
    }

    /// A turn runs, so there is something to stop. Loading the past is not one.
    fn busy(&self) -> bool {
        self.composer.running() && self.resuming.is_none()
    }

    /// Wires the driver thread: its events reduce into the transcript as they arrive.
    /// Dropping the session drops the sender, which ends the agent.
    pub fn connect(
        &mut self,
        commands: Sender<Command>,
        mut events: UnboundedReceiver<Event>,
        cx: &mut Context<Self>,
    ) {
        self.commands = Some(commands);
        let root = PathBuf::from(&self.folder);
        cx.spawn(async move |this, cx| {
            let files = cx.background_spawn(async move { files::list(&root) }).await;
            this.update(cx, |s, cx| s.set_files(files, cx)).ok();
        })
        .detach();
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this.update(cx, |s, cx| s.event(event, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// What the history keeps of it, moved at `now` (Unix seconds).
    pub fn record(&self, now: i64) -> Option<Record> {
        let items = self.transcript.items();
        Record::of(self.id()?, &self.agent_id, &self.folder, items, now)
    }

    /// The card that shows: one that lost its chip is gone, and a menu of the box
    /// takes the same place.
    pub fn card(&self) -> Option<Card> {
        let drawn = |card: &Card| match card {
            Card::Chip(kind) => self.chip_row().iter().any(|c| c.kind == *kind),
            Card::Context => self.context().is_some(),
        };
        self.card
            .filter(|card| !self.composer.menu_open() && drawn(card))
    }

    /// The id of the helper whose activity shows.
    pub fn activity(&self) -> Option<&str> {
        let id = self.activity.as_deref()?;
        self.transcript.activity(id).map(|_| id)
    }

    fn open_activity(&mut self, id: &str, cx: &mut Context<Self>) {
        self.activity = Some(id.into());
        self.set_card(None, cx);
        self.tick(cx);
    }

    /// The open activity, drawn.
    fn activity_view(
        &self,
        at: Option<u64>,
        reduce: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shown = self.transcript.activity(self.activity()?)?;
        let back = cx.listener(|this, _, _, cx| {
            this.activity = None;
            this.set_card(Some(Card::Chip(Kind::Helpers)), cx)
        });
        let view = activity::view(&shown, self.now(), at, Box::new(back), reduce, c);
        Some(view.into_any_element())
    }

    fn chip_row(&self) -> Vec<Chip> {
        self.transcript.chip_row(match self.card {
            Some(Card::Chip(kind)) => Some(kind),
            _ => None,
        })
    }

    /// The ring; it warns only while relay acts on this folder.
    fn context(&self) -> Option<(u32, Level)> {
        ring(self.transcript.usage, self.relay == Some(Relay::Active))
    }

    /// Opens `card`, or closes it if it shows.
    fn toggle_card(&mut self, card: Card, cx: &mut Context<Self>) {
        let open = self.card() == Some(card);
        self.set_card((!open).then_some(card), cx);
    }

    /// Opens the card of `card`, over any other, or closes it.
    fn set_card(&mut self, card: Option<Card>, cx: &mut Context<Self>) {
        if [self.card, card].contains(&Some(Card::Chip(Kind::Processes))) {
            self.transcript.see_failed();
        }
        if card == Some(Card::Chip(Kind::Changes)) {
            self.group_changes();
        }
        if card == Some(Card::Chip(Kind::Helpers)) {
            self.choose(0);
        }
        self.card = card;
        cx.notify();
    }

    fn choose(&mut self, row: usize) {
        self.chosen = Some(row);
        self.helpers.scroll_to_item(row);
    }

    /// ↑ ↓ choose in the helpers card and Enter opens the chosen one. Any other key
    /// is for the box, and gives Enter back to it. Says whether it took the key.
    fn helper_key(&mut self, ks: &Keystroke, cx: &mut Context<Self>) -> bool {
        if self.card() != Some(Card::Chip(Kind::Helpers)) {
            return false;
        }
        let helpers = self.transcript.turn_helpers();
        let last = helpers.len().saturating_sub(1);
        let chosen = self.chosen.take();
        cx.notify();
        match ks.key.as_str() {
            _ if ks.modifiers.modified() => return false,
            "up" => self.choose(chosen.filter(|i| *i > 0).map_or(last, |i| i - 1)),
            "down" => self.choose(chosen.filter(|i| *i < last).map_or(0, |i| i + 1)),
            "enter" => match chosen.and_then(|i| helpers.get(i)) {
                Some(helper) => self.open_activity(&helper.id, cx),
                None => return false,
            },
            _ => return false,
        }
        true
    }

    fn group_changes(&mut self) {
        self.groups = self
            .transcript
            .change_groups(Path::new(&self.folder), repo_of);
    }

    /// Asks the window for the review of `file`, or of the whole folder.
    fn open_review(&mut self, file: Option<PathBuf>, cx: &mut Context<Self>) {
        self.set_card(None, cx);
        cx.emit(SessionEvent::OpenReview(file));
    }

    /// The open card of a chip, drawn.
    fn card_view(
        &self,
        at: Option<u64>,
        reduce: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Option<(Kind, AnyElement)> {
        let Card::Chip(kind) = self.card()? else {
            return None;
        };
        let view = match kind {
            Kind::Processes => {
                let rows = self.transcript.processes().into_iter().map(|p| {
                    let id = p.terminal.clone();
                    chip_cards::Process {
                        job: p.job(self.now()),
                        at: self.began.get(&id).map_or_else(String::new, clock),
                        open: self.can_open(&id).then(|| -> OnAnswer {
                            Box::new(cx.listener(move |this, _, _, cx| this.open_terminal(&id, cx)))
                        }),
                    }
                });
                chip_cards::processes(rows.collect(), reduce, c)
            }
            Kind::Changes => {
                let at = self.settled.as_ref().map(clock);
                chip_cards::changes(&self.groups, at, reduce, c, |file| {
                    let file = file.map(Path::to_path_buf);
                    Box::new(cx.listener(move |this, _, _, cx| this.open_review(file.clone(), cx)))
                })
            }
            Kind::Helpers => {
                let helpers = self.transcript.turn_helpers();
                let chosen = (self.chosen, &self.helpers);
                chip_cards::helpers(&helpers, chosen, at, reduce, c, |id| {
                    let id = id.to_string();
                    Box::new(cx.listener(move |this, _, _, cx| this.open_activity(&id, cx)))
                })
            }
            Kind::Tasks => return None,
        };
        Some((kind, view))
    }

    /// The ring's card, drawn while it is the open one.
    fn context_view(
        &self,
        reduce: bool,
        c: &'static Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.card() != Some(Card::Context) {
            return None;
        }
        let (used, size) = self.transcript.usage?;
        let (pct, level) = self.context()?;
        let card = context_card::Context {
            used,
            size,
            pct,
            level,
            relay: self.relay,
        };
        let compact = self.transcript.compact();
        let compact = compact.filter(|_| self.composer.accepts());
        let on = context_card::On {
            compact: compact.map(|text| -> OnAnswer {
                Box::new(cx.listener(move |this, _, _, cx| {
                    this.set_card(None, cx);
                    let action = this.composer.submit(text.clone());
                    this.run(action, cx)
                }))
            }),
            relay: Box::new(cx.listener(|this, _, _, cx| {
                this.set_card(None, cx);
                cx.emit(SessionEvent::OpenRelay)
            })),
        };
        Some(context_card::view(&card, on, reduce, c))
    }

    /// The folder the agent works in.
    pub fn folder(&self) -> &str {
        &self.folder
    }

    pub fn composer(&self) -> &Composer {
        &self.composer
    }

    /// The folder's files for the `@` menu.
    pub fn set_files(&mut self, files: Vec<String>, cx: &mut Context<Self>) {
        self.composer.set_files(files);
        cx.notify();
    }

    pub fn transcript(&self) -> &Transcript {
        &self.transcript
    }

    /// The terminals the workspace holds; a command card links only to those.
    pub fn set_openable(&mut self, terminals: HashSet<String>, cx: &mut Context<Self>) {
        self.openable = terminals;
        cx.notify();
    }

    /// The core link dropped or came back: offline the box keeps the message, and
    /// back online only the queue's next message goes.
    pub fn set_offline(&mut self, offline: bool, cx: &mut Context<Self>) {
        if self.composer.offline() == offline {
            return;
        }
        let action = self.composer.set_offline(offline);
        self.run(action, cx);
        cx.notify();
    }

    pub fn can_open(&self, terminal: &str) -> bool {
        self.openable.contains(terminal)
    }

    /// Asks the window to show `terminal`; nothing if it cannot.
    pub fn open_terminal(&mut self, terminal: &str, cx: &mut Context<Self>) {
        if self.can_open(terminal) {
            self.set_card(None, cx);
            cx.emit(SessionEvent::OpenTerminal(terminal.to_string()));
        }
    }

    /// What relay does on this folder: the ring warns from its thresholds while it acts.
    pub fn set_relay(&mut self, state: Relay, cx: &mut Context<Self>) {
        self.relay = Some(state);
        cx.notify();
    }

    fn now(&self) -> u64 {
        self.clock.elapsed().as_millis() as u64
    }

    fn event(&mut self, event: Event, cx: &mut Context<Self>) {
        let now = self.now();
        let mut next = Action::None;
        let moved = matches!(
            event,
            Event::Started(_) | Event::Finished(_) | Event::Failed(_)
        );
        match &event {
            Event::Started(id) => self.id = Some(id.clone()),
            Event::Terminal(Observed::Started { id, .. }) => {
                self.began.insert(id.clone(), local_minutes());
            }
            Event::Update(Update::Commands(names)) => self.composer.set_commands(names.clone()),
            // A failed turn is over too: the queue goes on.
            Event::Finished(_) | Event::Failed(_) => next = self.composer.finished(),
            Event::Resumed => {
                self.resuming = None;
                next = self.composer.finished();
            }
            Event::Exited | Event::NotResumed => {
                self.resuming = None;
                self.composer.set_running(false);
            }
            _ => {}
        }
        if matches!(event, Event::Finished(_) | Event::Failed(_) | Event::Exited) {
            self.settled = Some(local_minutes());
        }
        reduce(&mut self.transcript, event, now, &self.agent);
        if self.card == Some(Card::Chip(Kind::Changes)) {
            self.group_changes();
        }
        self.composer.set_locked(self.transcript.pending.is_some());
        if moved {
            cx.emit(SessionEvent::Moved);
        }
        self.run(next, cx);
        self.scroll.scroll_to_bottom();
        self.tick(cx);
        cx.notify();
    }

    /// The seconds of a working command, or of the helper whose activity shows, run.
    fn seconds_run(&self) -> bool {
        let helper = || self.transcript.activity(self.activity.as_deref()?);
        self.transcript.commands_working() || helper().is_some_and(|a| a.ended.is_none())
    }

    /// Redraws until no seconds run.
    fn tick(&mut self, cx: &mut Context<Self>) {
        if self.ticking || !self.seconds_run() {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let go = this.update(cx, |s, cx| {
                    s.ticking = s.seconds_run();
                    cx.notify();
                    s.ticking
                });
                if !go.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// What the composer decided: a prompt, a cancel, or a refused paste.
    fn run(&mut self, action: Action, cx: &mut Context<Self>) {
        let sent = match (&action, &self.commands) {
            (Action::Send(text), Some(tx)) => {
                let root = Path::new(&self.folder);
                let files = self.composer.mentions(text);
                let files = files.iter().map(|f| root.join(f)).collect();
                tx.send(Command::Prompt(text.clone(), files)).is_ok()
            }
            (Action::Cancel, Some(tx)) => tx.send(Command::Cancel).is_ok(),
            (Action::SetMode(id), Some(tx)) => tx.send(Command::SetMode(id.clone())).is_ok(),
            _ => false,
        };
        match action {
            Action::Send(text) if sent => {
                self.transcript.submit(text, self.now());
                cx.emit(SessionEvent::Moved);
            }
            // Never left: the text goes back to the box instead of getting lost.
            Action::Send(text) => self.composer.unsent(text),
            Action::TooLong => self.refused = true,
            Action::SwitchAgent(id) => cx.emit(SessionEvent::SwitchAgent(id)),
            Action::OpenSettings => cx.emit(SessionEvent::OpenSettings),
            _ => {}
        }
        cx.notify();
    }

    /// A suggestion of the new-conversation screen: sent as typed.
    pub fn suggest(&mut self, text: &str, cx: &mut Context<Self>) {
        let action = match self.composer.insert(text) {
            Action::None => self.composer.enter(),
            refused => refused,
        };
        self.run(action, cx);
    }

    fn answer(&mut self, choice: Choice, cx: &mut Context<Self>) {
        if let Some((id, result)) = self.transcript.answer(choice)
            && let Some(tx) = &self.commands
        {
            let _ = tx.send(Command::Respond { id, result });
        }
        self.composer.set_locked(self.transcript.pending.is_some());
        cx.notify();
    }

    fn open_agents(&mut self, cx: &mut Context<Self>) {
        self.composer.open_agents(&self.agent_id);
        cx.notify();
    }

    fn open_modes(&mut self, cx: &mut Context<Self>) {
        let available: Vec<_> = (self.transcript.modes.iter())
            .map(|m| (m.id.clone(), m.name.clone()))
            .collect();
        self.composer
            .open_modes(&available, self.transcript.mode.as_deref());
        cx.notify();
    }

    /// The chips of the box: the context and the cost only once the agent reported usage.
    pub fn chips(&self, light: bool) -> chips::Chips {
        let locale = active_locale();
        let t = &self.transcript;
        let mode = t
            .mode
            .as_ref()
            .and_then(|id| t.modes.iter().find(|m| &m.id == id));
        chips::Chips {
            agent: self.agent.clone(),
            agent_id: self.agent_id.clone(),
            mode: mode.map(|m| m.name.clone()),
            context: self.context(),
            context_open: self.card() == Some(Card::Context),
            cost: t.cost_cents.map(|c| format_cost(locale, c as f64 / 100.0)),
            light,
        }
    }

    /// How far the helpers card is scrolled, for the tests.
    pub fn helpers_scrolled(&self) -> f32 {
        -f32::from(self.helpers.offset().y)
    }

    /// How far the open menu is scrolled, for the tests.
    pub fn menu_scrolled(&self) -> f32 {
        -f32::from(self.menu.offset().y)
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
            let action = self.composer.insert(&text);
            self.run(action, cx);
        }
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        // Before a pending question: this Esc is for the card, not an answer.
        if ks.key == "escape" && self.card().is_some() {
            return self.set_card(None, cx);
        }
        if self.helper_key(ks, cx) {
            return;
        }
        // A menu of the box is over the panel, so Esc closes that first.
        if ks.key == "escape" && self.activity().is_some() && !self.composer.menu_open() {
            self.activity = None;
            return cx.notify();
        }
        if let Some(p) = &self.transcript.pending {
            let choice = match ks.key.as_str() {
                "escape" => Some(Choice::Cancelled),
                k => k.chars().next().and_then(|c| p.key(c)),
            };
            if let Some(choice) = choice {
                self.answer(choice, cx);
            }
            return;
        }
        self.refused = false;
        let idle = !self.busy() && !self.composer.menu_open();
        if ks.key == "escape" && idle {
            return cx.emit(SessionEvent::Close);
        }
        if ks.key == "k" && ks.modifiers.control {
            return self.open_agents(cx);
        }
        if ks.key == "tab" && ks.modifiers.shift {
            return self.open_modes(cx);
        }
        if ks.key == "v" && ks.modifiers.platform {
            return self.paste(cx);
        }
        if let Some(action) = composer::apply(&mut self.composer, ks) {
            self.menu.scroll_to_item(self.composer.selected());
            self.run(action, cx);
        }
    }
}

impl Focusable for Session {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Session {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = palette(self.theme, window.appearance());
        let c = palette.colors;
        let reduce = cx.reduce_motion();
        let blank = self.transcript.items().is_empty();
        let row = self.chip_row();
        let pulses = |c: &Chip| c.kind == Kind::Helpers && c.count.n > 0;
        let at = row.iter().any(pulses).then(|| Clock::sample(cx)).flatten();
        let card = self.card_view(at, reduce, c, cx);
        let context = self.context_view(reduce, c, cx);
        let activity = self.activity_view(at, reduce, c, cx);
        let state = input::State {
            running: self.busy(),
            locked: self.transcript.pending.is_some(),
            refused: self.refused,
            caret: self.focus.is_focused(window),
            reduce,
            menu: self.menu.clone(),
            chips: self.chips(palette.is_light()),
        };
        let on = input::Handlers {
            send: Box::new(cx.listener(|this, _, _, cx| {
                let action = this.composer.enter();
                this.run(action, cx)
            })),
            stop: Box::new(cx.listener(|this, _, _, cx| this.run(Action::Cancel, cx))),
            unqueue: Box::new(cx.listener(|this, _, _, cx| {
                let last = this.composer.queue().len().saturating_sub(1);
                this.composer.unqueue(last);
                cx.notify();
            })),
            chips: chips::On {
                agent: Box::new(cx.listener(|this, _, _, cx| this.open_agents(cx))),
                mode: Box::new(cx.listener(|this, _, _, cx| this.open_modes(cx))),
                context: Box::new(
                    cx.listener(|this, _, _, cx| this.toggle_card(Card::Context, cx)),
                ),
            },
        };
        div()
            .id("conversation")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.key(ev, cx)))
            .size_full()
            .flex()
            .bg(c.panel)
            .text_color(c.fg)
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(match (&self.resuming, blank) {
                        (Some(title), _) => {
                            new_session::resuming(title, &self.agent, &self.folder, reduce, c)
                                .into_any_element()
                        }
                        (None, true) => new_session::view(
                            &self.agent,
                            &self.folder,
                            reduce,
                            c,
                            |text| -> OnAnswer {
                                Box::new(cx.listener(move |this, _, _, cx| this.suggest(&text, cx)))
                            },
                        )
                        .into_any_element(),
                        (None, false) => div()
                            .id("transcript")
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .flex()
                            .flex_col()
                            .items_center()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .py(px(16.))
                            .child(transcript::view(
                                &self.transcript,
                                self.now(),
                                |terminal| -> Option<OnAnswer> {
                                    let id = terminal.to_string();
                                    self.can_open(terminal).then(|| -> OnAnswer {
                                        Box::new(cx.listener(move |this, _, _, cx| {
                                            this.open_terminal(&id, cx)
                                        }))
                                    })
                                },
                                reduce,
                                c,
                            ))
                            .into_any_element(),
                    })
                    .children(self.transcript.pending.as_ref().map(|p| {
                        permission::card(p, reduce, c, |choice| -> OnAnswer {
                            Box::new(cx.listener(move |this, _, _, cx| this.answer(choice, cx)))
                        })
                    }))
                    .child(
                        div()
                            .w(px(transcript::COLUMN))
                            .my(px(16.))
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .children((!row.is_empty()).then(|| {
                                session_chips::row(&row, card, at, reduce, c, |kind| match kind {
                                    Kind::Tasks => {
                                        Some(Box::new(cx.listener(|_, _, _, cx| {
                                            cx.emit(SessionEvent::OpenPlan)
                                        })))
                                    }
                                    Kind::Helpers | Kind::Processes | Kind::Changes => {
                                        Some(Box::new(cx.listener(move |this, _, _, cx| {
                                            this.toggle_card(Card::Chip(kind), cx)
                                        })))
                                    }
                                })
                            }))
                            .child(
                                div()
                                    .relative()
                                    .child(input::view(&self.composer, state, c, on))
                                    .children(context.map(|card| {
                                        let right = CONTEXT_RIGHT + context_card::WIDTH;
                                        div().absolute().top_0().right(px(right)).child(card)
                                    })),
                            ),
                    ),
            )
            .children(activity)
    }
}
