use aval_desktop_core::checklist::*;
use serde_json::json;

fn payload(done: &[bool]) -> serde_json::Value {
    let items: Vec<_> = done
        .iter()
        .enumerate()
        .map(|(i, d)| json!({"id": format!("s{i}"), "text": format!("Paso {i}"), "done": d}))
        .collect();
    json!({"title": "Reintentos", "items": items})
}

fn panel(done: &[bool]) -> Panel {
    Panel::shown("u1", 1, &payload(done), 100).unwrap()
}

#[test]
fn a_payload_renders_each_step_with_its_state() {
    let p = panel(&[true, false, true]);
    let steps: Vec<(&str, bool)> = p.items().map(|i| (i.text.as_str(), i.ticked)).collect();
    assert_eq!(
        steps,
        [("Paso 0", true), ("Paso 1", false), ("Paso 2", true)]
    );
    assert_eq!(p.title(), "Reintentos: 2 de 3 hechos");
}

#[test]
fn a_bad_payload_is_not_a_panel() {
    assert!(Panel::shown("u1", 1, &json!({"title": "x"}), 0).is_none());
    assert!(Panel::shown("u1", 1, &json!("no"), 0).is_none());
    let no_id = json!({"title": "x", "items": [{"text": "a"}]});
    assert!(Panel::shown("u1", 1, &no_id, 0).is_none());
}

#[test]
fn ticking_changes_the_draft_and_the_answer_lists_the_ticked_ids() {
    let mut p = panel(&[true, false, false]);
    p.toggle("s2");
    p.toggle("s0");
    p.toggle("nope");
    assert_eq!(p.title(), "Reintentos: 1 de 3 hechos");
    let a = p.answer().unwrap();
    assert_eq!((a.id.as_str(), a.rev), ("u1", 1));
    assert_eq!(a.answer, json!({"ticked": ["s2"]}));
}

#[test]
fn ticked_answer_is_sent_with_rev() {
    let mut p = Panel::shown("u9", 4, &payload(&[false, false]), 0).unwrap();
    p.toggle("s1");
    let a = p.answer().unwrap();
    assert_eq!((a.id.as_str(), a.rev), ("u9", 4));
    assert_eq!(a.answer, json!({"ticked": ["s1"]}));
    p.sent();
    assert_eq!(p.state(), State::Sent);
    assert!(p.answer().is_none(), "one answer per revision");
}

#[test]
fn a_step_the_agent_completes_is_ticked_without_a_draft_lost() {
    let mut p = panel(&[false, false]);
    p.shown_again(2, &payload(&[true, false]), 110);
    assert_eq!(p.rev(), 2);
    assert!(p.items().next().unwrap().ticked);
    assert_eq!(p.state(), State::Open);
    assert_eq!(p.notice(), None);
}

#[test]
fn a_new_revision_over_a_draft_drops_it_and_says_so() {
    let mut p = panel(&[false, false]);
    p.toggle("s1");
    p.shown_again(2, &payload(&[true, false]), 110);
    assert_eq!(
        p.notice().as_deref(),
        Some("El agente ha cambiado esta pregunta. Tu borrador anterior no se envió.")
    );
    assert_eq!(p.state(), State::Open, "the new question can be answered");
    assert_eq!(p.answer().unwrap().rev, 2);
    let ticked: Vec<bool> = p.items().map(|i| i.ticked).collect();
    assert_eq!(ticked, [true, false]);
}

#[test]
fn outcomes_close_the_panel_with_their_line() {
    let line = |o| {
        let mut p = panel(&[false]);
        p.sent();
        p.outcome(o);
        (p.state(), p.notice())
    };
    assert_eq!(line(Outcome::Done), (State::Answered, None));
    assert_eq!(
        line(Outcome::Taken),
        (State::Closed, Some("Respondida en otra ventana".into()))
    );
    assert_eq!(
        line(Outcome::Offline),
        (State::Open, Some("No se puede conectar con aval".into()))
    );
    assert_eq!(line(Outcome::Gone).0, State::Closed);
}

#[test]
fn no_answer_in_five_minutes_closes_it() {
    let mut p = panel(&[false]);
    p.tick(100 + 299);
    assert_eq!(p.state(), State::Open);
    p.tick(100 + 300);
    assert_eq!(p.state(), State::Closed);
    assert_eq!(p.notice().as_deref(), Some("Sin respuesta a los 5 min"));
}

#[test]
fn a_panel_listed_as_answered_was_already_answered() {
    let mut p = panel(&[false]);
    p.listed_answered();
    assert_eq!(p.state(), State::Closed);
    assert_eq!(p.notice().as_deref(), Some("Ya estaba respondida"));
}

#[test]
fn panels_keep_creation_order_and_replace_by_id() {
    let mut set = Panels::default();
    set.show("u1", 1, "checklist", &payload(&[false]), 0);
    set.show("u2", 1, "form", &payload(&[false]), 0);
    set.show("u3", 1, "checklist", &payload(&[false]), 0);
    set.show("u1", 2, "checklist", &payload(&[true]), 5);
    let ids: Vec<&str> = set.iter().map(|p| p.id()).collect();
    assert_eq!(ids, ["u1", "u3"], "other kinds are not checklists");
    assert_eq!(set.get("u1").unwrap().rev(), 2);
}

#[test]
fn a_stale_answer_is_dropped_and_the_newer_revision_shown() {
    let mut p = panel(&[false, false]);
    p.toggle("s0");
    p.sent();
    p.outcome(Outcome::Stale);
    assert_eq!(p.state(), State::Open, "the newer question can be answered");
    assert_eq!(
        p.notice().as_deref(),
        Some("El agente ha cambiado esta pregunta. Tu borrador anterior no se envió.")
    );
    let ticked: Vec<bool> = p.items().map(|i| i.ticked).collect();
    assert_eq!(ticked, [false, false], "the draft is gone");
}

#[test]
fn ui_ls_brings_the_panels_and_their_answered_flag() {
    let mut set = Panels::default();
    set.listed("u1", 3, "checklist", &payload(&[false]), false, 0);
    set.listed("u2", 1, "checklist", &payload(&[true]), true, 0);
    set.listed("u3", 1, "confirm", &payload(&[true]), false, 0);
    assert_eq!(set.get("u1").unwrap().state(), State::Open);
    assert_eq!(set.get("u2").unwrap().state(), State::Closed);
    assert!(set.get("u3").is_none());
}
