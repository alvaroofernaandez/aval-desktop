//! The agent's checklist panel (`ui.shown` kind `checklist`): what the person
//! ticks, the answer and its lifecycle. Time is a number of seconds passed in.

use serde_json::{Value, json};

use crate::i18n::{t, t_with};

const CHANGED: &str = "checklist.stale.changed";

/// Seconds without an answer after which the agent stopped waiting.
pub const WAIT_SECS: u64 = 300;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub text: String,
    pub ticked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    /// The answer is on its way.
    Sent,
    Answered,
    /// Nobody can answer it any more; `notice` says why.
    Closed,
}

/// What core did with an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    /// Another window answered first.
    Taken,
    /// The panel is gone from core.
    Gone,
    /// Core could not be reached.
    Offline,
    /// The agent changed the question: the answer is dropped.
    Stale,
}

/// What `ui.answer` carries.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub id: String,
    pub rev: u64,
    pub answer: Value,
}

#[derive(Clone, Debug)]
pub struct Panel {
    id: String,
    rev: u64,
    title: String,
    /// The steps with the person's draft in `ticked`.
    items: Vec<Item>,
    /// What the agent marked done, to tell a draft from the agent's own ticks.
    base: Vec<bool>,
    state: State,
    notice: Option<&'static str>,
    since: u64,
}

/// `{title, items: [{id, text, done?}]}`; `None` when it is not that.
fn parse(payload: &Value) -> Option<(String, Vec<Item>)> {
    let title = payload.get("title")?.as_str()?.to_string();
    let items = payload
        .get("items")?
        .as_array()?
        .iter()
        .map(|i| {
            Some(Item {
                id: i.get("id")?.as_str()?.to_string(),
                text: i.get("text")?.as_str()?.to_string(),
                ticked: i.get("done").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((title, items))
}

impl Panel {
    /// The panel of a `ui.shown` of kind `checklist`, at second `now`.
    pub fn shown(id: &str, rev: u64, payload: &Value, now: u64) -> Option<Panel> {
        let (title, items) = parse(payload)?;
        Some(Panel {
            id: id.into(),
            rev,
            title,
            base: items.iter().map(|i| i.ticked).collect(),
            items,
            state: State::Open,
            notice: None,
            since: now,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    pub fn items(&self) -> impl Iterator<Item = &Item> {
        self.items.iter()
    }

    /// "Reintentos: 2 de 5 hechos".
    pub fn title(&self) -> String {
        let done = self.items.iter().filter(|i| i.ticked).count();
        t_with(
            "checklist.title",
            &[
                ("title", &self.title),
                ("done", &done.to_string()),
                ("total", &self.items.len().to_string()),
            ],
        )
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// The line under the panel: why a draft was dropped or nobody can answer.
    pub fn notice(&self) -> Option<String> {
        self.notice.map(t)
    }

    /// The person ticks or unticks a step; only while it is open.
    pub fn toggle(&mut self, item: &str) {
        if self.state != State::Open {
            return;
        }
        if let Some(i) = self.items.iter_mut().find(|i| i.id == item) {
            i.ticked = !i.ticked;
        }
    }

    /// The answer to send, once per revision.
    pub fn answer(&self) -> Option<Answer> {
        (self.state == State::Open).then(|| Answer {
            id: self.id.clone(),
            rev: self.rev,
            answer: json!({"ticked": self.items.iter().filter(|i| i.ticked).map(|i| &i.id).collect::<Vec<_>>()}),
        })
    }

    /// The answer went out.
    pub fn sent(&mut self) {
        if self.state == State::Open {
            self.state = State::Sent;
            self.notice = None;
        }
    }

    /// `ui.shown` again: a new revision replaces the steps. A draft over the
    /// old ones is dropped, with a line; the agent's own ticks come through.
    pub fn shown_again(&mut self, rev: u64, payload: &Value, now: u64) {
        let Some((title, items)) = parse(payload).filter(|_| rev > self.rev) else {
            return;
        };
        let draft = self.state == State::Open
            && self
                .items
                .iter()
                .map(|i| i.ticked)
                .ne(self.base.iter().copied());
        self.rev = rev;
        self.title = title;
        self.base = items.iter().map(|i| i.ticked).collect();
        self.items = items;
        self.state = State::Open;
        self.notice = if draft {
            Some(CHANGED)
        } else {
            self.notice.filter(|n| *n == CHANGED)
        };
        self.since = now;
    }

    /// What core answered to the answer.
    pub fn outcome(&mut self, outcome: Outcome) {
        let (state, notice) = match outcome {
            Outcome::Done => (State::Answered, None),
            Outcome::Taken => (State::Closed, Some("checklist.stale.elsewhere")),
            Outcome::Gone => (State::Closed, Some("checklist.stale.gone")),
            Outcome::Offline => (State::Open, Some("checklist.offline")),
            Outcome::Stale => {
                // The draft goes; the newer revision comes by `ui.shown`.
                for (item, done) in self.items.iter_mut().zip(&self.base) {
                    item.ticked = *done;
                }
                (State::Open, Some(CHANGED))
            }
        };
        self.state = state;
        self.notice = notice;
    }

    /// The agent stops waiting after `WAIT_SECS` without an answer.
    pub fn tick(&mut self, now: u64) {
        if self.state == State::Open && now.saturating_sub(self.since) >= WAIT_SECS {
            self.state = State::Closed;
            self.notice = Some("checklist.stale.timeout");
        }
    }

    /// `ui.ls` says the current revision already has an answer.
    pub fn listed_answered(&mut self) {
        self.state = State::Closed;
        self.notice = Some("checklist.stale.already");
    }
}

#[derive(Debug, Default)]
pub struct Panels {
    list: Vec<Panel>,
}

impl Panels {
    /// A `ui.shown`: a checklist is added at the end, or replaces its own
    /// earlier revision in place; other kinds are not shown here.
    pub fn show(&mut self, id: &str, rev: u64, kind: &str, payload: &Value, now: u64) {
        if kind != "checklist" {
            return;
        }
        match self.list.iter_mut().find(|p| p.id == id) {
            Some(panel) => panel.shown_again(rev, payload, now),
            None => self.list.extend(Panel::shown(id, rev, payload, now)),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Panel> {
        self.list.iter()
    }

    /// A `ui.ls` entry: what `ui.shown` missed, with whether it has an answer.
    pub fn listed(
        &mut self,
        id: &str,
        rev: u64,
        kind: &str,
        payload: &Value,
        answered: bool,
        now: u64,
    ) {
        self.show(id, rev, kind, payload, now);
        if answered && let Some(panel) = self.get_mut(id) {
            panel.listed_answered();
        }
    }

    pub fn get(&self, id: &str) -> Option<&Panel> {
        self.list.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut Panel> {
        self.list.iter_mut().find(|p| p.id == id)
    }
}
