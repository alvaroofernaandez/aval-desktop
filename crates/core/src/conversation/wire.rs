//! The wire side of the conversation: ACP JSON to `Update`. Every shape here
//! is a hypothesis in aval's `docs/acp-conversation.md` (no real agent has
//! run a turn through `aval acp` yet). A capture that disagrees changes this
//! file, and the reducer next to it stays as it is.

use serde_json::Value;

use super::{
    Diff, Mode, PlanEntry, SlashCommand, StepKind, StepState, ToolCall, ToolPatch, Update,
};

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_string)
}

fn chunk(u: &Value) -> String {
    text(&u["content"], "text").unwrap_or_default()
}

fn kind(s: Option<&str>, title: &str) -> StepKind {
    match s {
        Some("read") => StepKind::Read,
        Some("edit") => StepKind::Edit,
        Some("search") => StepKind::Search,
        Some("execute") => StepKind::Execute,
        Some("fetch") => StepKind::Fetch,
        Some("think") => StepKind::Think,
        Some("delete") => StepKind::Delete,
        Some("move") => StepKind::Move,
        // hypothesis: the profile does not say how a GitHub tool is told apart.
        _ if title.to_lowercase().contains("github") => StepKind::Github,
        _ => StepKind::Other,
    }
}

fn state(s: &str) -> StepState {
    match s {
        "in_progress" => StepState::Working,
        "completed" => StepState::Done,
        "failed" => StepState::Failed,
        _ => StepState::Pending,
    }
}

fn diff(u: &Value) -> Option<Diff> {
    let d = u["content"]
        .as_array()?
        .iter()
        .find(|c| c["type"] == "diff")?;
    Some(Diff {
        path: text(d, "path")?,
        old: text(d, "oldText").unwrap_or_default(),
        new: text(d, "newText").unwrap_or_default(),
    })
}

/// The tool call this one is nested under. One function, so a profile that
/// settles on another field (or the subagents RFD) is one edit.
pub fn parent_of(call: &Value) -> Option<String> {
    text(&call["_meta"]["claudeCode"], "parentToolUseId")
}

/// What a helper's call was asked. hypothesis: its place in `rawInput`.
fn prompt(call: &Value) -> Option<String> {
    text(&call["rawInput"], "prompt")
}

/// The text blocks of a call's content, one under the other.
fn result(call: &Value) -> Option<String> {
    let blocks = call["content"].as_array()?.iter();
    let texts: Vec<&str> = blocks
        .filter_map(|c| c["content"]["text"].as_str())
        .collect();
    (!texts.is_empty()).then(|| texts.join("\n"))
}

/// The `params` of a `session/update` notification; an unknown kind is `None`.
pub fn update(params: &Value) -> Option<Update> {
    let u = &params["update"];
    Some(match u["sessionUpdate"].as_str()? {
        "user_message_chunk" => Update::User(chunk(u)),
        "agent_message_chunk" => Update::Answer(chunk(u)),
        "agent_thought_chunk" => Update::Thought(chunk(u)),
        "tool_call" => {
            let title = text(u, "title").unwrap_or_default();
            Update::Call(ToolCall {
                id: text(u, "toolCallId")?,
                kind: kind(u["kind"].as_str(), &title),
                state: state(u["status"].as_str().unwrap_or("pending")),
                diff: diff(u),
                parent: parent_of(u),
                prompt: prompt(u),
                result: result(u),
                title,
            })
        }
        "tool_call_update" => Update::Patch(ToolPatch {
            id: text(u, "toolCallId")?,
            title: text(u, "title"),
            state: u["status"].as_str().map(state),
            diff: diff(u),
            prompt: prompt(u),
            result: result(u),
        }),
        "plan" => Update::Plan(
            u["entries"]
                .as_array()?
                .iter()
                .map(|e| PlanEntry {
                    text: text(e, "content").unwrap_or_default(),
                    high: e["priority"] == "high",
                    done: e["status"] == "completed",
                })
                .collect(),
        ),
        "available_commands_update" => Update::Commands(
            u["availableCommands"]
                .as_array()?
                .iter()
                .filter_map(|c| {
                    Some(SlashCommand {
                        name: text(c, "name")?,
                        description: text(c, "description").unwrap_or_default(),
                    })
                })
                .collect(),
        ),
        "current_mode_update" => Update::Mode(text(u, "currentModeId")?),
        "usage_update" => Update::Usage {
            used: u["used"].as_u64()?,
            size: u["size"].as_u64()?,
            cost_cents: cost_cents(&u["cost"]),
        },
        _ => return None,
    })
}

/// The modes of a `session/new` result; `None` when the agent lists none.
pub fn modes(result: &Value) -> Option<Update> {
    let m = &result["modes"];
    let available: Vec<Mode> = m["availableModes"]
        .as_array()?
        .iter()
        .filter_map(|e| {
            Some(Mode {
                id: text(e, "id")?,
                name: text(e, "name")?,
            })
        })
        .collect();
    (!available.is_empty()).then(|| Update::Modes {
        available,
        current: text(m, "currentModeId"),
    })
}

/// The spend of a `usage_update`, in cents; only dollars are shown.
fn cost_cents(cost: &Value) -> Option<u64> {
    let amount = cost["amount"].as_f64().filter(|a| *a >= 0.0)?;
    (cost["currency"] == "USD").then(|| (amount * 100.0).round() as u64)
}
