//! `session/request_permission`: the docked card's model and its answer.
//! Hypothesis in aval's `docs/acp-conversation.md` (no real agent has asked
//! yet); the shapes are read in `from_request` and `result` only.

use serde_json::{Value, json};

use super::{Item, Led, Transcript};
use crate::i18n::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Once,
    Always,
    Deny,
    /// No board button: a text link, shown only if the agent sends it.
    DenyAlways,
    /// Esc, or the turn was cancelled.
    Cancelled,
}

impl Choice {
    fn kind(self) -> &'static str {
        match self {
            Choice::Once => "allow_once",
            Choice::Always => "allow_always",
            Choice::Deny => "reject_once",
            Choice::DenyAlways => "reject_always",
            Choice::Cancelled => "",
        }
    }

    pub fn label(self) -> String {
        t(match self {
            Choice::Once => "conversation.permission.once",
            Choice::Always => "conversation.permission.always",
            Choice::Deny => "conversation.permission.deny",
            Choice::DenyAlways => "conversation.permission.deny_always",
            Choice::Cancelled => "conversation.permission.cancelled",
        })
    }

    /// The line the answer leaves in the transcript.
    pub fn receipt(self) -> String {
        t(match self {
            Choice::Once => "conversation.receipt.once",
            Choice::Always => "conversation.receipt.always",
            Choice::Deny | Choice::DenyAlways => "conversation.receipt.deny",
            Choice::Cancelled => "conversation.receipt.cancelled",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Permission {
    /// The agent's request id, echoed in the answer.
    pub request_id: Value,
    pub call_id: String,
    pub title: String,
    options: Vec<(String, String)>,
}

impl Permission {
    pub fn from_request(id: &Value, params: &Value) -> Option<Permission> {
        let text = |v: &Value, k: &str| v.get(k)?.as_str().map(str::to_string);
        let options = params["options"]
            .as_array()?
            .iter()
            .filter_map(|o| Some((text(o, "optionId")?, text(o, "kind")?)))
            .collect();
        Some(Permission {
            request_id: id.clone(),
            call_id: text(&params["toolCall"], "toolCallId")?,
            title: text(&params["toolCall"], "title").unwrap_or_default(),
            options,
        })
    }

    fn offers(&self, choice: Choice) -> bool {
        self.options.iter().any(|(_, k)| k == choice.kind())
    }

    /// The board's buttons in order; "always" is hidden when not offered.
    pub fn buttons(&self) -> Vec<Choice> {
        [Choice::Once, Choice::Always, Choice::Deny]
            .into_iter()
            .filter(|c| *c != Choice::Always || self.offers(*c))
            .collect()
    }

    pub fn link(&self) -> Option<Choice> {
        self.offers(Choice::DenyAlways)
            .then_some(Choice::DenyAlways)
    }

    /// Focus starts on the destructive-safe button (design/copy.md).
    pub fn focus(&self) -> Choice {
        Choice::Deny
    }

    /// Keys 1, 2 and 3 answer.
    pub fn key(&self, key: char) -> Option<Choice> {
        let choice = match key {
            '1' => Choice::Once,
            '2' => Choice::Always,
            '3' => Choice::Deny,
            _ => return None,
        };
        self.buttons().contains(&choice).then_some(choice)
    }

    /// The `result` of the answer; `None` when the agent offered no such option.
    pub fn result(&self, choice: Choice) -> Option<Value> {
        if choice == Choice::Cancelled {
            return Some(json!({"outcome": {"outcome": "cancelled"}}));
        }
        let (id, _) = self.options.iter().find(|(_, k)| k == choice.kind())?;
        Some(json!({"outcome": {"outcome": "selected", "optionId": id}}))
    }
}

impl Transcript {
    /// The agent asks: the light waits.
    pub fn ask(&mut self, permission: Permission) {
        self.pending = Some(permission);
        self.led = Led::Waiting;
    }

    /// The person answers: a receipt line stays, and the agent gets
    /// `(request id, result)`. `None` if nothing was pending or the agent
    /// offered no such option (the card stays).
    pub fn answer(&mut self, choice: Choice) -> Option<(Value, Value)> {
        let result = self.pending.as_ref()?.result(choice)?;
        let p = self.pending.take()?;
        self.items.push(Item::Receipt(choice));
        self.led = if choice == Choice::Cancelled {
            Led::Done
        } else {
            Led::Tool
        };
        Some((p.request_id, result))
    }
}
