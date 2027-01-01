//! What a turn leaves behind: the footer, the notices and the state light.

use std::collections::BTreeSet;

use serde_json::Value;

use super::{Item, Step, StepKind, StepState, Transcript, Update};
use crate::i18n::{t, t_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
}

/// The state light of a conversation, derived from ACP traffic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Led {
    #[default]
    Idle,
    Thinking,
    Tool,
    Waiting,
    Done,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footer {
    pub files: usize,
    pub added: usize,
    pub removed: usize,
    pub elapsed_ms: u64,
}

fn plural(base: &str, n: usize) -> String {
    let key = format!("{base}.{}", if n == 1 { "one" } else { "other" });
    t_with(&key, &[("n", &n.to_string())])
}

impl Footer {
    pub fn title(&self) -> String {
        match self.files {
            0 => t("conversation.footer.none"),
            n => plural("conversation.footer.changed", n),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    Stopped {
        secs: u64,
    },
    MaxTokens,
    Refused,
    /// How a rate limit is told apart is not in the profile (hypothesis).
    RateLimited {
        secs: u64,
    },
    AgentClosed {
        agent: String,
    },
    Timeout,
    NotInstalled,
    /// The agent cannot load sessions, or refused this one.
    NotResumed {
        agent: String,
    },
}

impl Notice {
    pub fn text(&self) -> String {
        let n = |key: &str, n: u64| t_with(key, &[("n", &n.to_string())]);
        match self {
            Notice::Stopped { secs } => n("conversation.notice.stopped", *secs),
            Notice::MaxTokens => t("conversation.notice.max_tokens"),
            Notice::Refused => t("conversation.notice.refused"),
            Notice::RateLimited { secs } => n("conversation.notice.rate_limited", *secs),
            Notice::AgentClosed { agent } => {
                t_with("conversation.notice.closed", &[("agent", agent)])
            }
            Notice::Timeout => t("conversation.notice.timeout"),
            Notice::NotInstalled => t("conversation.notice.not_installed"),
            Notice::NotResumed { agent } => {
                t_with("conversation.notice.not_resumed", &[("agent", agent)])
            }
        }
    }

    pub fn actions(&self) -> Vec<String> {
        let keys: &[&str] = match self {
            Notice::MaxTokens => &["conversation.notice.max_tokens.continue"],
            Notice::RateLimited { .. } => &["conversation.notice.rate_limited.retry"],
            Notice::AgentClosed { .. } | Notice::NotInstalled => &[
                "conversation.notice.closed.details",
                "conversation.notice.closed.retry",
            ],
            _ => &[],
        };
        keys.iter().map(|k| t(k)).collect()
    }
}

/// "42 s", "1 min 48 s".
pub fn duration(ms: u64) -> String {
    let secs = ms / 1000;
    if secs < 60 {
        return t_with("conversation.duration.s", &[("n", &secs.to_string())]);
    }
    let (m, s) = ((secs / 60).to_string(), (secs % 60).to_string());
    t_with("conversation.duration.min", &[("m", &m), ("s", &s)])
}

/// "Leyó 2 archivos · Buscó 1 vez" for a folded run of steps.
pub fn group_summary(steps: &[&Step]) -> String {
    let mut counts: Vec<(StepKind, usize)> = Vec::new();
    for s in steps {
        match counts.iter_mut().find(|(k, _)| *k == s.call.kind) {
            Some((_, n)) => *n += 1,
            None => counts.push((s.call.kind, 1)),
        }
    }
    let part = |kind: StepKind, n: usize| match kind {
        StepKind::Read | StepKind::Search | StepKind::Edit | StepKind::Execute => {
            plural(&format!("conversation.group.{}", kind_key(kind)), n)
        }
        other => {
            let label = t(&format!("conversation.kind.{}", kind_key(other)));
            t_with(
                "conversation.group.kind",
                &[("kind", &label), ("n", &n.to_string())],
            )
        }
    };
    counts
        .into_iter()
        .map(|(k, n)| part(k, n))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The catalog key of a kind: `conversation.kind.<this>`.
pub fn kind_key(kind: StepKind) -> &'static str {
    match kind {
        StepKind::Read => "read",
        StepKind::Edit => "edit",
        StepKind::Search => "search",
        StepKind::Execute => "execute",
        StepKind::Fetch => "fetch",
        StepKind::Think => "think",
        StepKind::Delete => "delete",
        StepKind::Move => "move",
        StepKind::Github => "github",
        StepKind::Other => "other",
    }
}

impl Transcript {
    /// The person sends a message: a turn starts.
    pub fn submit(&mut self, text: String, now: u64) {
        self.items.push(Item::User(text));
        self.turn_from = self.items.len();
        self.turn_start = Some(now);
        self.led = Led::Thinking;
    }

    /// `session/prompt` answered with `reason`.
    pub fn finish(&mut self, reason: StopReason, now: u64) {
        let elapsed = now.saturating_sub(self.turn_start.unwrap_or(now));
        match reason {
            StopReason::EndTurn => {
                let footer = self.footer(elapsed);
                self.items.push(Item::Footer(footer));
                self.led = Led::Done;
            }
            StopReason::Cancelled => self.end_with(Notice::Stopped {
                secs: elapsed / 1000,
            }),
            StopReason::MaxTokens => self.end_with(Notice::MaxTokens),
            StopReason::Refusal => self.end_with(Notice::Refused),
            StopReason::MaxTurnRequests => self.led = Led::Done,
        }
        self.turn_start = None;
    }

    fn end_with(&mut self, notice: Notice) {
        self.items.push(Item::Notice(notice));
        self.led = Led::Done;
    }

    fn footer(&self, elapsed_ms: u64) -> Footer {
        let mut paths = BTreeSet::new();
        let (mut added, mut removed) = (0, 0);
        let cards = self.items[self.turn_from.min(self.items.len())..]
            .iter()
            .filter_map(|i| match i {
                Item::Step(s) => s.edit.as_ref(),
                _ => None,
            });
        for card in cards {
            paths.insert(card.path.as_str());
            added += card.added();
            removed += card.removed();
        }
        Footer {
            files: paths.len(),
            added,
            removed,
            elapsed_ms,
        }
    }

    /// The `aval acp` child ended.
    pub fn exited(&mut self, agent: &str, now: u64) {
        for item in &mut self.items {
            if let Item::Command(c) = item {
                c.stop(now);
            }
        }
        self.items.push(Item::Notice(Notice::AgentClosed {
            agent: agent.into(),
        }));
        self.led = Led::Error;
    }

    /// A loaded session has replayed its past: nothing is in progress.
    pub fn resumed(&mut self, now: u64) {
        self.fold_thought(now);
        self.led = Led::Idle;
    }

    /// The session could not be loaded; no agent is behind the box.
    pub fn not_resumed(&mut self, agent: &str) {
        self.items.push(Item::Notice(Notice::NotResumed {
            agent: agent.into(),
        }));
        self.led = Led::Error;
    }

    pub fn led(&self) -> Led {
        self.led
    }
}

/// Hypothesis: the `stopReason` of a `session/prompt` result (profile, Client to agent).
pub fn stop_reason(result: &Value) -> Option<StopReason> {
    Some(match result["stopReason"].as_str()? {
        "end_turn" => StopReason::EndTurn,
        "max_tokens" => StopReason::MaxTokens,
        "max_turn_requests" => StopReason::MaxTurnRequests,
        "refusal" => StopReason::Refusal,
        "cancelled" => StopReason::Cancelled,
        _ => return None,
    })
}

/// Thinking on thought chunks, tool on a step in progress; nothing else moves it.
pub(super) fn led_after(update: &Update, current: Led) -> Led {
    match update {
        Update::Thought(_) => Led::Thinking,
        Update::Call(c) if c.state == StepState::Working => Led::Tool,
        Update::Patch(p) if p.state == Some(StepState::Working) => Led::Tool,
        _ => current,
    }
}

/// "Pensando" while it runs, "Pensó 2 s" once the answer or a step folded it.
pub fn thought_label(started: u64, ended: Option<u64>) -> String {
    match ended {
        None => t("conversation.thought.live"),
        Some(end) => t_with(
            "conversation.thought.done",
            &[("time", &duration(end.saturating_sub(started)))],
        ),
    }
}

/// The time a folded run of steps took, in ms.
pub fn group_elapsed(steps: &[&Step]) -> u64 {
    steps
        .iter()
        .filter_map(|s| s.ended.map(|e| e.saturating_sub(s.started)))
        .sum()
}
