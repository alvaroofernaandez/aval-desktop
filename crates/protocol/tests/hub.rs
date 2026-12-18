use std::path::PathBuf;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::types::{BackupsLs, DevLs, DoctorRun, HooksLs, UpdateCheck};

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
fn core_lists_backups_and_sandboxes() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-backups")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    let rows = conn.call(&BackupsLs {}).unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].origin.as_deref(), Some("sync"));
    assert_eq!(
        (rows[0].size, rows[0].paths.as_slice()),
        (Some(42), ["/h/.zshrc".to_string()].as_slice())
    );
    assert!(rows[0].pinned && rows[1].failed);
    assert_eq!(rows[1].reason.as_deref(), Some("disk full"));
    assert_eq!(
        (rows[2].legacy, rows[2].size, rows[2].paths.len()),
        (true, None, 0)
    );
    let sandboxes = conn.call(&DevLs {}).unwrap();
    assert_eq!(sandboxes.len(), 2);
    assert_eq!(
        (sandboxes[0].name.as_str(), sandboxes[0].ready),
        ("try", true)
    );
    assert!(!sandboxes[1].ready);
}

#[test]
fn an_older_core_refuses_backups_and_dev_ls() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hub-backups-old")]).unwrap();
    let mut conn = Connection::open(core.socket()).unwrap();
    for result in [
        conn.call(&BackupsLs {}).map(|_| ()),
        conn.call(&DevLs {}).map(|_| ()),
    ] {
        match result {
            Err(ClientError::Core(e)) => assert_eq!(e.code, ErrorCode::BadRequest),
            other => panic!("{other:?}"),
        }
    }
}
