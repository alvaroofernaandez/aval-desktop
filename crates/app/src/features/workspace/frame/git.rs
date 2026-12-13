//! The git panel over the right column (#19): opened on the focused pane's
//! folder and read again on `diff.changed` (core's `review.watch`), when the
//! window gains the focus and after the panel's own actions; never on a timer.

use aval_desktop_core::git::{Commit, Phase, Side};
use aval_desktop_core::i18n::t;
use futures::StreamExt;
use gpui::{
    AppContext, ClipboardItem, Context, Entity, Focusable, Hsla, IntoElement, Subscription, Window,
    div, prelude::*,
};

use super::FrameView;
use crate::features::git::card::{CardEvent, CardView};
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
    /// The commit card over the window, and what it listens to.
    card: Option<(Entity<CardView>, Subscription)>,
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
        let close = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &GitEvent, window, cx| match ev {
                GitEvent::Close => {
                    this.git = None;
                    this.focus_pending = true;
                    cx.notify();
                }
                GitEvent::Toggle(side, path) => this.git_toggle(*side, path.clone(), cx),
                GitEvent::Review(message) => this.git_review(message.clone(), window, cx),
                GitEvent::Switch(name) => this.git_switch(name.clone(), cx),
            },
        );
        self.git_gen += 1;
        let id = self.git_gen;
        self.git = Some(Mount {
            view,
            id,
            feed: None,
            busy: false,
            again: false,
            card: None,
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

    /// `git switch`; a refusal shows git's message and the lists stay as git
    /// has them.
    fn git_switch(&mut self, name: String, cx: &mut Context<Self>) {
        let (Some(pane), Some(mount)) = (self.focused_box(), self.git.as_ref()) else {
            return;
        };
        let (cwd, id) = (self.cwd_of(&pane.terminal), mount.id);
        cx.spawn(async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { runner::switch(&cwd, &name) })
                .await;
            let _ = this.update(cx, |frame, cx| {
                let Some(mount) = frame.git.as_ref().filter(|m| m.id == id) else {
                    return;
                };
                mount.view.update(cx, |view, cx| {
                    view.notice = done
                        .err()
                        .map(|why| format!("{}: {why}", t("git.switch.failed")));
                    cx.notify();
                });
                frame.refresh_git(cx);
            });
        })
        .detach();
    }

    /// "Revisar commit": reads what would go in, then shows the preview.
    fn git_review(&mut self, message: String, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(pane), Some(mount)) = (self.focused_box(), self.git.as_ref()) else {
            return;
        };
        let (cwd, id, view) = (self.cwd_of(&pane.terminal), mount.id, mount.view.clone());
        let Load::Ready(snap) = view.read(cx).load.clone() else {
            return;
        };
        let branch = snap.status.branch.clone().unwrap_or_default();
        let left_out = snap.sections.unstaged.len();
        cx.spawn_in(window, async move |this, cx| {
            let totals = cx
                .background_executor()
                .spawn(async move { runner::preview(&cwd) })
                .await;
            let _ = this.update_in(cx, |frame, window, cx| match totals {
                Ok(totals) => {
                    let commit = Commit::preview(&message, &branch, totals, left_out);
                    frame.git_show_card(id, commit, window, cx);
                }
                Err(message) => {
                    if let Some(mount) = frame.git.as_ref().filter(|m| m.id == id) {
                        mount.view.update(cx, |view, cx| {
                            view.notice = Some(message);
                            cx.notify();
                        });
                    }
                }
            });
        })
        .detach();
    }

    fn git_show_card(
        &mut self,
        id: u64,
        commit: Commit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let theme = self.theme;
        let Some(mount) = self.git.as_mut().filter(|m| m.id == id) else {
            return;
        };
        let card = cx.new(|_| CardView { commit, theme });
        let sub = cx.subscribe_in(
            &card,
            window,
            |this, _, ev: &CardEvent, window, cx| match ev {
                CardEvent::Cancel | CardEvent::Close => this.git_close_card(window, cx),
                CardEvent::Run => this.git_run(window, cx),
                CardEvent::Copy(text) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                }
            },
        );
        mount.card = Some((card, sub));
        cx.notify();
    }

    fn git_close_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(mount) = self.git.as_mut() {
            mount.card = None;
            window.focus(&mount.view.read(cx).focus_handle(cx), cx);
        }
        cx.notify();
    }

    /// Enter on the preview: runs the commit; the card follows it to the end.
    fn git_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(pane), Some(mount)) = (self.focused_box(), self.git.as_ref()) else {
            return;
        };
        let Some(card) = mount.card.as_ref().map(|(card, _)| card.clone()) else {
            return;
        };
        let started = card.update(cx, |card, cx| {
            cx.notify();
            card.commit.start()
        });
        if !started {
            return;
        }
        let (cwd, id) = (self.cwd_of(&pane.terminal), mount.id);
        let message = card.read(cx).commit.message.clone();
        cx.spawn_in(window, async move |this, cx| {
            let done = cx
                .background_executor()
                .spawn(async move { runner::commit(&cwd, &message) })
                .await;
            let _ = this.update(cx, |frame, cx| {
                let ok = done.is_ok();
                card.update(cx, |card, cx| {
                    card.commit.finish(done);
                    cx.notify();
                });
                if let Some(mount) = frame.git.as_ref().filter(|m| m.id == id) {
                    mount.view.update(cx, |view, cx| {
                        if ok {
                            view.message.clear();
                        }
                        cx.notify();
                    });
                }
                frame.refresh_git(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Keys while the card is up: Enter decides, Esc cancels, hides or closes;
    /// the rest are the card's. True when the key was used.
    pub(super) fn git_card_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let card = self.git.as_ref().and_then(|m| m.card.as_ref());
        let Some(card) = card.map(|(card, _)| card.clone()) else {
            return false;
        };
        let commit = card.read(cx).commit.clone();
        if commit.hidden {
            return false;
        }
        match (key, &commit.phase) {
            ("enter", Phase::Preview) => self.git_run(window, cx),
            ("escape", Phase::Preview)
            | ("enter" | "escape", Phase::Done(_) | Phase::Failed(_)) => {
                self.git_close_card(window, cx)
            }
            ("escape", Phase::Run) => card.update(cx, |card, cx| {
                card.commit.hide();
                cx.notify();
            }),
            _ => {}
        }
        true
    }

    /// The card over a scrim, unless Esc hid it or there is none.
    pub(super) fn git_card_overlay(&self, scrim: Hsla, cx: &gpui::App) -> Option<impl IntoElement> {
        let (card, _) = self.git.as_ref()?.card.as_ref()?;
        (!card.read(cx).commit.hidden).then(|| {
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(scrim)
                .child(card.clone())
        })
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

    /// The commit card's state, for the tests.
    pub fn git_commit(&self, cx: &gpui::App) -> Option<Commit> {
        let (card, _) = self.git.as_ref()?.card.as_ref()?;
        Some(card.read(cx).commit.clone())
    }

    /// Git's message of the last write that failed, for the tests.
    pub fn git_notice(&self, cx: &gpui::App) -> Option<String> {
        self.git.as_ref()?.view.read(cx).notice.clone()
    }

    /// Types `text` in the commit message field, for the tests.
    pub fn git_type(&self, text: &str, cx: &mut Context<Self>) {
        if let Some(mount) = &self.git {
            mount.view.update(cx, |view, cx| {
                view.message = text.to_string();
                cx.notify();
            });
        }
    }

    /// What the open panel shows, for the tests.
    pub fn git_load(&self, cx: &gpui::App) -> Option<Load> {
        Some(self.git.as_ref()?.view.read(cx).load.clone())
    }
}
