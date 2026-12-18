//! What a turn leaves behind: notices and the stop reason.

use serde_json::Value;

use crate::i18n::{t, t_with};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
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
