use aval_desktop_core::conversation::*;
use serde_json::{Value, json};

fn request(kinds: &[&str]) -> Permission {
    let options: Vec<Value> = kinds
        .iter()
        .map(|k| json!({"optionId": format!("id-{k}"), "name": k, "kind": k}))
        .collect();
    Permission::from_request(
        &json!(100),
        &json!({"sessionId": "s", "toolCall": {"toolCallId": "t1", "title": "Ejecutar los tests"}, "options": options}),
    )
    .unwrap()
}

const ALL: [&str; 3] = ["allow_once", "allow_always", "reject_once"];

#[test]
fn each_button_returns_its_option_id() {
    let p = request(&ALL);
    for (choice, id) in [
        (Choice::Once, "id-allow_once"),
        (Choice::Always, "id-allow_always"),
        (Choice::Deny, "id-reject_once"),
    ] {
        assert_eq!(
            p.result(choice),
            Some(json!({"outcome": {"outcome": "selected", "optionId": id}}))
        );
    }
}

#[test]
fn a_missing_allow_always_hides_the_second_button_and_its_key() {
    let p = request(&["allow_once", "reject_once"]);
    assert_eq!(p.buttons(), [Choice::Once, Choice::Deny]);
    assert_eq!(p.key('2'), None);
    assert_eq!(request(&ALL).key('2'), Some(Choice::Always));
}

#[test]
fn reject_always_is_a_link_only_when_the_agent_sends_it() {
    assert_eq!(request(&ALL).link(), None);
    assert_eq!(request(&["reject_always"]).link(), Some(Choice::DenyAlways));
}

#[test]
fn focus_starts_on_deny_and_keys_map_one_two_three() {
    let p = request(&ALL);
    assert_eq!(p.focus(), Choice::Deny);
    assert_eq!(
        [p.key('1'), p.key('3'), p.key('x')],
        [Some(Choice::Once), Some(Choice::Deny), None]
    );
}

#[test]
fn escape_answers_cancelled_and_leaves_the_stopped_receipt() {
    let mut t = Transcript::default();
    t.ask(request(&ALL));
    assert_eq!(t.led(), Led::Waiting);
    let (id, result) = t.answer(Choice::Cancelled).unwrap();
    assert_eq!(
        (id, result),
        (json!(100), json!({"outcome": {"outcome": "cancelled"}}))
    );
    assert_eq!(t.items().last(), Some(&Item::Receipt(Choice::Cancelled)));
    assert_eq!(Choice::Cancelled.receipt(), "Detenido antes de responder");
    assert!(t.pending.is_none());
}

#[test]
fn an_answer_leaves_a_receipt_and_the_light_moves_on() {
    let mut t = Transcript::default();
    t.ask(request(&ALL));
    assert!(t.answer(Choice::Always).is_some());
    assert_eq!(
        Choice::Always.receipt(),
        "Permitido siempre en esta carpeta"
    );
    assert_ne!(t.led(), Led::Waiting);
    assert!(t.answer(Choice::Once).is_none(), "nothing left to answer");
}

#[test]
fn an_option_the_agent_did_not_offer_keeps_the_card() {
    let mut t = Transcript::default();
    t.ask(request(&["allow_once"]));
    assert!(t.answer(Choice::Deny).is_none());
    assert!(t.pending.is_some());
}
