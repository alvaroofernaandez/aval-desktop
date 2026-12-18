//! The bell in the window (#10): the notices the roster raises, the menu that
//! lists them, the toasts, and the list kept in `state.json`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use aval_desktop_core::agents::{Entry, State};
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::inbox::{Inbox, Kind, Raised, Seen, Toast, ToastAction, ToastIcon};
use aval_desktop_core::settings::Notifications;
use gpui::{AppContext, Context, Entity, Focusable, Subscription, WeakEntity, Window};

use super::{FrameView, wall_now};
use crate::features::inbox::menu::{self, MenuEvent, MenuPanel};
use crate::features::inbox::toast;
use crate::features::workspace::titlebar::TitleBarView;
use aval_desktop_protocol::link::LinkState;

/// A change is written this long after the last one.
const SAVE_AFTER: Duration = Duration::from_secs(2);

/// What the window adds to the inbox model: where it is saved, the two
/// `notifications.*` settings, and the menu while it is open.
pub(super) struct Wiring {
    path: Option<PathBuf>,
    pub(super) settings: Notifications,
    menu: Option<WeakEntity<MenuPanel>>,
    /// Counts changes, so only the last one of a burst writes.
    saves: u64,
    /// The same for the toast timer.
    wakes: u64,
    /// Toast time is milliseconds from here.
    epoch: Instant,
    quit: Option<Subscription>,
}

impl Default for Wiring {
    fn default() -> Self {
        Wiring {
            path: None,
            settings: Notifications {
                toast_on_done: true,
                unread_badge: true,
            },
            menu: None,
            saves: 0,
            wakes: 0,
            epoch: Instant::now(),
            quit: None,
        }
    }
}

impl FrameView {
    /// Keeps the inbox in the `state.json` at `path`, and reads it now.
    pub fn with_state(mut self, path: PathBuf) -> Self {
        self.inbox = crate::features::settings::store::load_state(&path).inbox;
        self.keep_chrome_in(&path);
        self.notices.path = Some(path);
        self
    }

    pub fn with_notifications(mut self, settings: Notifications) -> Self {
        self.notices.settings = settings;
        self
    }

    pub fn inbox(&self) -> &Inbox {
        &self.inbox
    }

    pub fn toasts(&self) -> &[Toast] {
        self.toasts.items()
    }

    pub fn titlebar_entity(&self) -> Option<Entity<TitleBarView>> {
        self.titlebar.clone()
    }

    /// The bell's badge: the unread count, unless the setting hides it.
    pub(super) fn bell(&self) -> u32 {
        self.inbox.badge(self.notices.settings.unread_badge)
    }

    /// The roster, as the watch reads it, raises the notices; a finished
    /// agent also raises a toast.
    pub(super) fn feed_inbox(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.ws.link, LinkState::Ready) {
            return;
        }
        let seen: Vec<Seen> = self
            .ws
            .agents
            .entries()
            .iter()
            .map(|e| self.seen(e))
            .collect();
        let raised = self.watch.observe(&mut self.inbox, &seen, wall_now());
        for r in raised.iter().filter(|r| r.kind == Kind::Done) {
            if self.notices.settings.toast_on_done {
                self.toast_done(r, cx);
            }
        }
        self.changed(cx);
        self.water_check(cx);
    }

    pub(super) fn seen(&self, e: &Entry) -> Seen {
        let place = self
            .tab_of(&e.terminal)
            .map_or_else(|| e.terminal.clone(), |(_, name, _)| name.to_string());
        let detail = (e.state == State::Blocked)
            .then(|| e.prompt.as_ref().and_then(|p| p.msg.clone()))
            .flatten();
        Seen {
            terminal: e.terminal.clone(),
            state: e.state,
            since: e.since,
            place,
            detail,
        }
    }

    fn toast_done(&mut self, r: &Raised, cx: &mut Context<Self>) {
        let mut toast = Toast::new(
            ToastIcon::Done,
            t_with("inbox.toast.done", &[("place", &r.place)]),
        );
        toast.action = Some(ToastAction {
            label: t("inbox.toast.review"),
            terminal: r.terminal.clone(),
        });
        self.push_toast(toast, cx);
    }

    pub(super) fn toast_handlers(&self) -> toast::Handlers<FrameView> {
        toast::Handlers {
            hover: FrameView::hover_toast,
            close: FrameView::close_toast,
            act: FrameView::act_toast,
        }
    }

    /// The pointer entered or left a toast: its timer stops or runs on.
    pub fn hover_toast(&mut self, id: u64, on: bool, cx: &mut Context<Self>) {
        let now = self.toast_clock(cx);
        self.toasts.hover(id, on, now);
        self.arm_toasts(cx);
    }

    pub fn close_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.dismiss(id);
        self.water_sync(cx);
        self.arm_toasts(cx);
        cx.notify();
    }

    /// The toast's action: shows the pane of its terminal and closes it.
    pub fn act_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.water_snooze(id, cx) {
            return;
        }
        let terminal = self
            .toasts
            .items()
            .iter()
            .find(|t| t.id == id)
            .and_then(|t| t.action.as_ref().map(|a| a.terminal.clone()));
        self.close_toast(id, cx);
        if let Some(terminal) = terminal {
            self.show_terminal(&terminal, cx);
        }
    }

    /// Wakes when the next toast is due and drops what is over. A newer call
    /// replaces the wake of an older one.
    fn arm_toasts(&mut self, cx: &mut Context<Self>) {
        self.notices.wakes += 1;
        let generation = self.notices.wakes;
        let Some(due) = self.toasts.next_due() else {
            return;
        };
        let wait = due.saturating_sub(self.toast_clock(cx));
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(wait))
                .await;
            this.update(cx, |this, cx| {
                if this.notices.wakes != generation {
                    return;
                }
                let now = this.toast_clock(cx);
                this.toasts.tick(now);
                this.water_sync(cx);
                this.arm_toasts(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn push_toast(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let now = self.toast_clock(cx);
        self.toasts.push(toast, now);
        self.arm_toasts(cx);
        cx.notify();
    }

    pub(super) fn toast_clock(&self, cx: &Context<Self>) -> u64 {
        let since = cx.background_executor().now();
        since
            .saturating_duration_since(self.notices.epoch)
            .as_millis() as u64
    }

    /// The list changed: the bell follows and the file is written soon.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.refresh_menu(cx);
        self.watch_quit(cx);
        let Some(path) = self.notices.path.clone() else {
            return;
        };
        self.notices.saves += 1;
        let generation = self.notices.saves;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER).await;
            let inbox = this.update(cx, |this, _| {
                (this.notices.saves == generation).then(|| this.inbox.clone())
            });
            if let Ok(Some(inbox)) = inbox {
                cx.background_executor()
                    .spawn(async move {
                        if let Err(err) =
                            crate::features::settings::store::save_inbox(&path, &inbox)
                        {
                            tracing::warn!("state.json not written: {err}");
                        }
                    })
                    .await;
            }
        })
        .detach();
    }

    /// The last write waits for nothing: quitting saves the list at once.
    fn watch_quit(&mut self, cx: &mut Context<Self>) {
        if self.notices.quit.is_some() || self.notices.path.is_none() {
            return;
        }
        self.notices.quit = Some(cx.on_app_quit(|this, cx| {
            let path = this.notices.path.clone();
            let inbox = this.inbox.clone();
            cx.background_executor().spawn(async move {
                if let Some(path) = path {
                    let _ = crate::features::settings::store::save_inbox(&path, &inbox);
                }
            })
        }));
    }

    fn refresh_menu(&mut self, cx: &mut Context<Self>) {
        let view = self.inbox.view(wall_now());
        if let Some(menu) = self.notices.menu.as_ref().and_then(WeakEntity::upgrade) {
            menu.update(cx, |m, cx| m.set_view(view, cx));
        }
    }

    pub fn mark_all_read(&mut self, cx: &mut Context<Self>) {
        self.inbox.mark_all_read();
        self.changed(cx);
        self.rebuild(cx);
    }

    /// Opens the bell's menu under the title bar.
    pub(super) fn show_inbox(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (view, theme) = (self.inbox.view(wall_now()), self.theme);
        let panel = cx.new(|cx| MenuPanel::new(view, theme, cx));
        let focus = panel.read(cx).focus_handle(cx);
        cx.subscribe_in(&panel, window, |this, _, ev: &MenuEvent, window, cx| {
            match ev {
                MenuEvent::Open(id) => {
                    this.host.close(window, cx);
                    this.open_notice(*id, cx);
                }
                MenuEvent::MarkAll => this.mark_all_read(cx),
                MenuEvent::Dismissed => this.host.close(window, cx),
            }
            cx.notify();
        })
        .detach();
        self.notices.menu = Some(panel.downgrade());
        let opener = window.focused(cx).unwrap_or_else(|| self.opener_focus(cx));
        self.host.open_anchored(
            panel.into(),
            menu::WIDTH,
            (menu::ANCHOR_TOP, menu::ANCHOR_RIGHT),
            &focus,
            opener,
            window,
            cx,
        );
    }

    /// Marks the notice read and shows the pane of its terminal; a terminal
    /// that no longer exists says so in a toast.
    pub(super) fn open_notice(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(notice) = self.inbox.open(id) else {
            return;
        };
        self.changed(cx);
        if matches!(notice.kind, Kind::Connected) {
            self.rebuild(cx);
            return;
        }
        self.show_terminal(&notice.terminal, cx);
    }

    /// Picks the tab and the pane of `terminal`; one that no longer exists
    /// says so in a toast.
    pub(super) fn show_terminal(&mut self, terminal: &str, cx: &mut Context<Self>) {
        let found = self
            .tab_of(terminal)
            .map(|(tab, _, pane)| (tab.to_string(), pane.to_string()));
        match found {
            Some((tab, pane)) => {
                self.selection.pick_tab(&tab);
                self.selection.pick_pane(&pane);
                self.focus_pending = true;
            }
            None => {
                let toast = Toast::new(ToastIcon::Info, t("inbox.toast.gone"));
                self.push_toast(toast, cx);
            }
        }
        self.rebuild(cx);
    }
}
