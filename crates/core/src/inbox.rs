//! The notice inbox behind the title-bar bell. Time is a number of seconds
//! passed in; the model has no clock.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::agents::State;
use crate::i18n::{t, t_with};

/// The list keeps this many notices; the oldest go first.
const CAP: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Blocked,
    Done,
    Error,
    Connected,
    Panel,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notice {
    pub id: u64,
    /// The agent's terminal, or the panel id for a `Panel` notice.
    pub terminal: String,
    pub kind: Kind,
    pub place: String,
    pub detail: Option<String>,
    pub at: u64,
    pub count: u32,
    pub read: bool,
    pub cleared: bool,
    /// The panel revision last seen; 0 for the other kinds.
    pub rev: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inbox {
    notices: Vec<Notice>,
    next: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub id: u64,
    pub kind: Kind,
    pub title: String,
    pub sub: Option<String>,
    pub age: String,
    pub times: Option<String>,
    pub unread: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuView {
    pub title: String,
    pub unread: String,
    pub mark_all: String,
    pub previous: String,
    pub footer: String,
    pub empty: Option<String>,
    pub fresh: Vec<Row>,
    pub older: Vec<Row>,
}

impl Inbox {
    fn push(&mut self, mut notice: Notice) {
        notice.id = self.next;
        self.next += 1;
        self.notices.push(notice);
        if self.notices.len() > CAP {
            let extra = self.notices.len() - CAP;
            self.notices.drain(..extra);
        }
    }

    /// One notice per `(terminal, kind)`. A repeat of an open, unread notice
    /// changes nothing; after it was read or cleared it counts again.
    pub fn raise(
        &mut self,
        terminal: &str,
        kind: Kind,
        place: &str,
        detail: Option<String>,
        now: u64,
    ) {
        match self
            .notices
            .iter_mut()
            .find(|n| n.terminal == terminal && n.kind == kind)
        {
            Some(n) if !n.read && !n.cleared => {}
            Some(n) => {
                n.read = false;
                n.cleared = false;
                n.at = now;
                n.count += 1;
                n.place = place.into();
                n.detail = detail;
            }
            None => self.push(Notice {
                id: 0,
                terminal: terminal.into(),
                kind,
                place: place.into(),
                detail,
                at: now,
                count: 1,
                read: false,
                cleared: false,
                rev: 0,
            }),
        }
    }

    /// The agent left `blocked`: its notice goes, its counter stays.
    pub fn resolve_blocked(&mut self, terminal: &str) {
        for n in &mut self.notices {
            if n.terminal == terminal && n.kind == Kind::Blocked {
                n.cleared = true;
            }
        }
    }

    /// A panel from `ui.ls` or `ui.shown`. The same `(id, rev)` seen twice is
    /// one notice; an answered panel is the decision card's, never a notice.
    pub fn panel(
        &mut self,
        id: &str,
        rev: u64,
        place: &str,
        detail: Option<String>,
        answered: bool,
        now: u64,
    ) {
        let known = self
            .notices
            .iter()
            .position(|n| n.terminal == id && n.kind == Kind::Panel);
        if answered {
            if let Some(i) = known {
                self.notices[i].cleared = true;
            }
            return;
        }
        if known.is_some_and(|i| self.notices[i].rev == rev) {
            return;
        }
        self.raise(id, Kind::Panel, place, detail, now);
        if let Some(n) = self
            .notices
            .iter_mut()
            .find(|n| n.terminal == id && n.kind == Kind::Panel)
        {
            n.rev = rev;
        }
    }

    /// Every reconnect adds one notice with what core recovered.
    pub fn connected(&mut self, spaces: usize, panes: usize, now: u64) {
        let detail = t_with(
            "inbox.connected.detail",
            &[
                ("spaces", &spaces.to_string()),
                ("panes", &panes.to_string()),
            ],
        );
        self.push(Notice {
            id: 0,
            terminal: String::new(),
            kind: Kind::Connected,
            place: String::new(),
            detail: Some(detail),
            at: now,
            count: 1,
            read: false,
            cleared: false,
            rev: 0,
        });
    }

    /// Marks the notice read and returns it, for the caller to focus its pane.
    pub fn open(&mut self, id: u64) -> Option<Notice> {
        let n = self.notices.iter_mut().find(|n| n.id == id)?;
        n.read = true;
        Some(n.clone())
    }

    pub fn mark_all_read(&mut self) {
        for n in &mut self.notices {
            n.read = true;
        }
    }

    /// The terminal is gone: its read or cleared notices go with it.
    pub fn terminal_gone(&mut self, terminal: &str) {
        self.notices
            .retain(|n| n.terminal != terminal || (!n.read && !n.cleared));
    }

    /// A notice of this key that is neither cleared nor gone: the agent still
    /// stands in the state that raised it.
    pub fn is_open(&self, terminal: &str, kind: Kind) -> bool {
        self.notices
            .iter()
            .any(|n| n.terminal == terminal && n.kind == kind && !n.cleared)
    }

    /// Any notice, in any state, of this terminal.
    pub fn holds(&self, terminal: &str) -> bool {
        self.notices.iter().any(|n| n.terminal == terminal)
    }

    pub fn unread(&self) -> u32 {
        self.notices
            .iter()
            .filter(|n| !n.cleared && !n.read)
            .count() as u32
    }

    /// The bell's badge; `notifications.unread_badge = false` hides it only.
    pub fn badge(&self, enabled: bool) -> u32 {
        if enabled { self.unread() } else { 0 }
    }

    pub fn len(&self) -> usize {
        self.notices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.notices.is_empty()
    }

    /// What the bell menu shows: unread rows, then "Anteriores", newest first.
    pub fn view(&self, now: u64) -> MenuView {
        let mut listed: Vec<&Notice> = self.notices.iter().filter(|n| !n.cleared).collect();
        listed.sort_by_key(|n| std::cmp::Reverse((n.at, n.id)));
        let rows = |read: bool| {
            listed
                .iter()
                .filter(|n| n.read == read)
                .map(|n| n.row(now))
                .collect()
        };
        MenuView {
            title: t("inbox.title"),
            unread: t_with("inbox.unread", &[("n", &self.unread().to_string())]),
            mark_all: t("inbox.mark_all"),
            previous: t("inbox.previous"),
            footer: t("inbox.footer"),
            empty: listed.is_empty().then(|| t("inbox.empty")),
            fresh: rows(false),
            older: rows(true),
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// A missing or invalid file gives an empty inbox.
    pub fn from_json(text: Option<&str>) -> Inbox {
        text.and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or_default()
    }
}

/// A toast ends after this many milliseconds.
pub const TOAST_MS: u64 = 6_000;
/// At most this many show at once.
pub const TOAST_MAX: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastIcon {
    Info,
    Done,
    Error,
    /// The water reminder's glass.
    Water,
}

/// The one action a toast offers: its label and the terminal it shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToastAction {
    pub label: String,
    pub terminal: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub id: u64,
    pub icon: ToastIcon,
    pub title: String,
    pub sub: Option<String>,
    pub action: Option<ToastAction>,
    pub sticky: bool,
    /// The water reminder (#26): its close and its action reach the schedule.
    pub water: bool,
    /// When it ends, in ms; none while paused or sticky.
    due: Option<u64>,
    left: u64,
}

impl Toast {
    pub fn new(icon: ToastIcon, title: impl Into<String>) -> Self {
        Toast {
            id: 0,
            icon,
            title: title.into(),
            sub: None,
            action: None,
            sticky: false,
            water: false,
            due: None,
            left: TOAST_MS,
        }
    }

    pub fn sticky(mut self) -> Self {
        self.sticky = true;
        self
    }
}

/// The toasts on screen, oldest first. Time is milliseconds passed in.
#[derive(Clone, Debug, Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next: u64,
}

impl Toasts {
    pub fn items(&self) -> &[Toast] {
        &self.items
    }

    pub fn push(&mut self, mut toast: Toast, now: u64) -> u64 {
        toast.id = self.next;
        self.next += 1;
        toast.due = (!toast.sticky).then(|| now + toast.left);
        let id = toast.id;
        self.items.push(toast);
        if self.items.len() > TOAST_MAX {
            let extra = self.items.len() - TOAST_MAX;
            self.items.drain(..extra);
        }
        id
    }

    /// Drops the toasts whose time is up.
    pub fn tick(&mut self, now: u64) {
        self.items.retain(|t| t.due.is_none_or(|due| due > now));
    }

    /// The pointer entered (`on`) or left toast `id`: the timer stops with
    /// what is left, and runs again from it.
    pub fn hover(&mut self, id: u64, on: bool, now: u64) {
        let Some(t) = self.items.iter_mut().find(|t| t.id == id && !t.sticky) else {
            return;
        };
        match (on, t.due) {
            (true, Some(due)) => {
                t.left = due.saturating_sub(now);
                t.due = None;
            }
            (false, None) => t.due = Some(now + t.left),
            _ => {}
        }
    }

    pub fn dismiss(&mut self, id: u64) {
        self.items.retain(|t| t.id != id);
    }

    /// When the next toast ends, for the caller to wake at.
    pub fn next_due(&self) -> Option<u64> {
        self.items.iter().filter_map(|t| t.due).min()
    }
}

/// One agent of the roster, as the watch reads it. `place` names the tab.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub terminal: String,
    pub state: State,
    pub since: u64,
    pub place: String,
    pub detail: Option<String>,
}

/// Turns roster changes into notices. A roster is resent on every event, so
/// it cannot be raised from as it stands: `blocked` follows the agent's state,
/// `done` and `error` need a terminal seen before in another state.
#[derive(Debug, Default)]
pub struct Watch {
    last: BTreeMap<String, (State, u64)>,
    gone: BTreeSet<String>,
}

/// A notice `Watch::observe` raised, for the caller to toast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raised {
    pub terminal: String,
    pub kind: Kind,
    pub place: String,
}

impl Watch {
    pub fn observe(&mut self, inbox: &mut Inbox, seen: &[Seen], now: u64) -> Vec<Raised> {
        let mut raised = Vec::new();
        let mut raise = |inbox: &mut Inbox, s: &Seen, kind: Kind| {
            let before = inbox.unread();
            inbox.raise(&s.terminal, kind, &s.place, s.detail.clone(), now);
            if inbox.unread() > before {
                raised.push(Raised {
                    terminal: s.terminal.clone(),
                    kind,
                    place: s.place.clone(),
                });
            }
        };
        for s in seen {
            self.gone.remove(&s.terminal);
            let before = self.last.get(&s.terminal).copied();
            match s.state {
                State::Blocked => {
                    if !inbox.is_open(&s.terminal, Kind::Blocked) {
                        raise(inbox, s, Kind::Blocked);
                    }
                }
                State::Done | State::Error => {
                    inbox.resolve_blocked(&s.terminal);
                    let kind = if s.state == State::Done {
                        Kind::Done
                    } else {
                        Kind::Error
                    };
                    if before.is_some_and(|b| b != (s.state, s.since)) {
                        raise(inbox, s, kind);
                    }
                }
                State::Working | State::Idle => inbox.resolve_blocked(&s.terminal),
            }
        }
        let present: BTreeSet<&str> = seen.iter().map(|s| s.terminal.as_str()).collect();
        let left: Vec<String> = self
            .last
            .keys()
            .filter(|t| !present.contains(t.as_str()))
            .cloned()
            .collect();
        self.gone.extend(left);
        for terminal in &self.gone {
            inbox.resolve_blocked(terminal);
            inbox.terminal_gone(terminal);
        }
        // What nothing is left to drop for is forgotten.
        self.gone.retain(|terminal| inbox.holds(terminal));
        self.last = seen
            .iter()
            .map(|s| (s.terminal.clone(), (s.state, s.since)))
            .collect();
        raised
    }
}

impl Notice {
    fn row(&self, now: u64) -> Row {
        let place = [("place", self.place.as_str())];
        let title = match self.kind {
            Kind::Blocked => t_with("inbox.blocked", &place),
            Kind::Done => t_with("inbox.done", &place),
            Kind::Error => t_with("inbox.error", &place),
            Kind::Connected => t("inbox.connected"),
            Kind::Panel => self.place.clone(),
        };
        Row {
            id: self.id,
            kind: self.kind,
            title,
            sub: self.detail.clone(),
            age: age(now.saturating_sub(self.at)),
            times: (self.count > 1)
                .then(|| t_with("inbox.times", &[("n", &self.count.to_string())])),
            unread: !self.read,
        }
    }
}

fn age(secs: u64) -> String {
    match secs {
        0..60 => t("inbox.age.now"),
        60..3600 => t_with("inbox.age.min", &[("n", &(secs / 60).to_string())]),
        _ => t_with("inbox.age.hour", &[("n", &(secs / 3600).to_string())]),
    }
}
