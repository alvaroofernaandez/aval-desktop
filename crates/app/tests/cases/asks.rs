//! Host cases for agent asks (#14): a `ui.shown` form or a kind the app does
//! not know docks the #36 card, takes the keys, and answers through `ui.answer`.

use std::sync::{Arc, Mutex};

use super::*;
use aval_desktop_core::decisions::{Choice, Face};
use aval_desktop_core::dialogs::ask::Outcome;
use aval_desktop_protocol::types::UiListed;
use serde_json::{Value, json};

fn listed(id: &str, rev: u64, kind: &str, payload: Value) -> UiListed {
    UiListed {
        id: id.into(),
        kind: kind.into(),
        rev,
        payload,
        answered: false,
    }
}

fn form(rev: u64) -> UiListed {
    let fields = json!([
        {"name": "path", "label": "Carpeta", "type": "text"},
        {"name": "commit", "type": "bool"}
    ]);
    listed(
        "u2",
        rev,
        "form",
        json!({"title": "¿Dónde guardo el deck?", "fields": fields}),
    )
}

fn unknown(id: &str) -> UiListed {
    listed(
        id,
        1,
        "guard_ask",
        json!({"title": "borrar datos de Docker"}),
    )
}

type Sent = Arc<Mutex<Vec<(String, u64, Value)>>>;

fn answering(cx: &mut VisualTestAppContext, frame: &Entity<FrameView>, outcome: Outcome) -> Sent {
    let sent: Sent = Arc::default();
    let log = sent.clone();
    frame.update(cx, |v, _| {
        v.set_ask_answerer(Arc::new(move |id: &str, rev: u64, answer: &Value| {
            log.lock().unwrap().push((id.into(), rev, answer.clone()));
            outcome
        }))
    });
    sent
}

fn labels(cx: &VisualTestAppContext, frame: &Entity<FrameView>) -> Vec<String> {
    let card = frame.read_with(cx, |v, _| v.ask_card()).unwrap();
    card.buttons.into_iter().map(|b| b.label).collect()
}

pub fn an_unknown_ask_docks_with_the_focus_on_no_permitir() {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, cx| v.on_ui_shown(unknown("u3"), cx));
    cx.run_until_parked();
    assert_eq!(labels(&cx, &frame), ["No permitir", "Ver detalles"]);
    let card = frame.read_with(&cx, |v, _| v.ask_card()).unwrap();
    assert_eq!(card.focus, Some(Choice::Deny));
    let focused = window
        .update(&mut cx, |v, window, _| v.ask_focused(window))
        .unwrap();
    assert!(focused, "the card takes the keys");
    assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 1);
}

pub fn esc_denies_an_ask_and_sends_nothing() {
    let (mut cx, window, frame) = open();
    let sent = answering(&mut cx, &frame, Outcome::Done);
    frame.update(&mut cx, |v, cx| v.on_ui_shown(unknown("u3"), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    let card = frame.read_with(&cx, |v, _| v.ask_card()).unwrap();
    assert_eq!(card.face, Face::Receipt { ok: false });
    assert_eq!(card.line.as_deref(), Some("No permitido"));
    assert!(sent.lock().unwrap().is_empty());
    assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 0);
}

pub fn a_form_answers_what_was_typed_through_ui_answer() {
    let (mut cx, window, frame) = open();
    let sent = answering(&mut cx, &frame, Outcome::Done);
    frame.update(&mut cx, |v, cx| v.on_ui_shown(form(1), cx));
    cx.run_until_parked();
    assert_eq!(labels(&cx, &frame), ["Cancelar", "Enviar respuesta"]);
    cx.simulate_keystrokes(window.into(), "d o c s tab space enter");
    cx.run_until_parked();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(
        sent,
        [("u2".into(), 1, json!({"path": "docs", "commit": true}))]
    );
    let card = frame.read_with(&cx, |v, _| v.ask_card()).unwrap();
    assert_eq!(card.face, Face::Receipt { ok: true });
    assert_eq!(card.line.as_deref(), Some("Respuesta enviada"));
}

pub fn a_newer_revision_says_the_question_changed_and_keeps_the_text() {
    let (mut cx, window, frame) = open();
    let sent = answering(&mut cx, &frame, Outcome::Done);
    frame.update(&mut cx, |v, cx| v.on_ui_shown(form(1), cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(window.into(), "x");
    frame.update(&mut cx, |v, cx| v.on_ui_shown(form(2), cx));
    cx.run_until_parked();
    let card = frame.read_with(&cx, |v, _| v.ask_card()).unwrap();
    assert_eq!(
        card.line.as_deref(),
        Some("Ha cambiado la pregunta; responde otra vez")
    );
    frame.update(&mut cx, |v, cx| v.ask_press(Choice::Once, cx));
    cx.run_until_parked();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent[0].1, 2, "the answer goes to the newer revision");
    assert_eq!(sent[0].2["path"], json!("x"));
}

pub fn two_asks_show_the_oldest_and_count_both() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(form(1), cx);
        v.on_ui_shown(unknown("u3"), cx);
    });
    cx.run_until_parked();
    let card = frame.read_with(&cx, |v, _| v.ask_card()).unwrap();
    assert_eq!(card.headline, "¿Dónde guardo el deck?");
    assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 2);
    frame.update(&mut cx, |v, cx| v.ask_press(Choice::Deny, cx));
    let card = frame.read_with(&cx, |v, _| v.ask_card()).unwrap();
    assert_eq!(
        card.headline, "borrar datos de Docker",
        "a cancelled form closes"
    );
    assert_eq!(frame.read_with(&cx, |v, _| v.model.titlebar.decisions), 1);
}

pub fn a_checklist_is_not_an_ask() {
    let (mut cx, _window, frame) = open();
    let items = json!([{"id": "a", "text": "Leer"}]);
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(
            listed("p1", 1, "checklist", json!({"title": "T", "items": items})),
            cx,
        )
    });
    assert!(frame.read_with(&cx, |v, _| v.ask_card()).is_none());
}
