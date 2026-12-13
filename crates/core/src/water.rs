//! The water reminder's schedule (#26): a state machine that takes the time as
//! a number, so it has no clock. Nothing is persisted.

pub const MIN_MS: u64 = 60_000;
/// "Posponer 15 min".
pub const SNOOZE_MIN: u64 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Idle,
    /// Show the reminder now.
    Show,
    /// It is due but waits for an agent that needs the person.
    Held,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Waiting,
    Held,
    Showing,
}

#[derive(Clone, Debug)]
pub struct Scheduler {
    app_start: u64,
    last_closed: Option<u64>,
    interval: u64,
    /// When the next show is due, in ms; a snooze moves it.
    due: u64,
    phase: Phase,
}

impl Scheduler {
    pub fn new(app_start_ms: u64, interval_min: u8) -> Self {
        let mut s = Scheduler {
            app_start: app_start_ms,
            last_closed: None,
            interval: 0,
            due: 0,
            phase: Phase::Waiting,
        };
        s.set_interval(interval_min);
        s
    }

    /// `max(last_closed, app_start) + interval`, unless a snooze moved it.
    pub fn due_at(&self) -> u64 {
        self.due
    }

    pub fn is_held(&self) -> bool {
        self.phase == Phase::Held
    }

    /// Shown and not yet closed or snoozed.
    pub fn is_showing(&self) -> bool {
        self.phase == Phase::Showing
    }

    /// A new interval counts from the last close, or the app start.
    pub fn set_interval(&mut self, interval_min: u8) {
        self.interval = u64::from(interval_min) * MIN_MS;
        self.due = self.last_closed.unwrap_or(0).max(self.app_start) + self.interval;
    }

    /// `quiet`: local time is inside the quiet hours. `blocked`: some agent
    /// is `blocked`. Quiet hours drop a due reminder, held or not, and the
    /// schedule moves on one interval.
    pub fn tick(&mut self, now: u64, quiet: bool, blocked: bool, wait_for_agent: bool) -> Event {
        if self.phase == Phase::Showing || now < self.due {
            return Event::Idle;
        }
        if quiet {
            while self.due <= now {
                self.due += self.interval;
            }
            self.phase = Phase::Waiting;
            return Event::Idle;
        }
        if wait_for_agent && blocked {
            let first = self.phase != Phase::Held;
            self.phase = Phase::Held;
            return if first { Event::Held } else { Event::Idle };
        }
        self.phase = Phase::Showing;
        Event::Show
    }

    /// "Cerrar", or the toast ending: the count restarts from `now`.
    pub fn close(&mut self, now: u64) {
        self.last_closed = Some(now);
        self.due = now + self.interval;
        self.phase = Phase::Waiting;
    }

    /// "Posponer 15 min": the full show again 15 min later.
    pub fn snooze(&mut self, now: u64) {
        self.due = now + SNOOZE_MIN * MIN_MS;
        self.phase = Phase::Waiting;
    }

    /// "Verlo ahora": one show that leaves the schedule as it is.
    pub fn show_now(&mut self) -> Event {
        Event::Show
    }
}

/// Is `now_min` (minutes since local midnight) in `[start, end)`? The range
/// may cross midnight; `start == end` is empty.
pub fn in_quiet_hours(now_min: u16, start_min: u16, end_min: u16) -> bool {
    match start_min.cmp(&end_min) {
        std::cmp::Ordering::Less => (start_min..end_min).contains(&now_min),
        std::cmp::Ordering::Greater => now_min >= start_min || now_min < end_min,
        std::cmp::Ordering::Equal => false,
    }
}

/// "HH:MM" as minutes since midnight.
pub fn parse_hhmm(text: &str) -> Option<u16> {
    let (h, m) = text.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let (h, m): (u16, u16) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
