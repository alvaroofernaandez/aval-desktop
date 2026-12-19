use aval_desktop_core::conversation::wire;
use aval_desktop_core::conversation::*;
use serde_json::json;

fn tool_call(k: &str, title: &str) -> Option<Update> {
    wire::update(
        &json!({"update": {"sessionUpdate": "tool_call", "toolCallId": "x", "title": title, "kind": k}}),
    )
}

#[test]
fn an_unknown_kind_is_ignored() {
    assert_eq!(
        wire::update(&json!({"update": {"sessionUpdate": "brand_new_thing", "x": 1}})),
        None
    );
}

#[test]
fn kinds_and_the_github_title_map_to_step_kinds() {
    let Some(Update::Call(c)) = tool_call("fetch", "x") else {
        panic!()
    };
    assert_eq!(c.kind, StepKind::Fetch);
    let Some(Update::Call(c)) = tool_call("other", "GitHub: list PRs") else {
        panic!()
    };
    assert_eq!(c.kind, StepKind::Github);
}

#[test]
fn an_edit_with_a_diff_carries_it_and_a_parent_is_read_in_one_place() {
    let u = wire::update(
        &json!({"update": {"sessionUpdate": "tool_call", "toolCallId": "e", "title": "t", "kind": "edit",
        "content": [{"type": "diff", "path": "a.rs", "oldText": "x", "newText": "y"}],
        "_meta": {"claudeCode": {"parentToolUseId": "task1"}}}}),
    );
    let Some(Update::Call(c)) = u else { panic!() };
    assert_eq!(c.diff.map(|d| d.path), Some("a.rs".into()));
    assert_eq!(c.parent.as_deref(), Some("task1"));
}

#[test]
fn plan_commands_mode_and_usage_parse() {
    let u = |v| wire::update(&json!({"update": v}));
    let plan = u(
        json!({"sessionUpdate": "plan", "entries": [{"content": "a", "priority": "high", "status": "completed"}]}),
    );
    assert_eq!(
        plan,
        Some(Update::Plan(vec![PlanEntry {
            text: "a".into(),
            high: true,
            done: true
        }]))
    );
    let cmds = u(
        json!({"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "plan", "description": "Plan the work"}]}),
    );
    let plan = SlashCommand {
        name: "plan".into(),
        description: "Plan the work".into(),
    };
    assert_eq!(cmds, Some(Update::Commands(vec![plan])));
    assert_eq!(
        u(json!({"sessionUpdate": "current_mode_update", "currentModeId": "code"})),
        Some(Update::Mode("code".into()))
    );
    assert_eq!(
        u(json!({"sessionUpdate": "usage_update", "used": 5, "size": 100})),
        Some(Update::Usage {
            used: 5,
            size: 100,
            cost_cents: None
        })
    );
}

#[test]
fn a_usage_update_in_dollars_carries_its_cost_in_cents() {
    let usd = json!({"sessionUpdate": "usage_update", "used": 5, "size": 100, "cost": {"amount": 0.42, "currency": "USD"}});
    let eur = json!({"sessionUpdate": "usage_update", "used": 5, "size": 100, "cost": {"amount": 0.42, "currency": "EUR"}});
    let cost = |v| match wire::update(&json!({"update": v})) {
        Some(Update::Usage { cost_cents, .. }) => cost_cents,
        other => panic!("not usage: {other:?}"),
    };
    assert_eq!(cost(usd), Some(42));
    assert_eq!(cost(eur), None);
}

#[test]
fn session_new_modes_become_an_update() {
    let result = json!({"sessionId": "s1", "modes": {"currentModeId": "default", "availableModes": [
        {"id": "default", "name": "Preguntar antes"}, {"id": "plan", "name": "Plan", "description": "x"}]}});
    let mode = |id: &str, name: &str| Mode {
        id: id.into(),
        name: name.into(),
    };
    assert_eq!(
        wire::modes(&result),
        Some(Update::Modes {
            available: vec![mode("default", "Preguntar antes"), mode("plan", "Plan")],
            current: Some("default".into()),
        })
    );
    assert_eq!(wire::modes(&json!({"sessionId": "s1"})), None);
}
