//! The agents list: what core says about each agent, grouped as the Agents
//! board draws it.
//!
//! Time is a number of seconds passed in (epoch seconds, see [`epoch`]); the
//! model has no clock. Agent names are the caller's: core knows terminal ids.

use crate::decisions::Kind;
use crate::i18n::{error_text, t, t_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Working,
    Blocked,
    Done,
    Idle,
    Error,
}

/// What a blocked agent asks (G4); a later state carries none of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Prompt {
    pub kind: Option<Kind>,
    pub msg: Option<String>,
    pub tool: Option<String>,
}

/// One agent as core reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub terminal: String,
    pub state: State,
    /// When the agent entered its state, in epoch seconds.
    pub since: u64,
    pub spend_usd: Option<f64>,
    pub prompt: Option<Prompt>,
    /// Set by `terminal.exit` on a failed agent, which stays listed.
    pub exit_code: Option<i32>,
}

/// The groups of the board, in the order it draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Waiting,
    Failed,
    Working,
    Done,
    Idle,
}

const GROUPS: [Group; 5] = [
    Group::Waiting,
    Group::Failed,
    Group::Working,
    Group::Done,
    Group::Idle,
];

impl Group {
    fn of(state: State) -> Group {
        match state {
            State::Blocked => Group::Waiting,
            State::Error => Group::Failed,
            State::Working => Group::Working,
            State::Done => Group::Done,
            State::Idle => Group::Idle,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Group::Waiting => "agents.group.waiting",
            Group::Failed => "agents.group.failed",
            Group::Working => "agents.group.working",
            Group::Done => "agents.group.done",
            Group::Idle => "agents.group.idle",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub terminal: String,
    pub name: String,
    pub group: Group,
    pub age: String,
    /// Spend, or empty while core has none.
    pub meta: String,
    /// The prompt, the failure, or none.
    pub activity: Option<String>,
    pub waiting: bool,
    /// Core is gone: the row keeps its last state.
    pub dim: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupView {
    pub group: Group,
    pub title: String,
    pub rows: Vec<RowView>,
}

/// The inline stop confirm or its result line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StopView {
    Confirm { title: String, terminal: String },
    Result { ok: bool, text: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stop {
    Confirm {
        terminal: String,
        name: String,
    },
    /// `kill` was handed out and has not answered.
    Pending {
        name: String,
    },
    Result {
        ok: bool,
        text: String,
    },
}

/// Whether `notify.toml` turns the sounds on (`[sound] enabled`). Core reads
/// the file once at start and has no request for it before G11, so this is
/// what the desktop can show; a missing key or an unreadable file is off.
pub fn sounds_on(notify_toml: &str) -> bool {
    let Ok(file) = notify_toml.parse::<toml::Table>() else {
        return false;
    };
    file.get("sound")
        .and_then(|sound| sound.get("enabled"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(false)
}

/// What core was last told about the window's focus. Core stays quiet while
/// any client says it is focused, so the desktop reports and raises nothing.
#[derive(Clone, Copy, Debug, Default)]
pub struct FocusGate {
    sent: Option<bool>,
}

impl FocusGate {
    /// True when `focused` is news to core and must be sent.
    pub fn report(&mut self, focused: bool) -> bool {
        let news = self.sent != Some(focused);
        self.sent = Some(focused);
        news
    }

    /// The link to core ended: its hold went with it.
    pub fn lost(&mut self) {
        self.sent = None;
    }
}

#[derive(Clone, Debug, Default)]
pub struct Roster {
    entries: Vec<Entry>,
    total_usd: Option<f64>,
    offline_at: Option<u64>,
    stop: Option<Stop>,
}

impl Roster {
    pub fn from_snapshot(entries: Vec<Entry>) -> Self {
        Roster {
            entries,
            ..Roster::default()
        }
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// An `agent.state` event. Spend that core leaves out keeps the last one;
    /// no prompt clears it.
    pub fn apply_state(
        &mut self,
        terminal: &str,
        state: State,
        since: u64,
        spend_usd: Option<f64>,
        prompt: Option<Prompt>,
    ) {
        let Some(entry) = self.entries.iter_mut().find(|e| e.terminal == terminal) else {
            self.entries.push(Entry {
                terminal: terminal.into(),
                state,
                since,
                spend_usd,
                prompt,
                exit_code: None,
            });
            return;
        };
        entry.state = state;
        entry.since = since;
        entry.spend_usd = spend_usd.or(entry.spend_usd);
        entry.prompt = prompt;
        entry.exit_code = None;
    }

    /// A `terminal.exit` event: the agent leaves, unless it had failed, which
    /// keeps the row and the code.
    pub fn apply_exit(&mut self, terminal: &str, code: i32) {
        let Some(at) = self.entries.iter().position(|e| e.terminal == terminal) else {
            return;
        };
        if self.entries[at].state == State::Error {
            self.entries[at].exit_code = Some(code);
        } else {
            self.entries.remove(at);
        }
    }

    pub fn set_total(&mut self, usd: Option<f64>) {
        self.total_usd = usd;
    }

    /// "hoy 4,84 $", once core's `usage` answered.
    pub fn total(&self) -> Option<String> {
        let amount = money(self.total_usd?);
        Some(t_with("agents.total", &[("amount", &amount)]))
    }

    /// Core went away at `now`, or came back (`None`). The first time wins
    /// while it stays away.
    pub fn set_offline(&mut self, now: Option<u64>) {
        self.offline_at = now.and(self.offline_at.or(now));
    }

    /// A roster that replaces `old` while the link is `up` or not: the time
    /// core went away carries over, so the age stays frozen across updates.
    pub fn follow_link(&mut self, old: &Roster, up: bool, now: u64) {
        self.offline_at = (!up).then(|| old.offline_at.unwrap_or(now));
    }

    /// When core went away, while it is away.
    pub fn offline_since(&self) -> Option<u64> {
        self.offline_at
    }

    /// The terminal one key press from `current` in list order (`delta` 1 is
    /// down, -1 up), clamped at the ends; none when the list is empty.
    pub fn step(
        &self,
        now: u64,
        name: &dyn Fn(&str) -> String,
        current: Option<&str>,
        delta: i32,
    ) -> Option<String> {
        let rows: Vec<String> = self
            .groups(now, name)
            .into_iter()
            .flat_map(|g| g.rows)
            .map(|r| r.terminal)
            .collect();
        let last = rows.len().checked_sub(1)?;
        let at = current.and_then(|c| rows.iter().position(|r| r == c));
        let next = match (at, delta >= 0) {
            (None, true) => 0,
            (None, false) => last,
            (Some(i), true) => (i + 1).min(last),
            (Some(i), false) => i.saturating_sub(1),
        };
        Some(rows[next].clone())
    }

    /// The non-empty groups with their rows; the longest-waiting row first.
    pub fn groups(&self, now: u64, name: &dyn Fn(&str) -> String) -> Vec<GroupView> {
        let now = self.offline_at.map_or(now, |off| off.min(now));
        let dim = self.offline_at.is_some();
        GROUPS
            .into_iter()
            .filter_map(|group| {
                let mut entries: Vec<_> = self
                    .entries
                    .iter()
                    .filter(|e| Group::of(e.state) == group)
                    .collect();
                if entries.is_empty() {
                    return None;
                }
                entries.sort_by(|a, b| (a.since, &a.terminal).cmp(&(b.since, &b.terminal)));
                let title = t_with(group.key(), &[("n", &entries.len().to_string())]);
                let rows = entries.iter().map(|e| row(e, group, now, dim, name));
                Some(GroupView {
                    group,
                    title,
                    rows: rows.collect(),
                })
            })
            .collect()
    }

    pub fn stop_view(&self) -> Option<StopView> {
        match self.stop.as_ref()? {
            Stop::Confirm { terminal, name } => Some(StopView::Confirm {
                title: t_with("agents.stop.title", &[("name", name)]),
                terminal: terminal.clone(),
            }),
            Stop::Pending { .. } => None,
            Stop::Result { ok, text } => Some(StopView::Result {
                ok: *ok,
                text: text.clone(),
            }),
        }
    }

    /// Takes over the stop `old` shows: the link thread builds each roster
    /// anew, and the question the user is answering is the window's.
    pub fn keep_stop_of(&mut self, old: &Roster) {
        self.stop = old.stop.clone();
    }

    pub fn ask_stop(&mut self, terminal: &str, name: &str) {
        self.stop = Some(Stop::Confirm {
            terminal: terminal.into(),
            name: name.into(),
        });
    }

    pub fn cancel_stop(&mut self) {
        if matches!(self.stop, Some(Stop::Confirm { .. })) {
            self.stop = None;
        }
    }

    /// The terminal to `kill`, once per question.
    pub fn confirm_stop(&mut self) -> Option<String> {
        match self.stop.take() {
            Some(Stop::Confirm { terminal, name }) => {
                self.stop = Some(Stop::Pending { name });
                Some(terminal)
            }
            other => {
                self.stop = other;
                None
            }
        }
    }

    /// `kill` answered: `Err` carries core's error code.
    pub fn stopped(&mut self, answer: Result<(), &str>) {
        let Some(Stop::Pending { name }) = self.stop.take() else {
            return;
        };
        self.stop = Some(match answer {
            Ok(()) => Stop::Result {
                ok: true,
                text: t_with("agents.stop.done", &[("name", &name)]),
            },
            Err(code) => Stop::Result {
                ok: false,
                text: error_text(code),
            },
        });
    }

    pub fn dismiss_result(&mut self) {
        if matches!(self.stop, Some(Stop::Result { .. })) {
            self.stop = None;
        }
    }
}

fn row(e: &Entry, group: Group, now: u64, dim: bool, name: &dyn Fn(&str) -> String) -> RowView {
    let activity = match (e.state, &e.prompt, e.exit_code) {
        (State::Blocked, Some(Prompt { msg: Some(msg), .. }), _) => Some(msg.clone()),
        (State::Blocked, ..) => Some(t("agents.waits")),
        (State::Error, _, Some(code)) => {
            Some(t_with("agents.failed.code", &[("code", &code.to_string())]))
        }
        (State::Error, ..) => Some(t("agents.failed")),
        _ => None,
    };
    RowView {
        terminal: e.terminal.clone(),
        name: name(&e.terminal),
        group,
        age: age(e, now),
        meta: e.spend_usd.map(money).unwrap_or_default(),
        activity,
        waiting: e.state == State::Blocked,
        dim,
    }
}

/// How long the agent has been in its state: a plain duration while it is
/// active, "hace ..." once it is over.
pub(crate) fn age(e: &Entry, now: u64) -> String {
    let secs = now.saturating_sub(e.since);
    let active = matches!(e.state, State::Working | State::Blocked);
    let (key, n) = match secs {
        0..60 => return t("agents.age.now"),
        _ if active => ("agents.age.active", secs / 60),
        60..3600 => ("agents.age.minutes", secs / 60),
        3600..86_400 => ("agents.age.hours", secs / 3600),
        _ => ("agents.age.days", secs / 86_400),
    };
    t_with(key, &[("n", &n.to_string())])
}

/// `0,71 $`: a comma for the decimals, a dot every three digits from five
/// digits on (es-ES), and the dollar after a space.
pub fn money(usd: f64) -> String {
    let cents = (usd * 100.0).round() as u64;
    let (whole, frac) = (cents / 100, cents % 100);
    let digits = whole.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if digits.len() >= 5 && i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    format!("{out},{frac:02} $")
}

/// An RFC 3339 time as epoch seconds; fractions are dropped. `None` when it
/// does not read.
pub fn epoch(text: &str) -> Option<u64> {
    let (date, rest) = text.split_once('T')?;
    let mut d = date.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let split = rest.find(['Z', '+', '-']).unwrap_or(rest.len());
    let (clock, zone) = rest.split_at(split);
    let mut c = clock.split(':');
    let hour: i64 = c.next()?.parse().ok()?;
    let min: i64 = c.next()?.parse().ok()?;
    let sec: i64 = c.next()?.split('.').next()?.parse().ok()?;
    let offset = match zone.as_bytes().first() {
        Some(b'Z') | None => 0,
        Some(&sign) => {
            let (h, m) = zone[1..].split_once(':')?;
            let secs = h.parse::<i64>().ok()? * 3600 + m.parse::<i64>().ok()? * 60;
            if sign == b'-' { -secs } else { secs }
        }
    };
    // Days from civil (Howard Hinnant).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hour * 3600 + min * 60 + sec - offset).ok()
}

impl Roster {
    /// The blocked agents as decisions. `pane` finds the pane of a terminal;
    /// a terminal with none is left out. `name` is the agent's name.
    pub fn blocked(
        &self,
        pane: &dyn Fn(&str) -> Option<String>,
        name: &dyn Fn(&str) -> String,
    ) -> Vec<crate::decisions::Decision> {
        self.entries
            .iter()
            .filter(|e| e.state == State::Blocked)
            .filter_map(|e| {
                let asked = e.prompt.clone().unwrap_or_default();
                Some(crate::decisions::Decision {
                    pane: pane(&e.terminal)?,
                    agent: name(&e.terminal),
                    kind: asked.kind,
                    msg: asked.msg,
                    tool: asked.tool,
                    why: None,
                    risk: None,
                    since: e.since,
                })
            })
            .collect()
    }
}
