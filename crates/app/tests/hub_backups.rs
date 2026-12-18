//! The reads of Copias de seguridad against a fake core (#48): `backups.ls`, `dev.ls`,
//! and the `aval dev ls` fallback for a core that does not serve `dev.ls`.

use std::sync::Arc;

use aval_desktop::features::hub::backups::{BackupReads, real};
use aval_desktop_core::hub_backups::Sandbox;
use aval_desktop_protocol::fake::{FakeCore, Script};

const BACKUPS: &str = r#"
{"recv": {"id": "@b", "method": "backups.ls", "params": {}}}
{"send": {"id": "@b", "result": [{"id": "b1", "time": "2026-12-08T10:00:00Z", "entries": 3, "pinned": true, "failed": false, "pending": false, "legacy": false, "origin": "sync", "size": 42, "paths": ["/h/.zshrc"]}]}}
"#;

fn hello(methods: &str) -> String {
    format!(
        r#"
{{"recv": {{"id": "@h", "method": "hello", "params": {{"version": 1}}}}}}
{{"send": {{"id": "@h", "result": {{"version": 1, "methods": [{methods}]}}}}}}
"#
    )
}

fn script(name: &str, text: String) -> Script {
    Script::parse(name, &text).unwrap()
}

fn cli() -> Arc<dyn Fn() -> Result<Vec<Sandbox>, String> + Send + Sync> {
    Arc::new(|| {
        Ok(vec![Sandbox {
            name: "from-cli".into(),
            root: "/cli".into(),
            ready: true,
        }])
    })
}

fn reads(scripts: Vec<Script>) -> (BackupReads, FakeCore, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), scripts).unwrap();
    let reads = real(Some(core.socket().to_path_buf()), cli());
    (reads, core, dir)
}

#[test]
fn a_core_that_serves_both_methods_answers_both() {
    let served = hello(r#""backups.ls", "dev.ls", "hello""#);
    let dev = r#"
{"recv": {"id": "@d", "method": "dev.ls", "params": {}}}
{"send": {"id": "@d", "result": [{"name": "try", "root": "/dev/try", "ready": false}]}}
"#;
    let (reads, core, _dir) = reads(vec![
        script("backups", format!("{served}{BACKUPS}")),
        script("dev", format!("{served}{dev}")),
    ]);
    let list = (reads.backups)().unwrap().unwrap();
    assert_eq!((list[0].id.as_str(), list[0].size), ("b1", Some(42)));
    assert_eq!(list[0].paths, ["/h/.zshrc"]);
    let sandboxes = (reads.sandboxes)().unwrap();
    assert_eq!(sandboxes[0].name, "try");
    assert!(!sandboxes[0].ready);
    core.finish().unwrap();
}

#[test]
fn a_core_without_dev_ls_falls_back_to_the_cli() {
    let served = hello(r#""backups.ls", "hello""#);
    let (reads, core, _dir) = reads(vec![script("only-hello", served)]);
    let sandboxes = (reads.sandboxes)().unwrap();
    assert_eq!(sandboxes[0].name, "from-cli");
    core.finish().unwrap();
}

#[test]
fn a_core_without_backups_ls_is_not_asked() {
    let served = hello(r#""doctor.run", "hello""#);
    let (reads, core, _dir) = reads(vec![script("old", served)]);
    assert_eq!((reads.backups)(), Ok(None));
    core.finish().unwrap();
}
