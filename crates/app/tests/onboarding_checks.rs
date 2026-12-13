//! Step 1 reflects the real state: a fake `aval`, an old version, a refused
//! `hello`, no core at all.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use aval_desktop::features::onboarding::checks::{Inputs, run};
use aval_desktop_core::onboarding::{CheckState, Failure, Responds, Source, Value};
use aval_desktop_protocol::fake::{FakeCore, Script};

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    let status = Command::new("/bin/sh")
        .args(["-c", r#"printf '%s' "$2" > "$1" && chmod 755 "$1""#, "sh"])
        .arg(&path)
        .arg(format!("#!/bin/sh\n{body}\n"))
        .status()
        .unwrap();
    assert!(status.success());
    path
}

fn hello_ok() -> Script {
    Script::parse(
        "hello",
        r#"{"recv": {"id": "@h", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@h", "result": {"version": 1}}}"#,
    )
    .unwrap()
}

fn hello_version_error() -> Script {
    Script::parse(
        "hello-version",
        r#"{"recv": {"id": "@h", "method": "hello"}}
{"send": {"id": "@h", "error": {"code": "version", "message": "protocol 1 is not served"}}}"#,
    )
    .unwrap()
}

fn hello_refused() -> Script {
    Script::parse(
        "hello-refused",
        r#"{"recv": {"id": "@h", "method": "hello"}}
{"send": {"id": "@h", "error": {"code": "peer", "message": "not allowed"}}}"#,
    )
    .unwrap()
}

fn go(pinned: &Path, socket: &Path) -> aval_desktop_core::onboarding::Check {
    let env = HashMap::new();
    run(&Inputs {
        pinned: Some(pinned),
        path: "",
        env: &env,
        socket,
    })
}

#[test]
fn every_check_passes_with_a_current_aval_and_a_core_that_answers() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "aval", "printf 'aval v0.6.1\\n'");
    let core = FakeCore::serve(dir.path(), vec![hello_ok()]).unwrap();
    let check = go(&aval, core.socket());
    assert_eq!(
        check.rows[0],
        CheckState::Ok(Value::Installed {
            source: Source::Chosen,
            path: aval.display().to_string()
        })
    );
    assert_eq!(
        check.rows[1],
        CheckState::Ok(Value::Version("0.6.1".into()))
    );
    assert_eq!(check.rows[2], CheckState::Ok(Value::Yes));
    assert_eq!(
        check.rows[3],
        CheckState::Ok(Value::Responds(Responds::Instant))
    );
    assert!(check.connected());
    core.finish().unwrap();
}

#[test]
fn a_dev_build_passes_the_version_check() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(
        dir.path(),
        "aval",
        "printf 'aval dev (darwin/arm64)\\n  channel: dev\\n'",
    );
    let core = FakeCore::serve(dir.path(), vec![hello_ok()]).unwrap();
    let check = go(&aval, core.socket());
    assert_eq!(check.rows[1], CheckState::Ok(Value::Version("dev".into())));
    core.finish().unwrap();
}

#[test]
fn an_old_version_fails_the_version_row_only() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "aval", "printf 'aval v0.5.9\\n'");
    let core = FakeCore::serve(dir.path(), vec![hello_ok()]).unwrap();
    let check = go(&aval, core.socket());
    assert_eq!(check.rows[1], CheckState::Fail(Failure::TooOld));
    assert_eq!(check.rows[2], CheckState::Ok(Value::Yes));
    assert!(!check.connected());
    core.finish().unwrap();
}

#[test]
fn a_missing_aval_fails_installed_and_skips_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let check = go(&dir.path().join("nope"), &dir.path().join("core.sock"));
    assert_eq!(check.rows[0], CheckState::Fail(Failure::NotFound));
    assert_eq!(check.rows[1], CheckState::Skipped);
    assert_eq!(check.rows[2], CheckState::Skipped);
    assert_eq!(check.rows[3], CheckState::Skipped);
}

#[test]
fn a_version_error_in_hello_says_the_app_needs_an_update() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "aval", "printf 'aval v0.6.1\\n'");
    let core = FakeCore::serve(dir.path(), vec![hello_version_error()]).unwrap();
    let check = go(&aval, core.socket());
    assert_eq!(check.rows[2], CheckState::Fail(Failure::TooOld));
    assert_eq!(check.rows[3], CheckState::Skipped);
    core.finish().unwrap();
}

#[test]
fn a_refused_hello_fails_compatible() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "aval", "printf 'aval v0.6.1\\n'");
    let core = FakeCore::serve(dir.path(), vec![hello_refused()]).unwrap();
    let check = go(&aval, core.socket());
    assert_eq!(check.rows[2], CheckState::Fail(Failure::Refused));
    assert_eq!(check.rows[3], CheckState::Skipped);
    core.finish().unwrap();
}

#[test]
fn no_core_on_the_socket_fails_responds() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "aval", "printf 'aval v0.6.1\\n'");
    let check = go(&aval, &dir.path().join("core.sock"));
    assert_eq!(check.rows[2], CheckState::Skipped);
    assert_eq!(check.rows[3], CheckState::Fail(Failure::Unreachable));
}

#[test]
fn aval_found_on_the_path_is_not_chosen() {
    let dir = tempfile::tempdir().unwrap();
    script(dir.path(), "aval", "printf 'aval v0.6.1\\n'");
    let env = HashMap::new();
    let check = run(&Inputs {
        pinned: None,
        path: &format!("/nonexistent:{}", dir.path().display()),
        env: &env,
        socket: &dir.path().join("core.sock"),
    });
    assert!(matches!(
        &check.rows[0],
        CheckState::Ok(Value::Installed {
            source: Source::Path,
            ..
        })
    ));
}
