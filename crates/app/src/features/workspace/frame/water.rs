//! The water reminder in the window (#26): arms one timer for the due time,
//! asks the schedule what to do, plays the card and leaves the toast. A
//! blocked agent holds it; the roster's next change lets it go.

use std::time::Duration;

use aval_desktop_core::agents::State;
use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::inbox::{Toast, ToastAction, ToastIcon};
use aval_desktop_core::settings;
use aval_desktop_core::water::{Event, in_quiet_hours, parse_hhmm};
use aval_desktop_protocol::notify::{notify_path, read_dnd};
use gpui::{AnyElement, App, Context, IntoElement};

use super::FrameView;
use crate::features::water::{drops, show_duration, view};
use crate::theme::motion::Prefs;

impl FrameView {
    /// The `water.*` settings at start, and the quiet hours of `notify.toml`.
    pub fn with_water(mut self, settings: settings::Water) -> Self {
        self.water.sched.set_interval(settings.interval_min.get());
        self.water.settings = settings;
        let dnd = notify_path(|k| std::env::var(k).ok())
            .and_then(|p| read_dnd(&p))
            .and_then(|d| Some((parse_hhmm(&d.start)?, parse_hhmm(&d.end)?)));
        self.water.dnd = dnd;
        self
    }

    pub fn with_quiet_hours(mut self, dnd: Option<(u16, u16)>, now: fn() -> u16) -> Self {
        self.set_quiet_hours(dnd, now);
        self
    }

    /// `now` says the minutes since local midnight; tests replace it.
    pub fn set_quiet_hours(&mut self, dnd: Option<(u16, u16)>, now: fn() -> u16) {
        self.water.dnd = dnd;
        self.water.local_minutes = now;
    }

    /// A change in Settings: switching on counts from now, a new interval
    /// from the last close.
    pub fn set_water(&mut self, settings: settings::Water, cx: &mut Context<Self>) {
        if settings == self.water.settings {
            return;
        }
        let was = self.water.settings.enabled;
        self.water.settings = settings;
        let now = self.water_now(cx);
        self.water
            .sched
            .set_interval(self.water.settings.interval_min.get());
        if self.water.settings.enabled && !was {
            self.water.sched.close(now);
        }
        self.water_arm(cx);
        cx.notify();
    }

    /// "Verlo ahora": one show; the schedule stays as it is.
    pub fn show_water_now(&mut self, cx: &mut Context<Self>) {
        if self.water.card.is_none() && self.water.toast.is_none() {
            self.water_play(true, cx);
        }
    }

    pub fn water_card(&self) -> Option<bool> {
        self.water.card
    }

    pub fn water_held(&self) -> bool {
        self.water.settings.enabled && self.water.sched.is_held()
    }

    pub fn water_due_at(&self) -> u64 {
        self.water.sched.due_at()
    }

    /// How many drops fall halfway through a show, as drawn now.
    pub fn water_drop_count(&self, cx: &App) -> usize {
        drops::at(Prefs::get(cx).reduce, 0.5).len()
    }

    /// Milliseconds since the first call, which is the app start for the schedule.
    fn water_now(&mut self, cx: &Context<Self>) -> u64 {
        let now = cx.background_executor().now();
        let origin = *self.water.origin.get_or_insert(now);
        now.saturating_duration_since(origin).as_millis() as u64
    }

    /// One timer for the due time; a held or shown reminder needs none.
    fn water_arm(&mut self, cx: &mut Context<Self>) {
        self.water.epoch += 1;
        let epoch = self.water.epoch;
        let sched = &self.water.sched;
        if !self.water.settings.enabled || sched.is_held() || sched.is_showing() {
            return;
        }
        let wait = sched.due_at().saturating_sub(self.water_now(cx));
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(wait))
                .await;
            this.update(cx, |this, cx| {
                if this.water.epoch == epoch {
                    this.water_check(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Asks the schedule what to do now: at the timer, and when the roster changes.
    pub(super) fn water_check(&mut self, cx: &mut Context<Self>) {
        if !self.water.settings.enabled {
            return;
        }
        let now = self.water_now(cx);
        let quiet = self
            .water
            .dnd
            .is_some_and(|(start, end)| in_quiet_hours((self.water.local_minutes)(), start, end));
        let blocked = self
            .ws
            .agents
            .entries()
            .iter()
            .any(|e| e.state == State::Blocked);
        let wait = self.water.settings.wait_for_agent;
        let event = self.water.sched.tick(now, quiet, blocked, wait);
        if event == Event::Show {
            self.water_play(false, cx);
        }
        let held = self.water.sched.is_held();
        if event != Event::Idle || held {
            cx.notify();
        }
        if !held && event != Event::Show {
            self.water_arm(cx);
        }
    }

    /// The card for 6 s, then the toast.
    fn water_play(&mut self, preview: bool, cx: &mut Context<Self>) {
        self.water.epoch += 1;
        let epoch = self.water.epoch;
        self.water.card = Some(preview);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(show_duration()).await;
            this.update(cx, |this, cx| {
                if this.water.epoch == epoch {
                    this.water_dock(preview, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn water_dock(&mut self, preview: bool, cx: &mut Context<Self>) {
        self.water.card = None;
        let min = self.water.settings.interval_min.get().to_string();
        let mut toast = Toast::new(ToastIcon::Water, t("water.toast.title"));
        toast.sub = Some(t_with("water.toast.sub", &[("min", &min)]));
        toast.action = Some(ToastAction {
            label: t("water.toast.snooze"),
            terminal: String::new(),
        });
        toast.water = true;
        self.push_toast(toast, cx);
        let id = self.toasts.items().last().map(|t| t.id);
        self.water.toast = id.map(|id| (id, preview));
        cx.notify();
    }

    /// The toast went (closed, over, or pushed out): a real show restarts the count.
    pub(super) fn water_sync(&mut self, cx: &mut Context<Self>) {
        let Some((id, preview)) = self.water.toast else {
            return;
        };
        if self.toasts.items().iter().any(|t| t.id == id) {
            return;
        }
        self.water.toast = None;
        if !preview && self.water.sched.is_showing() {
            let now = self.water_now(cx);
            self.water.sched.close(now);
        }
        self.water_arm(cx);
    }

    /// "Posponer 15 min": true when `id` was the water toast.
    pub(super) fn water_snooze(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let Some((toast, preview)) = self.water.toast else {
            return false;
        };
        if toast != id {
            return false;
        }
        self.water.toast = None;
        if !preview {
            let now = self.water_now(cx);
            self.water.sched.snooze(now);
        }
        self.toasts.dismiss(id);
        self.water_arm(cx);
        cx.notify();
        true
    }

    /// The card over the window, or the pill while the reminder waits.
    pub(super) fn water_layer(
        &self,
        c: &'static crate::theme::colors::Colors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if let Some(_preview) = self.water.card {
            let reduce = Prefs::get(cx).reduce;
            let min = self.water.settings.interval_min.get();
            return Some(view::card(min, reduce, c, self.water.epoch).into_any_element());
        }
        if !self.water_held() {
            return None;
        }
        let place = self
            .ws
            .agents
            .entries()
            .iter()
            .find(|e| e.state == State::Blocked)
            .map(|e| self.seen(e).place)
            .unwrap_or_default();
        let reply = cx.listener(|this, _, _, cx| this.next_decision(cx));
        Some(view::held(&place, c, reply).into_any_element())
    }
}
