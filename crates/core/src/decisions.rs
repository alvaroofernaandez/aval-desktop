//! Agent decisions: the queue behind the title-bar chip and the docked card.
//!
//! Time is a number of seconds passed in; the model has no clock. `kind`,
//! `msg` and `tool` stay empty until aval#412 (G4) gives them.

use crate::i18n::{t, t_with};

/// How long a receipt or a stale line stays on screen, in seconds.
pub const SHOWN_FOR: u64 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Permission,
    /// Hypothesis: a plan to review arrives as a question (aval#412).
    Question,
    Auth,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decision {
    pub pane: String,
    pub agent: String,
    pub kind: Option<Kind>,
    pub msg: Option<String>,
    pub tool: Option<String>,
    /// Why the agent asks and what it risks (hypothesis, aval#412).
    pub why: Option<String>,
    pub risk: Option<String>,
    /// Seconds since the agent blocked, on the caller's clock.
    pub since: u64,
}

impl Decision {
    pub fn title(&self) -> String {
        t_with("decisions.waiting", &[("agent", &self.agent)])
    }

    /// The agent's own text; none until G4.
    pub fn detail(&self) -> Option<String> {
        self.msg.clone()
    }

    pub fn kind_label(&self) -> Option<String> {
        let key = match self.kind? {
            Kind::Permission => "decisions.kind.permission",
            Kind::Question => "decisions.kind.question",
            Kind::Auth => "decisions.kind.auth",
        };
        Some(t(key))
    }

    pub fn age(&self, now: u64) -> String {
        let minutes = now.saturating_sub(self.since) / 60;
        t_with("decisions.age", &[("n", &minutes.to_string())])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Once,
    Always,
    Deny,
}

impl Choice {
    /// The bytes that pick this answer in the agent's permission menu.
    /// unverified: the digits of Claude Code's menu (yes, yes and do not ask
    /// again, no); the agent owns them, not core.
    pub fn key(self) -> &'static [u8] {
        match self {
            Choice::Once => b"1",
            Choice::Always => b"2",
            Choice::Deny => b"3",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswerError {
    NoCard,
    Disconnected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Pending,
    Receipt(Choice, u64),
    /// The agent left `blocked` before the answer.
    Stale(u64),
}

/// The card that is open for one pane.
#[derive(Clone, Debug)]
pub struct Card {
    pub pane: String,
    /// What the agent asked, kept after it leaves `blocked`.
    decision: Decision,
    state: State,
}

impl Card {
    /// The receipt or stale line; none while the question is pending.
    pub fn receipt(&self) -> Option<String> {
        let key = match self.state {
            State::Pending => return None,
            State::Receipt(Choice::Once, _) => "decisions.receipt.once",
            State::Receipt(Choice::Always, _) => "decisions.receipt.always",
            State::Receipt(Choice::Deny, _) => "decisions.receipt.deny",
            State::Stale(_) => "decisions.stale.already",
        };
        Some(t(key))
    }

    fn until(&self) -> Option<u64> {
        match self.state {
            State::Pending => None,
            State::Receipt(_, until) | State::Stale(until) => Some(until),
        }
    }
}

#[derive(Debug, Default)]
pub struct Queue {
    items: Vec<Decision>,
    card: Option<Card>,
    offline: bool,
    /// Core can carry an answer (aval#412).
    sendable: bool,
}

impl Queue {
    /// Replaces the blocked agents, oldest first. A pending card whose agent
    /// is gone turns stale.
    pub fn sync(&mut self, mut items: Vec<Decision>, now: u64) {
        items.sort_by_key(|d| d.since);
        if let Some(card) = self.card.as_mut() {
            let gone = !items.iter().any(|d| d.pane == card.pane);
            if gone && card.state == State::Pending {
                card.state = State::Stale(now + SHOWN_FOR);
            }
        }
        self.items = items;
    }

    pub fn items(&self) -> &[Decision] {
        &self.items
    }

    /// The title-bar chip.
    pub fn chip(&self) -> String {
        t_with("decisions.chip", &[("n", &self.items.len().to_string())])
    }

    /// The decision after `current` (⌘J), the oldest when none is current.
    pub fn next(&self, current: Option<&str>) -> Option<&Decision> {
        let at = current.and_then(|c| self.items.iter().position(|d| d.pane == c));
        let next = at.map_or(0, |i| (i + 1) % self.items.len());
        self.items.get(next)
    }

    pub fn open(&mut self, pane: &str) {
        self.card = self.items.iter().find(|d| d.pane == pane).map(|d| Card {
            pane: pane.into(),
            decision: d.clone(),
            state: State::Pending,
        });
    }

    pub fn card(&self) -> Option<&Card> {
        self.card.as_ref()
    }

    /// Records the choice and shows its receipt. The caller sends the key.
    pub fn answer(&mut self, choice: Choice, now: u64) -> Result<(), AnswerError> {
        if self.offline {
            return Err(AnswerError::Disconnected);
        }
        match self.card.as_mut() {
            Some(card) if card.state == State::Pending => {
                card.state = State::Receipt(choice, now + SHOWN_FOR);
                Ok(())
            }
            _ => Err(AnswerError::NoCard),
        }
    }

    /// Closes a receipt or stale line that has been shown long enough.
    pub fn tick(&mut self, now: u64) {
        if self
            .card
            .as_ref()
            .and_then(Card::until)
            .is_some_and(|u| u <= now)
        {
            self.card = None;
        }
    }

    pub fn set_connected(&mut self, connected: bool) {
        self.offline = !connected;
    }

    /// The answer buttons are off while core is away.
    pub fn disabled(&self) -> bool {
        self.offline
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Pending,
    Receipt { ok: bool },
    Stale,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnswerButton {
    pub choice: Choice,
    pub label: String,
    pub enabled: bool,
    pub tip: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardView {
    pub face: Face,
    pub agent: String,
    pub led: String,
    pub age: String,
    pub headline: String,
    pub why: Option<String>,
    pub tool: Option<String>,
    pub risk: Option<String>,
    pub line: Option<String>,
    pub status: Option<String>,
    pub buttons: Vec<AnswerButton>,
    /// The button that has the keyboard focus when the card opens; none when
    /// the card takes no keys (a decision answers in the agent's terminal).
    pub focus: Option<Choice>,
    /// A muted line under the tool, before the buttons.
    pub note: Option<String>,
    /// The small label over the tool ("Lo que hará").
    pub tool_label: Option<String>,
}

impl Decision {
    /// "<agent> quiere <msg>" with the agent's message, "<agent> te espera" without.
    fn headline(&self) -> String {
        match &self.msg {
            Some(msg) => t_with("decisions.wants", &[("agent", &self.agent), ("msg", msg)]),
            None => self.title(),
        }
    }
}

impl Queue {
    /// Whether core can carry an answer (aval#412): off until it can.
    pub fn set_sendable(&mut self, sendable: bool) {
        self.sendable = sendable;
    }

    /// What the docked card shows now; none while no card is open.
    pub fn card_view(&self, now: u64) -> Option<CardView> {
        let card = self.card.as_ref()?;
        let d = &card.decision;
        let face = match card.state {
            State::Pending => Face::Pending,
            State::Receipt(choice, _) => Face::Receipt {
                ok: choice != Choice::Deny,
            },
            State::Stale(_) => Face::Stale,
        };
        let pending = face == Face::Pending;
        let tip = (!self.sendable).then(|| t("titlebar.unavailable"));
        let buttons = if pending {
            [
                (Choice::Deny, "decisions.deny"),
                (Choice::Always, "decisions.allow_always"),
                (Choice::Once, "decisions.allow"),
            ]
            .map(|(choice, key)| AnswerButton {
                choice,
                label: t(key),
                enabled: self.sendable && !self.offline,
                tip: tip.clone(),
            })
            .into()
        } else {
            Vec::new()
        };
        Some(CardView {
            face,
            agent: d.agent.clone(),
            led: t("decisions.led"),
            age: d.age(now),
            headline: d.headline(),
            why: d.why.clone(),
            tool: d.tool.clone(),
            risk: d.risk.clone(),
            line: card.receipt(),
            status: (pending && self.offline).then(|| t("decisions.reconnecting")),
            buttons,
            focus: None,
            note: None,
            tool_label: None,
        })
    }
}
