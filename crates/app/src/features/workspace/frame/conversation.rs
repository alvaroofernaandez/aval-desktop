//! The conversation over the pane area (#39): opened on the focused pane's folder,
//! it starts `aval acp` through the driver. Closing drops the `Session`, which drops
//! the driver's sender and with it the child. "Open in terminal" only hides it: the
//! agent keeps running, and so does the terminal it shows.

use std::path::Path;
use std::sync::mpsc::Sender;

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};

use super::FrameView;
use crate::features::conversation::driver::{self, Command, Event};
use crate::features::conversation::session::{Session, SessionEvent};
use crate::features::hub::reads::{self, aval_path};
use crate::features::review::session::Plan;
use aval_desktop_core::history::Record;
use aval_desktop_core::hub::Load;
use aval_desktop_core::hub::Page;
use aval_desktop_core::hub_relay::state;
use aval_desktop_protocol::link::LinkState;

/// The agent the conversation talks to: its command.
const AGENT: &str = "claude";

/// Starts the driver of an agent for a folder, with core's socket for the agent's terminals
/// and the past session to load, if any.
pub type Spawn = Box<
    dyn FnMut(
        &Path,
        Option<&Path>,
        &str,
        Option<&str>,
    ) -> (Sender<Command>, UnboundedReceiver<Event>),
>;

pub(super) struct Wiring {
    spawn: Spawn,
    open: Option<Open>,
}

struct Open {
    view: Entity<Session>,
    hidden: bool,
    /// The past session it continues.
    past: Option<Record>,
    _events: Subscription,
}

impl Default for Wiring {
    fn default() -> Self {
        Wiring {
            spawn: Box::new(|cwd, socket, agent, load| match aval_path() {
                Ok(aval) => driver::spawn(&aval, agent, cwd, socket, load),
                // No `aval`: the conversation opens and says the agent is gone.
                Err(_) => {
                    let (events, rx) = unbounded();
                    let _ = events.unbounded_send(Event::Exited);
                    (std::sync::mpsc::channel().0, rx)
                }
            }),
            open: None,
        }
    }
}

impl FrameView {
    /// Starts conversations through `spawn` instead of the real `aval acp` (tests).
    pub fn set_conversation_spawn(&mut self, spawn: Spawn) {
        self.conversation.spawn = spawn;
    }

    pub fn conversation_open(&self) -> bool {
        self.conversation.open.as_ref().is_some_and(|o| !o.hidden)
    }

    /// `conversation.open`: a new conversation in the focused pane's folder, or closes it.
    pub(super) fn toggle_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.conversation.open.as_ref().is_some_and(|o| o.hidden) {
            return self.show_conversation(window, cx);
        }
        if self.conversation.open.take().is_some() {
            self.focus_pending = true;
            cx.notify();
            return;
        }
        self.start_conversation(AGENT, None, window, cx);
    }

    fn show_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.conversation.open.as_mut() {
            open.hidden = false;
            window.focus(&open.view.read(cx).focus_handle(cx), cx);
            cx.notify();
        }
    }

    /// Takes the conversation off the screen, for the review; whether it was there.
    pub(super) fn hide_conversation(&mut self) -> bool {
        let open = self.conversation.open.as_mut().filter(|o| !o.hidden);
        open.map(|o| o.hidden = true).is_some()
    }

    /// Puts back what `hide_conversation` took, if it still is open.
    pub(super) fn unhide_conversation(&mut self) {
        if let Some(open) = self.conversation.open.as_mut() {
            open.hidden = false;
        }
    }

    /// Continues a past conversation, or shows it if it is the open one.
    pub(super) fn resume_conversation(
        &mut self,
        past: &Record,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.conversation.open.as_ref();
        if open.is_some_and(|o| o.view.read(cx).id() == Some(&past.id)) {
            return self.show_conversation(window, cx);
        }
        self.start_conversation(&past.agent, Some(past), window, cx);
    }

    /// A new conversation whose first message is `text`.
    pub(super) fn converse(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.start_conversation(AGENT, None, window, cx);
        if let Some(session) = self.conversation_session() {
            session.update(cx, |s, cx| s.suggest(text, cx));
        }
    }

    /// A conversation with `agent`: `past` in the folder it ran in, or a fresh one in
    /// the focused pane's folder. It replaces the open one, and ends its agent.
    fn start_conversation(
        &mut self,
        agent: &str,
        past: Option<&Record>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cwd = match (past, self.focused_box()) {
            (Some(past), _) => past.project.clone(),
            (None, Some(pane)) => self.cwd_of(&pane.terminal),
            (None, None) => self.start_cwd(None),
        };
        let (commands, events) = (self.conversation.spawn)(
            Path::new(&cwd),
            self.review_socket.as_deref(),
            agent,
            past.map(|p| p.id.as_str()),
        );
        let theme = self.theme;
        let view = cx.new(|cx| {
            let mut session = Session::new(theme, agent, &cwd, cx);
            if let Some(past) = past {
                session.resuming(&past.id, &past.title);
            }
            session.connect(commands, events, cx);
            session
        });
        window.focus(&view.read(cx).focus_handle(cx), cx);
        let events = cx.subscribe_in(
            &view,
            window,
            |this, view, ev: &SessionEvent, window, cx| match ev {
                SessionEvent::Close => {
                    this.conversation.open = None;
                    this.focus_pending = true;
                    cx.notify();
                }
                // Another agent is another process: the old conversation ends, a new one starts.
                SessionEvent::SwitchAgent(id) => {
                    this.conversation.open = None;
                    this.start_conversation(id, None, window, cx);
                }
                SessionEvent::Moved => {
                    this.note_conversation(cx);
                    this.read_relay(cx);
                }
                SessionEvent::OpenPlan => {
                    let folder = view.read(cx).folder().into();
                    this.toggle_plan_of(Some(folder), window, cx);
                }
                SessionEvent::OpenReview(file) => {
                    let plan = match file {
                        Some(file) => Plan::at(file),
                        None => Plan::open(view.read(cx).folder()),
                    };
                    this.open_review(plan, window, cx);
                }
                SessionEvent::OpenSettings => this.open_settings(window, cx),
                SessionEvent::OpenRelay => this.open_hub(Page::Relay, window, cx),
                SessionEvent::OpenTerminal(id) => {
                    if let Some(open) = this.conversation.open.as_mut() {
                        open.hidden = true;
                    }
                    this.show_terminal(id, cx);
                }
            },
        );
        self.conversation.open = Some(Open {
            view,
            hidden: false,
            past: past.cloned(),
            _events: events,
        });
        self.feed_conversation(cx);
        self.read_relay(cx);
        cx.notify();
    }

    /// Asks core what relay does on the conversation's folder. A read that fails
    /// leaves the ring as it was.
    pub(super) fn read_relay(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.conversation_session() else {
            return;
        };
        // Only an absolute folder: core refuses a relative `cwd`.
        let folder = Some(view.read(cx).folder().to_string()).filter(|f| f.starts_with('/'));
        let reads = (self.hub_reads.clone())
            .unwrap_or_else(|| reads::real(self.review_socket.clone(), folder));
        let read = cx.background_spawn(async move { reads::relay(&reads) });
        let view = view.downgrade();
        cx.spawn(async move |_, cx| {
            if let Load::Ready(relay) = read.await {
                let state = state(&relay.status);
                let _ = view.update(cx, |s, cx| s.set_relay(state, cx));
            }
        })
        .detach();
    }

    /// Keeps the open conversation in the history, as far as it has gone.
    fn note_conversation(&mut self, cx: &mut Context<Self>) {
        let Some(open) = &self.conversation.open else {
            return;
        };
        let (now, _) = crate::features::history::clock();
        if let Some(record) = open.view.read(cx).record(now) {
            self.history_store
                .edit(|s| s.note(record, open.past.as_ref()));
        }
    }

    /// Tells the open conversation which core terminals the workspace can show.
    pub(super) fn feed_conversation(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.conversation.open.as_ref().map(|o| o.view.clone()) else {
            return;
        };
        let tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        let ids = tabs.flat_map(|t| t.panes.values()).map(|t| t.id.clone());
        let ids = ids.collect();
        let up = matches!(self.ws.link, LinkState::Ready);
        view.update(cx, |session, cx| {
            session.set_openable(ids, cx);
            session.set_offline(!up, cx);
        });
    }

    /// The conversation, shown or hidden; none once closed.
    pub fn conversation_session(&self) -> Option<Entity<Session>> {
        self.conversation.open.as_ref().map(|o| o.view.clone())
    }

    /// The conversation on screen, none while closed or hidden.
    pub(super) fn conversation_view(&self) -> Option<Entity<Session>> {
        let open = self.conversation.open.as_ref().filter(|o| !o.hidden);
        open.map(|o| o.view.clone())
    }
}
