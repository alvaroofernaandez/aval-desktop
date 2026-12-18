//! The answer of an agent ask against the fake core (`ui-form*.jsonl`).

use std::path::{Path, PathBuf};

use aval_desktop::features::decisions::ask;
use aval_desktop_core::dialogs::ask::Outcome;
use aval_desktop_protocol::fake::{FakeCore, Script};
use serde_json::{Value, json};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../protocol/tests/fixtures/{name}.jsonl"))
}

fn answer() -> Value {
    json!({"path": "docs/decks", "commit": true, "env": "prod"})
}

fn outcome(script: Script) -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![script]).unwrap();
    let got = ask::answer(core.socket(), "u2", 1, &answer());
    core.finish().unwrap();
    got
}

#[test]
fn a_form_answer_goes_with_its_rev() {
    let script = Script::load(&fixture("ui-form")).unwrap();
    assert_eq!(outcome(script), Outcome::Done);
}

#[test]
fn a_changed_question_is_stale() {
    let script = Script::load(&fixture("ui-form-stale")).unwrap();
    assert_eq!(outcome(script), Outcome::Stale);
}

#[test]
fn answered_elsewhere_is_taken_and_a_closed_panel_is_gone() {
    let text = std::fs::read_to_string(fixture("ui-form-stale")).unwrap();
    for (code, want) in [
        ("bad_request", Outcome::Taken),
        ("not_found", Outcome::Gone),
        ("internal", Outcome::Offline),
    ] {
        let text = text.replace(r#""code": "stale""#, &format!(r#""code": "{code}""#));
        assert_eq!(outcome(Script::parse(code, &text).unwrap()), want, "{code}");
    }
}

#[test]
fn no_core_is_offline() {
    let dir = tempfile::tempdir().unwrap();
    let got = ask::answer(&dir.path().join("none.sock"), "u2", 1, &answer());
    assert_eq!(got, Outcome::Offline);
}

#[test]
fn a_secret_runs_in_a_core_terminal_and_its_exit_code_comes_back() {
    let dir = tempfile::tempdir().unwrap();
    let scripts = ["secret-run", "secret-wait"].map(|f| Script::load(&fixture(f)).unwrap());
    let core = FakeCore::serve(dir.path(), scripts.into()).unwrap();
    let argv = ["aval", "secrets", "gen", "SESSION_SECRET", "--length", "32"].map(String::from);
    let id = ask::run(core.socket(), &argv, "/w");
    assert_eq!(id.as_deref(), Some("t9"));
    assert_eq!(
        ask::wait(core.socket(), "t9"),
        Some(1),
        "the terminal is removed after"
    );
    core.finish().unwrap();
}
