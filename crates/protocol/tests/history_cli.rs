use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use aval_desktop_protocol::history_cli::{parse, read};

fn sample() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/samples/aval-history.json");
    fs::read_to_string(path).unwrap()
}

#[test]
fn the_saved_sample_parses_and_unknown_keys_are_ignored() {
    let found = parse(&sample()).unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].id, "7c1e0d52-3a94-4b8a-9f41-2d6a1c0e8b17");
    assert_eq!(found[0].project, "aval-desktop");
    assert_eq!(found[0].cwd, "/Users/ana/work/aval-desktop");
    assert_eq!(found[0].last, "2026-12-18T17:42:10.512Z");
    assert_eq!(found[1].cwd, "/Users/ana/work/my site");
}

#[test]
fn an_item_without_an_id_is_dropped_and_garbage_is_an_error() {
    assert_eq!(parse(r#"[{"project":"x"},{"id":"a"}]"#).unwrap().len(), 1);
    assert!(parse("not json").is_err());
}

#[test]
fn no_match_is_an_empty_list_and_a_crash_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let script = |name: &str, body: &str| {
        let path = dir.path().join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let login = HashMap::new();
    let none = script("none", "exit 1");
    assert!(read(&none, &login, "kanban").unwrap().is_empty());
    let boom = script("boom", "exit 2");
    assert!(read(&boom, &login, "kanban").is_err());
    let ok = script(
        "ok",
        &format!("cat '{}'", dir.path().join("out.json").display()),
    );
    fs::write(dir.path().join("out.json"), sample()).unwrap();
    assert_eq!(read(&ok, &login, "error").unwrap().len(), 2);
}
