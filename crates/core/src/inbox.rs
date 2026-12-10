//! The notice inbox behind the title-bar bell. Time is a number of seconds
//! passed in; the model has no clock.

use serde::{Deserialize, Serialize};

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
