use std::path::PathBuf;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::types::{DoctorRun, HooksLs, RelayLog, RelayStatus, UpdateCheck};

fn fixture(name: &str) -> Script {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    Script::load(&path).unwrap()
}

#[test]
fn hello_keeps_the_build_and_doctor_run_lists_the_checks() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-reads")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.hello().build.as_deref(), Some("main-8f7b3c5"));
    let checks = conn.call(&DoctorRun {}).unwrap();
    assert_eq!(checks.len(), 2);
    assert_eq!(checks[1].id, "broken-links");
    assert_eq!(checks[1].status, "warn");
    assert!(checks[1].fixable);
}

#[test]
fn an_older_core_has_no_build_and_doctor_run_can_be_internal() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-reads-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.hello().build, None);
    match conn.call(&DoctorRun {}) {
        Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::Internal),
        other => panic!("{other:?}"),
    }
}

#[test]
fn core_serves_started_the_update_check_and_the_hooks() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-core")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(
        conn.hello().started.as_deref(),
        Some("2026-12-18T08:00:00Z")
    );
    let served = |c: &Connection, m: &str| c.hello().methods.iter().any(|x| x == m);
    assert!(served(&conn, "hooks.ls") && served(&conn, "update.check"));
    let update = conn.call(&UpdateCheck {}).unwrap();
    assert_eq!(update.latest.as_deref(), Some("0.8.0"));
    assert_eq!(update.channel, "stable");
    let hooks = conn
        .call(&HooksLs {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert_eq!(hooks.len(), 2);
    assert_eq!(hooks[0].source, "user");
    assert_eq!(hooks[1].kind, "prompt");
    assert_eq!(hooks[1].matcher, "");
    assert!(conn.call(&HooksLs::default()).unwrap().is_empty());
}

#[test]
fn an_older_core_has_no_started_and_refuses_the_new_methods() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-core-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    assert_eq!(conn.hello().started, None);
    assert_eq!(conn.hello().methods, ["doctor.run", "hello"]);
    for result in [
        conn.call(&UpdateCheck {}).map(|_| ()),
        conn.call(&HooksLs::default()).map(|_| ()),
    ] {
        match result {
            Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::BadRequest),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn relay_status_decodes_every_key_and_the_ones_core_leaves_out() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-relay")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let st = conn
        .call(&RelayStatus {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert!(st.enabled && st.paused);
    assert_eq!((st.window, st.relays), (233_000, 7));
    assert_eq!(
        (st.runtime.as_str(), st.tier.as_str(), st.source.as_str()),
        ("claude-code", "T0", "exact")
    );
    assert_eq!(st.err_pct, 0.8);
    assert_eq!(st.repo.as_deref(), Some("/work/repo"));
    let last = st.last.unwrap();
    assert_eq!(last.trigger, "boundary-commit");
    assert_eq!((last.tokens_before, last.tokens_after), (91_000, 5_000));
    let bare = conn.call(&RelayStatus::default()).unwrap();
    assert!(!bare.enabled && !bare.paused);
    assert!(bare.repo.is_none() && bare.last.is_none());
}

#[test]
fn relay_log_decodes_the_measured_fields_when_present() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-relay-log")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let rows = conn
        .call(&RelayLog {
            cwd: Some("/work/repo".into()),
        })
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].trigger, "boundary-commit");
    assert_eq!(
        (rows[0].tokens_before, rows[0].tokens_after),
        (91_000, 5_000)
    );
    assert_eq!(rows[0].relay_ms, Some(800));
    assert_eq!(rows[0].freed_pct, Some(95));
    let q = rows[0].quality.as_ref().unwrap();
    assert_eq!((q.calls, q.rereads, q.repeats), (4, 1, 0));
    assert_eq!(
        (rows[1].relay_ms, rows[1].freed_pct, rows[1].quality.clone()),
        (None, None, None)
    );
    assert!(conn.call(&RelayLog::default()).unwrap().is_empty());
}
