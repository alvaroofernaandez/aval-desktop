//! The conversation over the pane area (#39): opened on the focused pane's folder,
//! it starts `aval acp` through the driver. Closing drops the `Session`, which drops
//! the driver's sender and with it the child.

use std::path::Path;
use std::sync::mpsc::Sender;

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};

use aval_desktop_core::i18n::t;

use super::FrameView;
use crate::features::conversation::driver::{self, Command, Event};
use crate::features::conversation::session::{Session, SessionEvent};
use crate::features::hub::reads::aval_path;

/// The agent the conversation talks to: its command.
const AGENT: &str = "claude";

/// Starts the driver for a folder, with core's socket for the agent's terminals.
pub type Spawn =
    Box<dyn FnMut(&Path, Option<&Path>) -> (Sender<Command>, UnboundedReceiver<Event>)>;

pub(super) struct Wiring {
    spawn: Spawn,
    open: Option<Open>,
}

struct Open {
    view: Entity<Session>,
    _events: Subscription,
}

impl Default for Wiring {
    fn default() -> Self {
        Wiring {
            spawn: Box::new(|cwd, socket| match aval_path() {
                Ok(aval) => driver::spawn(&aval, AGENT, cwd, socket),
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
        self.conversation.open.is_some()
    }

    /// `conversation.open`: a new conversation in the focused pane's folder, or closes it.
    pub(super) fn toggle_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.conversation.open.take().is_some() {
            self.focus_pending = true;
            cx.notify();
            return;
        }
        let cwd = match self.focused_box() {
            Some(pane) => self.cwd_of(&pane.terminal),
            None => self.start_cwd(None),
        };
        let (commands, events) =
            (self.conversation.spawn)(Path::new(&cwd), self.review_socket.as_deref());
        let theme = self.theme;
        let view = cx.new(|cx| {
            let mut session = Session::new(theme, &t("conversation.agent.claude"), &cwd, cx);
            session.connect(commands, events, cx);
            session
        });
        window.focus(&view.read(cx).focus_handle(cx), cx);
        let events = cx.subscribe(&view, |this, _, ev: &SessionEvent, cx| match ev {
            SessionEvent::Close => {
                this.conversation.open = None;
                this.focus_pending = true;
                cx.notify();
            }
            SessionEvent::OpenTerminal(id) => {
                this.conversation.open = None;
                this.show_terminal(id, cx);
            }
        });
        self.conversation.open = Some(Open {
            view,
            _events: events,
        });
        self.feed_conversation(cx);
        cx.notify();
    }

    /// Tells the open conversation which core terminals the workspace can show.
    pub(super) fn feed_conversation(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.conversation_view() else {
            return;
        };
        let tabs = self.ws.tree.workspaces.iter().flat_map(|w| &w.tabs);
        let ids = tabs.flat_map(|t| t.panes.values()).map(|t| t.id.clone());
        let ids = ids.collect();
        view.update(cx, |session, cx| session.set_openable(ids, cx));
    }

    /// The open conversation, none while closed.
    pub(super) fn conversation_view(&self) -> Option<Entity<Session>> {
        self.conversation.open.as_ref().map(|o| o.view.clone())
    }
}
