//! What an agent asks through core (`ui.shown`), as the #36 docked card
//! shows it, and the answer that goes back. Each ask maps its buttons onto
//! the card's three roles: `Once` primary, `Always` secondary, `Deny`
//! outlined.

use serde_json::Value;

use crate::decisions::{AnswerButton, CardView, Choice, Face};
use crate::i18n::{t, t_with};

/// What a button press asks the caller to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    /// Close the card; nothing goes back.
    Dismiss,
    /// Show or hide the payload of an unknown kind.
    Details,
}

#[derive(Clone, Debug)]
enum Body {
    Unknown { details: String, open: bool },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Open,
    Receipt(Choice),
}

#[derive(Clone, Debug)]
pub struct Ask {
    id: String,
    rev: u64,
    agent: String,
    headline: String,
    why: Option<String>,
    body: Body,
    state: State,
    since: u64,
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

/// A short, one-line view of a payload for "Ver detalles".
fn details(payload: &Value) -> String {
    let mut s = payload.to_string();
    if let Some((cut, _)) = s.char_indices().nth(240) {
        s.truncate(cut);
        s.push('…');
    }
    s
}

impl Ask {
    /// The ask of a `ui.shown` or `ui.ls` panel; `agent` names who is shown asking.
    /// A kind or payload this app does not know becomes the fallback card.
    pub fn shown(id: &str, rev: u64, _kind: &str, payload: &Value, agent: &str, now: u64) -> Ask {
        let body = Body::Unknown {
            details: details(payload),
            open: false,
        };
        Ask {
            id: id.into(),
            rev,
            agent: agent.into(),
            headline: text(payload, "title")
                .unwrap_or_else(|| t_with("decisions.waiting", &[("agent", agent)])),
            why: text(payload, "why"),
            body,
            state: State::Open,
            since: now,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn rev(&self) -> u64 {
        self.rev
    }

    /// Waiting for the person.
    pub fn pending(&self) -> bool {
        matches!(self.state, State::Open)
    }

    /// A press on the button of role `choice`; none when that button is not there.
    pub fn press(&mut self, choice: Choice) -> Option<Press> {
        if self.state != State::Open {
            return None;
        }
        match (&mut self.body, choice) {
            (Body::Unknown { open, .. }, Choice::Always) => {
                *open = !*open;
                Some(Press::Details)
            }
            (Body::Unknown { .. }, Choice::Deny) => {
                self.state = State::Receipt(Choice::Deny);
                Some(Press::Dismiss)
            }
            _ => None,
        }
    }

    /// Esc presses the `Deny` role.
    pub fn escape(&mut self) -> Option<Press> {
        self.press(Choice::Deny)
    }

    /// The `desktop.log` line: the kind and the outcome, nothing the person typed.
    pub fn log_line(&self) -> String {
        let kind = match self.body {
            Body::Unknown { .. } => "unknown",
        };
        let outcome = match self.state {
            State::Open => "open",
            State::Receipt(_) => "deny",
        };
        format!("ask kind={kind} outcome={outcome}")
    }

    fn buttons(&self) -> Vec<(Choice, String)> {
        let roles: Vec<(Choice, &str)> = match &self.body {
            Body::Unknown { .. } => vec![
                (Choice::Deny, "dialogs.ask.deny"),
                (Choice::Always, "dialogs.ask.details"),
            ],
        };
        roles.into_iter().map(|(c, key)| (c, t(key))).collect()
    }

    /// What the docked card shows now. `offline` is the link's state.
    pub fn card_view(&self, now: u64, offline: bool) -> CardView {
        let pending = self.state == State::Open;
        let (face, line, tool) = match (&self.body, self.state) {
            (_, State::Receipt(_)) => (
                Face::Receipt { ok: false },
                Some(t("dialogs.ask.receipt.deny")),
                None,
            ),
            (Body::Unknown { details, open }, State::Open) => {
                (Face::Pending, None, open.then(|| details.clone()))
            }
        };
        let buttons = if pending {
            self.buttons()
                .into_iter()
                .map(|(choice, label)| AnswerButton {
                    choice,
                    label,
                    enabled: !offline,
                    tip: None,
                })
                .collect()
        } else {
            Vec::new()
        };
        let minutes = now.saturating_sub(self.since) / 60;
        CardView {
            face,
            agent: self.agent.clone(),
            led: t("decisions.led"),
            age: t_with("decisions.age", &[("n", &minutes.to_string())]),
            headline: self.headline.clone(),
            why: self.why.clone(),
            tool,
            risk: None,
            line,
            status: (pending && offline).then(|| t("dialogs.ask.reconnecting")),
            buttons,
            focus: pending.then_some(Choice::Deny),
            note: None,
            tool_label: None,
        }
    }
}
