//! Host cases for the agent's checklist panel (#11, view B): what core shows
//! is drawn beside the panes, the person ticks and sends, stale answers say so.

use std::sync::{Arc, Mutex};

use super::*;
use aval_desktop_core::checklist::{Answer, Outcome};
use aval_desktop_protocol::types::UiListed;
use serde_json::json;

fn shown(rev: u64, items: serde_json::Value) -> UiListed {
    UiListed {
        id: "p1".into(),
        kind: "checklist".into(),
        rev,
        payload: json!({"title": "Reintentos", "items": items}),
        answered: false,
    }
}

fn two() -> serde_json::Value {
    json!([{"id": "a", "text": "Leer", "done": true}, {"id": "b", "text": "Probar"}])
}

/// The open panel as (title, ticked ids, notice).
fn panel(
    cx: &VisualTestAppContext,
    frame: &Entity<FrameView>,
) -> Option<(String, Vec<String>, Option<String>)> {
    frame.read_with(cx, |v, _| {
        v.checklist().map(|p| {
            let ticked = p
                .items()
                .filter(|i| i.ticked)
                .map(|i| i.id.clone())
                .collect();
            (p.title(), ticked, p.notice())
        })
    })
}

fn answering(
    cx: &mut VisualTestAppContext,
    frame: &Entity<FrameView>,
    outcome: Outcome,
) -> Arc<Mutex<Vec<Answer>>> {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let log = sent.clone();
    frame.update(cx, |v, _| {
        v.set_checklist_answerer(Arc::new(move |a: &Answer| {
            log.lock().unwrap().push(a.clone());
            outcome
        }))
    });
    sent
}

pub fn a_shown_checklist_is_drawn_and_a_tick_counts() {
    let (mut cx, _window, frame) = open();
    assert_eq!(panel(&cx, &frame), None);
    frame.update(&mut cx, |v, cx| v.on_ui_shown(shown(1, two()), cx));
    assert_eq!(
        panel(&cx, &frame),
        Some(("Reintentos: 1 de 2 hechos".into(), vec!["a".into()], None))
    );
    frame.update(&mut cx, |v, cx| v.checklist_toggle("b", cx));
    assert_eq!(panel(&cx, &frame).unwrap().0, "Reintentos: 2 de 2 hechos");
}

pub fn sending_answers_the_ticked_ids_and_closes_the_panel() {
    let (mut cx, _window, frame) = open();
    let sent = answering(&mut cx, &frame, Outcome::Done);
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(shown(3, two()), cx);
        v.checklist_toggle("b", cx);
        v.checklist_send(cx);
    });
    cx.run_until_parked();
    let sent = sent.lock().unwrap().clone();
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].id.as_str(), sent[0].rev), ("p1", 3));
    assert_eq!(sent[0].answer, json!({"ticked": ["a", "b"]}));
    assert_eq!(panel(&cx, &frame), None, "an answered panel is not drawn");
}

pub fn a_stale_answer_drops_the_draft_and_says_so() {
    let (mut cx, _window, frame) = open();
    answering(&mut cx, &frame, Outcome::Stale);
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(shown(1, two()), cx);
        v.checklist_toggle("b", cx);
        v.checklist_send(cx);
    });
    cx.run_until_parked();
    assert_eq!(
        panel(&cx, &frame),
        Some((
            "Reintentos: 1 de 2 hechos".into(),
            vec!["a".into()],
            Some("El agente ha cambiado esta pregunta. Tu borrador anterior no se envió.".into())
        ))
    );
}

pub fn skip_hides_the_panel_and_sends_nothing() {
    let (mut cx, _window, frame) = open();
    let sent = answering(&mut cx, &frame, Outcome::Done);
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(shown(1, two()), cx);
        v.checklist_skip(cx);
    });
    cx.run_until_parked();
    assert_eq!(panel(&cx, &frame), None);
    assert!(sent.lock().unwrap().is_empty());
}

pub fn a_newer_revision_after_skip_shows_again() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(shown(1, two()), cx);
        v.checklist_skip(cx);
        v.on_ui_shown(shown(2, two()), cx);
    });
    assert_eq!(panel(&cx, &frame).unwrap().0, "Reintentos: 1 de 2 hechos");
}

pub fn a_newer_revision_replaces_the_rows_live() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(shown(1, two()), cx);
        v.on_ui_shown(
            shown(2, json!([{"id": "a", "text": "Leer", "done": true}, {"id": "b", "text": "Probar", "done": true}])),
            cx,
        );
    });
    assert_eq!(panel(&cx, &frame).unwrap().0, "Reintentos: 2 de 2 hechos");
}

pub fn a_panel_listed_as_answered_says_so() {
    let (mut cx, _window, frame) = open();
    frame.update(&mut cx, |v, cx| {
        v.on_ui_shown(
            UiListed {
                answered: true,
                ..shown(1, two())
            },
            cx,
        )
    });
    assert_eq!(
        panel(&cx, &frame).unwrap().2.as_deref(),
        Some("Ya estaba respondida")
    );
}
