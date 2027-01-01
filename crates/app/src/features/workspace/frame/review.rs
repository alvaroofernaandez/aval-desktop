//! The review view over the pane area (#6): opened on the focused pane's
//! folder, kept current by `review.watch` (or a 2 s look against a core that
//! refuses it) and closed by Esc or the key that opened it.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedSender;
use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};

use super::FrameView;
use crate::features::review::follow::{self, Change, Feed};
use crate::features::review::link::{Link, agents};
use crate::features::review::session::{Loaded, Plan, Session, State, load};
use crate::features::review::view::{ReviewEvent, ReviewView};
use aval_desktop_core::review::Agent;
use aval_desktop_protocol::client::Connection;

/// How often a core with no `review.watch` is asked again.
const POLL: Duration = Duration::from_secs(2);

/// The open review: its view, the connection its reads use, the watch (none
/// when polling) and its owner's id. Reads (open, refresh) go out on the
/// background executor over `fetch`; the view's own connection is for the
/// user's writes.
pub(super) struct Mount {
    pub(super) view: Entity<ReviewView<Link>>,
    id: u64,
    fetch: Arc<Mutex<Link>>,
    /// A refresh is out; a change that comes meanwhile asks for one more.
    busy: bool,
    again: bool,
    _feed: Option<Feed>,
    _close: Subscription,
    /// It took the place of the conversation, which comes back when it closes.
    over_conversation: bool,
}

/// Everything the background half of `review.open` brings back.
struct Opened {
    fetch: Link,
    writer: Link,
    loaded: Loaded,
    agents: Vec<Agent>,
    feed: Option<Feed>,
}

/// Connects, reads the first diff and starts the watch: blocking calls, so
/// only ever on the background executor. `None` when core cannot be reached.
fn connect(socket: &Path, plan: Plan, changes: UnboundedSender<Change>) -> Option<Opened> {
    let open = |what: &str| match Connection::open(socket) {
        Ok(conn) => Some(Link::new(conn)),
        Err(err) => {
            tracing::warn!("review not opened ({what}): {err}");
            None
        }
    };
    let mut fetch = open("reads")?;
    let cwd = plan.cwd.clone();
    let loaded = load(&mut fetch, plan);
    let agents = agents(&mut fetch).unwrap_or_default();
    let feed = follow::watch(socket, &cwd, move |change| {
        let _ = changes.unbounded_send(change);
    });
    let writer = open("writes")?;
    Some(Opened {
        fetch,
        writer,
        loaded,
        agents,
        feed,
    })
}

impl FrameView {
    /// `review.open`: opens the review of the focused pane's folder, or closes it
    /// (or gives up opening it).
    pub(super) fn toggle_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review.is_some() {
            self.close_review(cx);
            return;
        }
        if self.review_opening.take().is_some() {
            return;
        }
        let Some(pane) = self.focused_box() else {
            tracing::info!("review.open: no pane focused");
            return;
        };
        let plan = Plan::open(&self.cwd_of(&pane.terminal));
        self.open_review(plan, window, cx);
    }

    /// Opens the review `plan` asks for, in the place of any other.
    pub(super) fn open_review(&mut self, plan: Plan, window: &mut Window, cx: &mut Context<Self>) {
        let Some(socket) = self.review_socket.clone() else {
            tracing::info!("review.open: no core wired");
            return;
        };
        self.review_gen += 1;
        let id = self.review_gen;
        self.review_opening = Some(id);
        let (tx, mut changes) = futures::channel::mpsc::unbounded();
        let task = {
            let plan = plan.clone();
            cx.background_spawn(async move { connect(&socket, plan, tx) })
        };
        cx.spawn_in(window, async move |this, cx| {
            let opened = task.await;
            let shown = this.update_in(cx, |frame, window, cx| {
                frame.review_opened(id, plan.cwd, opened, window, cx)
            });
            if !shown.unwrap_or(false) {
                return;
            }
            while let Some(change) = changes.next().await {
                if this
                    .update(cx, |frame, cx| frame.review_changed(id, change, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }

    /// The background half is done: shows the view, unless it was given up.
    /// Dropping an unused `Opened` drops its watch, which tells core to stop it.
    fn review_opened(
        &mut self,
        id: u64,
        cwd: String,
        opened: Option<Opened>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.review_opening != Some(id) {
            return false;
        }
        self.review_opening = None;
        let Some(opened) = opened else {
            return false;
        };
        let mut session = Session::new(opened.writer, cwd);
        session.apply(opened.loaded);
        session.set_agents(opened.agents);
        session.set_watching(opened.feed.is_some());
        let polling = opened.feed.is_none();
        let theme = self.theme;
        let view = cx.new(|cx| ReviewView::new(session, theme, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        let close = cx.subscribe(&view, |this, _, ReviewEvent::Close, cx| {
            this.close_review(cx)
        });
        let over_conversation = self.hide_conversation();
        self.review = Some(Mount {
            view,
            id,
            fetch: Arc::new(Mutex::new(opened.fetch)),
            busy: false,
            again: false,
            _feed: opened.feed,
            _close: close,
            over_conversation,
        });
        if polling {
            self.poll_review(id, cx);
        }
        cx.notify();
        true
    }

    /// Drops the view; dropping the watch tells core to stop it.
    fn close_review(&mut self, cx: &mut Context<Self>) {
        if self.review.take().is_some_and(|m| m.over_conversation) {
            self.unhide_conversation();
        }
        self.focus_pending = true;
        cx.notify();
    }

    fn review_changed(&mut self, id: u64, change: Change, cx: &mut Context<Self>) {
        let Some(mount) = self.review.as_ref().filter(|m| m.id == id) else {
            return;
        };
        match change {
            Change::Diff(root) => {
                if mount.view.read(cx).session().is_ours(&root) {
                    self.refresh_review(id, cx);
                }
            }
            Change::Ended => {
                mount.view.update(cx, |view, cx| {
                    view.session_mut().set_watching(false);
                    cx.notify();
                });
                self.poll_review(id, cx);
            }
        }
    }

    /// Reads the diff again on the background executor and puts it in the
    /// view; one read at a time, a change that comes meanwhile asks for one more.
    fn refresh_review(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(mount) = self.review.as_mut().filter(|m| m.id == id) else {
            return;
        };
        if mount.busy {
            mount.again = true;
            return;
        }
        mount.busy = true;
        let plan = mount.view.read(cx).session().refresh_plan();
        let fetch = mount.fetch.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    let mut link = fetch.lock().unwrap_or_else(|e| e.into_inner());
                    load(&mut *link, plan)
                })
                .await;
            let _ = this.update(cx, |frame, cx| frame.review_loaded(id, loaded, cx));
        })
        .detach();
    }

    fn review_loaded(&mut self, id: u64, loaded: Loaded, cx: &mut Context<Self>) {
        let Some(mount) = self.review.as_mut().filter(|m| m.id == id) else {
            return;
        };
        mount.busy = false;
        mount.view.update(cx, |view, cx| {
            view.session_mut().apply(loaded);
            cx.notify();
        });
        if std::mem::take(&mut mount.again) {
            self.refresh_review(id, cx);
        }
    }

    /// Looks again every `POLL` for as long as review `id` is open and unwatched.
    fn poll_review(&mut self, id: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                let open = this.update(cx, |frame, cx| {
                    let Some(mount) = frame.review.as_ref().filter(|m| m.id == id) else {
                        return false;
                    };
                    if mount.view.read(cx).session().polls() {
                        frame.refresh_review(id, cx);
                    }
                    true
                });
                if !open.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// What the open review shows: its state and the files it lists.
    pub fn review_state(&self, cx: &gpui::App) -> Option<(State, usize)> {
        let view = self.review.as_ref()?.view.read(cx);
        Some((view.session().state(), view.session().files().len()))
    }
}
