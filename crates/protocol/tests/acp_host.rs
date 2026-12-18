use std::fs;
use std::os::unix::fs::symlink;

use aval_desktop_protocol::acp::host::Host;
use aval_desktop_protocol::acp::messages::error_response;
use aval_desktop_protocol::acp::terminals::Terminals;
use aval_desktop_protocol::fake::acp::RecordingCore;
use serde_json::json;

fn host(dir: &std::path::Path) -> Host<RecordingCore> {
    Host::new(RecordingCore::default(), dir, 1024)
}

#[test]
fn an_error_response_carries_the_id_code_and_message() {
    let v = error_response(&json!(7), -32601, "no such method");
    assert_eq!(v["id"], 7);
    assert_eq!(
        v["error"],
        json!({"code": -32601, "message": "no such method"})
    );
}

#[test]
fn a_file_inside_the_folder_reads_and_writes() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    let path = dir.path().join("sub/a.txt");
    let wrote = h
        .handle(
            "fs/write_text_file",
            &json!({"path": path, "content": "one\ntwo\nthree\n"}),
        )
        .unwrap();
    assert_eq!(wrote, Ok(json!(null)));
    let all = h
        .handle("fs/read_text_file", &json!({"path": path}))
        .unwrap();
    assert_eq!(all, Ok(json!({"content": "one\ntwo\nthree\n"})));
    let part = h
        .handle(
            "fs/read_text_file",
            &json!({"path": path, "line": 2, "limit": 1}),
        )
        .unwrap();
    assert_eq!(part, Ok(json!({"content": "two\n"})));
}

#[test]
fn paths_outside_the_folder_are_refused() {
    let root = tempfile::tempdir().unwrap();
    let (dir, out) = (root.path().join("work"), root.path().join("out"));
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(&out).unwrap();
    fs::write(out.join("secret"), "x").unwrap();
    symlink(&out, dir.join("link")).unwrap();
    let mut h = host(&dir);
    let escapes = [
        out.join("secret"),
        dir.join("../out/secret"),
        dir.join("link/secret"),
        "relative.txt".into(),
    ];
    for path in escapes {
        let read = h
            .handle("fs/read_text_file", &json!({"path": path}))
            .unwrap();
        assert!(read.is_err(), "read {path:?}");
        let write = h
            .handle("fs/write_text_file", &json!({"path": path, "content": "y"}))
            .unwrap();
        assert!(write.is_err(), "write {path:?}");
    }
    assert_eq!(fs::read_to_string(out.join("secret")).unwrap(), "x");
    assert!(!dir.join("relative.txt").exists());
}

#[test]
fn a_dangling_link_out_of_the_folder_is_not_written_through() {
    let root = tempfile::tempdir().unwrap();
    let (dir, out) = (root.path().join("work"), root.path().join("out"));
    fs::create_dir_all(&dir).unwrap();
    fs::create_dir_all(&out).unwrap();
    symlink(out.join("new"), dir.join("dangling")).unwrap();
    let mut h = host(&dir);
    let write = h
        .handle(
            "fs/write_text_file",
            &json!({"path": dir.join("dangling"), "content": "y"}),
        )
        .unwrap();
    assert!(write.is_err());
    assert!(!out.join("new").exists());
}

#[test]
fn a_terminal_without_cwd_runs_in_the_session_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    let made = h
        .handle("terminal/create", &json!({"command": "ls"}))
        .unwrap();
    assert_eq!(made, Ok(json!({"terminalId": "core-1"})));
    let want = format!("run ls @ {}", dir.path().display());
    assert_eq!(h.core().calls, [want]);
    assert_eq!(h.handle("session/new", &json!({})), None);
}

#[test]
fn a_finished_terminal_reports_its_exit_status_in_the_output() {
    let mut t = Terminals::new(RecordingCore::default(), 64);
    t.handle("terminal/create", &json!({"command": "ls"}));
    t.exited("core-1", 3);
    let out = t
        .handle("terminal/output", &json!({"terminalId": "core-1"}))
        .unwrap()
        .unwrap();
    assert_eq!(out["exitStatus"], json!({"exitCode": 3}));
}

#[test]
fn what_core_printed_reaches_the_output_before_it_is_answered() {
    use aval_desktop_protocol::acp::terminals::Seen;
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    h.handle("terminal/create", &json!({"command": "ls"}));
    h.core_mut().seen = vec![
        ("core-1".into(), Seen::Output(b"ok\n".to_vec())),
        ("core-1".into(), Seen::Exit(0)),
    ];
    let out = h
        .handle("terminal/output", &json!({"terminalId": "core-1"}))
        .unwrap()
        .unwrap();
    assert_eq!(out["output"], "ok\n");
    assert_eq!(out["exitStatus"], json!({"exitCode": 0}));
}
