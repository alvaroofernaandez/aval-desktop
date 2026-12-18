use std::path::PathBuf;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::types::DoctorRun;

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
