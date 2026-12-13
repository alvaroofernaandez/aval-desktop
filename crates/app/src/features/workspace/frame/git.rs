//! The git panel over the right column (#19): opened on the focused pane's
//! folder and read again on `diff.changed` (core's `review.watch`), when the
//! window gains the focus and after the panel's own actions; never on a timer.

use aval_desktop_core::git::Side;
use futures::StreamExt;
use gpui::{AppContext, Context, Entity, Focusable, Subscription, Window};

use super::FrameView;
use crate::features::git::runner::{self, Snapshot};
use crate::features::git::view::{GitEvent, GitView, Load};
use crate::features::review::follow::{self, Change, Feed};

/// The open panel: its view, the watch (none while it connects or when core
/// refuses it) and whether a read is out.
pub(super) struct Mount {
    pub(super) view: Entity<GitView>,
    id: u64,
    feed: Option<Feed>,
    /// A read is out; a change that comes meanwhile asks for one more.
    busy: bool,
    again: bool,
    _close: Subscription,
}

impl FrameView {
    /// `git.open`: shows the panel on the right, or closes it.
    pub(super) fn toggle_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.git.take().is_some() {
            cx.notify();
            return;
        }
        let theme = self.theme;
        let view = cx.new(|cx| GitView::new(theme, cx));
        window.focus(&view.read(cx).focus_handle(cx), cx);
        let close = cx.subscribe_in(&view, window, |this, _, ev: &GitEvent, _, cx| match ev {
            GitEvent::Close => {
                this.git = None;
                this.focus_pending = true;
                cx.notify();
            }
            GitEvent::Toggle(side, path) => this.git_toggle(*side, path.clone(), cx),
            // The commit card is mounted by the next change.
            GitEvent::Review(_) => {}
        });
        self.git_gen += 1;
        let id = self.git_gen;
        self.git = Some(Mount {
            view,
            id,
            feed: None,
            busy: false,
            again: false,
            _close: close,
        });
        self.watch_git(id, window, cx);
        self.refresh_git(cx);
        cx.notify();
    }

    /// Starts `review.watch` on the background executor; each `diff.changed`
    /// reads again. No core, or a core that refuses, leaves focus and actions.
    fn watch_git(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(socket), Some(pane)) = (self.review_socket.clone(), self.focused_box()) else {
            return;
        };
        let cwd = self.cwd_of(&pane.terminal);
        let (tx, mut changes) = futures::channel::mpsc::unbounded();
        let task = cx.background_spawn(async move {
            follow::watch(&socket, &cwd, move |change| {
                let _ = tx.unbounded_send(change);
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let feed = task.await;
            let kept = this.update(cx, |frame, _| {
                match frame.git.as_mut().filter(|m| m.id == id) {
                    Some(mount) => {
                        mount.feed = feed;
                        true
                    }
                    None => false,
                }
            });
            if !kept.unwrap_or(false) {
                return;
            }
            while let Some(change) = changes.next().await {
                let live = this.update(cx, |frame, cx| {
                    let open = frame.git.as_ref().is_some_and(|m| m.id == id);
                    if open && matches!(change, Change::Diff(_)) {
                        frame.refresh_git(cx);
                    }
                    open
                });
                if !live.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Reads git again on the background executor; one read at a time, a
    /// request that comes meanwhile asks for one more.
    pub(super) fn refresh_git(&mut self, cx: &mut Context<Self>) {
        let Some(pane) = self.focused_box() else {
            return;
        };
        let cwd = self.cwd_of(&pane.terminal);
        let Some(mount) = self.git.as_mut() else {
            return;
        };
        if mount.busy {
            mount.again = true;
            return;
        }
        mount.busy = true;
        let id = mount.id;
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move { runner::read(&cwd) })
                .await;
            let _ = this.update(cx, |frame, cx| frame.git_read(id, read, cx));
        })
        .detach();
    }

    /// Stages or unstages `path`, then reads again; a failure shows git's
    /// message and the lists are read from git all the same.
    fn git_toggle(&mut self, side: Side, path: String, cx: &mut Context<Self>) {
        let (Some(pane), Some(mount)) = (self.focused_box(), self.git.as_ref()) else {
            return;
        };
        let (cwd, id) = (self.cwd_of(&pane.terminal), mount.id);
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    match side {
                        Side::Unstaged => runner::stage(&cwd, &path),
                        Side::Staged => runner::unstage(&cwd, &path),
                    }
                })
                .await;
            let _ = this.update(cx, |frame, cx| {
                let Some(mount) = frame.git.as_ref().filter(|m| m.id == id) else {
                    return;
                };
                mount.view.update(cx, |view, cx| {
                    view.notice = done.err();
                    cx.notify();
                });
                frame.refresh_git(cx);
            });
        })
        .detach();
    }

    fn git_read(&mut self, id: u64, read: Result<Snapshot, String>, cx: &mut Context<Self>) {
        let Some(mount) = self.git.as_mut().filter(|m| m.id == id) else {
            return;
        };
        mount.busy = false;
        let load = match read {
            Ok(snapshot) => Load::Ready(snapshot),
            Err(message) => Load::Failed(message),
        };
        mount.view.update(cx, |view, cx| {
            view.load = load;
            cx.notify();
        });
        if std::mem::take(&mut mount.again) {
            self.refresh_git(cx);
        }
    }

    /// What the open panel shows, for the tests.
    pub fn git_load(&self, cx: &gpui::App) -> Option<Load> {
        Some(self.git.as_ref()?.view.read(cx).load.clone())
    }
}
