//! The review view over the pane area (#6): opened on the focused pane's
//! folder, kept current by `review.watch` (or a 2 s look against a core that
//! refuses it) and closed by Esc or the key that opened it.

use std::time::Duration;

use futures::StreamExt;
use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};

use super::FrameView;
use crate::features::review::follow::{self, Change, Feed};
use crate::features::review::link::{Link, agents};
use crate::features::review::session::{Session, State};
use crate::features::review::view::{ReviewEvent, ReviewView};
use aval_desktop_protocol::client::Connection;

/// How often a core with no `review.watch` is asked again.
const POLL: Duration = Duration::from_secs(2);

/// The open review: its view, the watch (none when polling) and its owner's id.
pub(super) struct Mount {
    pub(super) view: Entity<ReviewView<Link>>,
    id: u64,
    _feed: Option<Feed>,
    _close: Subscription,
}

impl FrameView {
    /// `review.open`: opens the review of the focused pane's folder, or closes it.
    pub(super) fn toggle_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review.is_some() {
            self.close_review(cx);
            return;
        }
        let (Some(socket), Some(pane)) = (self.review_socket.clone(), self.focused_box()) else {
            tracing::info!("review.open: no core wired or no pane focused");
            return;
        };
        let cwd = self.cwd_of(&pane.terminal);
        let conn = match Connection::open(&socket) {
            Ok(conn) => conn,
            Err(err) => {
                tracing::warn!("review not opened: {err}");
                return;
            }
        };
        let mut session = Session::new(Link::new(conn), cwd.clone());
        session.open();
        if let Ok(found) = agents(session.core_mut()) {
            session.set_agents(found);
        }
        self.review_gen += 1;
        let id = self.review_gen;
        let (tx, mut changes) = futures::channel::mpsc::unbounded();
        let feed = follow::watch(&socket, &cwd, move |change| {
            let _ = tx.unbounded_send(change);
        });
        session.set_watching(feed.is_some());
        let polling = feed.is_none();
        let theme = self.theme;
        let view = cx.new(|cx| ReviewView::new(session, theme, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        let close = cx.subscribe(&view, |this, _, ReviewEvent::Close, cx| {
            this.close_review(cx)
        });
        self.review = Some(Mount {
            view,
            id,
            _feed: feed,
            _close: close,
        });
        cx.spawn(async move |this, cx| {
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
        if polling {
            self.poll_review(id, cx);
        }
        cx.notify();
    }

    /// Drops the view; dropping the watch tells core to stop it.
    fn close_review(&mut self, cx: &mut Context<Self>) {
        self.review = None;
        self.focus_pending = true;
        cx.notify();
    }

    fn review_changed(&mut self, id: u64, change: Change, cx: &mut Context<Self>) {
        let Some(mount) = self.review.as_ref().filter(|m| m.id == id) else {
            return;
        };
        let polling = change == Change::Ended;
        mount.view.update(cx, |view, cx| {
            match &change {
                Change::Diff(root) => view.session_mut().changed(root),
                Change::Ended => view.session_mut().set_watching(false),
            }
            cx.notify();
        });
        if polling {
            self.poll_review(id, cx);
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
                    mount.view.update(cx, |view, cx| {
                        view.session_mut().tick();
                        cx.notify();
                    });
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
