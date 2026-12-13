//! The checklist calls against the fake core.

use aval_desktop::features::checklist::link;
use aval_desktop_core::checklist::{Answer, Outcome, Panels, State};
use aval_desktop_protocol::fake::{FakeCore, Script};
use serde_json::json;

const HELLO: &str = r#"{"recv": {"id": "@h", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@h", "result": {"version": 1}}}
"#;

fn core(dir: &std::path::Path, lines: &str) -> FakeCore {
    let text = format!("{HELLO}{lines}");
    FakeCore::serve(dir, vec![Script::parse("checklist", &text).unwrap()]).unwrap()
}

fn answer() -> Answer {
    Answer {
        id: "u1".into(),
        rev: 3,
        answer: json!({"ticked": ["s1"]}),
    }
}

fn reply(result: &str) -> String {
    format!(
        r#"{{"recv": {{"id": "@a", "method": "ui.answer", "params": {{"id": "u1", "rev": 3, "answer": {{"ticked": ["s1"]}}}}}}}}
{{"send": {{"id": "@a", {result}}}}}
"#
    )
}

fn outcome(result: &str) -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path(), &reply(result));
    let got = link::answer(core.socket(), &answer());
    core.finish().unwrap();
    got
}

#[test]
fn ticked_answer_is_sent_with_rev() {
    assert_eq!(outcome(r#""result": {}"#), Outcome::Done);
}

#[test]
fn core_errors_become_the_outcome_the_panel_shows() {
    let err = |code| outcome(&format!(r#""error": {{"code": "{code}", "message": "m"}}"#));
    assert_eq!(err("stale"), Outcome::Stale);
    assert_eq!(err("not_found"), Outcome::Gone);
    assert_eq!(err("internal"), Outcome::Offline);
}

#[test]
fn no_core_is_offline() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        link::answer(&dir.path().join("none.sock"), &answer()),
        Outcome::Offline
    );
}

#[test]
fn ui_ls_fills_the_panels() {
    let list = r#"{"recv": {"id": "@l", "method": "ui.ls", "params": {}}}
{"send": {"id": "@l", "result": [
 {"id": "u1", "kind": "checklist", "rev": 3, "answered": false, "payload": {"title": "T", "items": [{"id": "s1", "text": "a"}]}},
 {"id": "u2", "kind": "confirm", "rev": 1, "answered": false, "payload": {}}]}}
"#
    .replace("\n {", " {")
    .replace("\n \"", " \"");
    let dir = tempfile::tempdir().unwrap();
    let core = core(dir.path(), &list);
    let mut panels = Panels::default();
    assert!(link::list(core.socket(), &mut panels, 0));
    core.finish().unwrap();
    let ids: Vec<_> = panels.iter().map(|p| p.id()).collect();
    assert_eq!(ids, ["u1"]);
    assert_eq!(panels.get("u1").unwrap().state(), State::Open);
}
