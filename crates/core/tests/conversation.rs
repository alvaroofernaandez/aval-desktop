use aval_desktop_core::conversation::wire;
use aval_desktop_core::conversation::*;
use serde_json::json;

fn call(id: &str, kind: &str, status: &str) -> serde_json::Value {
    json!({"update": {"sessionUpdate": "tool_call", "toolCallId": id, "title": id, "kind": kind, "status": status}})
}

fn feed(t: &mut Transcript, params: serde_json::Value, now: u64) {
    if let Some(u) = wire::update(&params) {
        t.apply(u, now);
    }
}

fn text(kind: &str, s: &str) -> serde_json::Value {
    json!({"update": {"sessionUpdate": kind, "content": {"type": "text", "text": s}}})
}

#[test]
fn groups_two_finished_steps() {
    let mut t = Transcript::default();
    feed(&mut t, call("a", "read", "completed"), 0);
    feed(&mut t, call("b", "search", "completed"), 10);
    assert!(matches!(t.lines().as_slice(), [Line::Group(g)] if g.len() == 2));
}

#[test]
fn one_finished_step_stays_alone_and_a_working_one_breaks_the_run() {
    let mut t = Transcript::default();
    feed(&mut t, call("a", "read", "completed"), 0);
    assert!(matches!(t.lines().as_slice(), [Line::Item(Item::Step(_))]));
    feed(&mut t, call("b", "read", "in_progress"), 1);
    feed(&mut t, call("c", "read", "completed"), 2);
    feed(&mut t, call("d", "read", "completed"), 3);
    let lines = t.lines();
    assert!(matches!(&lines[..], [Line::Item(_), Line::Item(_), Line::Group(g)] if g.len() == 2));
}

#[test]
fn an_update_finishes_a_step_and_stamps_its_end() {
    let mut t = Transcript::default();
    feed(&mut t, call("a", "execute", "in_progress"), 100);
    feed(
        &mut t,
        json!({"update": {"sessionUpdate": "tool_call_update", "toolCallId": "a", "status": "completed"}}),
        350,
    );
    let Item::Step(s) = &t.items()[0] else {
        panic!()
    };
    assert_eq!(
        (s.call.state, s.started, s.ended),
        (StepState::Done, 100, Some(350))
    );
}

#[test]
fn message_chunks_join_and_a_thought_folds_when_the_answer_starts() {
    let mut t = Transcript::default();
    feed(&mut t, text("agent_thought_chunk", "hm"), 1000);
    feed(&mut t, text("agent_thought_chunk", "m"), 1500);
    feed(&mut t, text("agent_message_chunk", "Ho"), 3000);
    feed(&mut t, text("agent_message_chunk", "la"), 3100);
    assert_eq!(
        t.items(),
        &[
            Item::Thought {
                text: "hmm".into(),
                started: 1000,
                ended: Some(3000)
            },
            Item::Answer("Hola".into()),
        ]
    );
}

#[test]
fn a_user_chunk_is_a_user_item() {
    let mut t = Transcript::default();
    feed(&mut t, text("user_message_chunk", "hola"), 0);
    assert_eq!(t.items(), &[Item::User("hola".into())]);
}

#[test]
fn plan_commands_mode_and_usage_are_state_not_items() {
    let mut t = Transcript::default();
    feed(
        &mut t,
        json!({"update": {"sessionUpdate": "plan", "entries": [
        {"content": "a", "priority": "high", "status": "completed"},
        {"content": "b", "priority": "low", "status": "pending"}]}}),
        0,
    );
    feed(
        &mut t,
        json!({"update": {"sessionUpdate": "available_commands_update", "availableCommands": [{"name": "plan"}]}}),
        0,
    );
    feed(
        &mut t,
        json!({"update": {"sessionUpdate": "current_mode_update", "currentModeId": "code"}}),
        0,
    );
    feed(
        &mut t,
        json!({"update": {"sessionUpdate": "usage_update", "used": 5, "size": 100}}),
        0,
    );
    assert!(t.items().is_empty());
    assert_eq!(
        (t.plan.len(), t.plan[0].high, t.plan[0].done),
        (2, true, true)
    );
    assert_eq!(t.commands.len(), 1);
    assert_eq!(t.commands[0].name, "plan");
    assert_eq!((t.mode.as_deref(), t.usage), (Some("code"), Some((5, 100))));
}

#[test]
fn an_unknown_kind_is_ignored() {
    let mut t = Transcript::default();
    feed(
        &mut t,
        json!({"update": {"sessionUpdate": "brand_new_thing", "x": 1}}),
        0,
    );
    assert!(t.items().is_empty());
}
