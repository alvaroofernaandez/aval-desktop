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

#[test]
fn a_wait_on_a_running_terminal_is_parked_and_answered_when_it_ends() {
    use aval_desktop_protocol::acp::terminals::Seen;
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    h.handle("terminal/create", &json!({"command": "ls"}));
    let wait = json!({"terminalId": "core-1"});
    assert!(h.defer(&json!(7), "terminal/wait_for_exit", &wait));
    assert!(h.ready().is_empty());
    assert!(!h.core().calls.iter().any(|c| c.starts_with("wait")));
    h.core_mut().seen = vec![("core-1".into(), Seen::Exit(3))];
    assert_eq!(h.ready(), vec![(json!(7), Ok(json!({"exitCode": 3})))]);
    assert!(h.ready().is_empty());
}

#[test]
fn only_a_wait_on_a_terminal_that_has_not_ended_is_parked() {
    use aval_desktop_protocol::acp::terminals::Seen;
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    let wait = json!({"terminalId": "core-1"});
    assert!(!h.defer(&json!(1), "terminal/output", &wait));
    assert!(
        !h.defer(&json!(1), "terminal/wait_for_exit", &wait),
        "unknown"
    );
    h.handle("terminal/create", &json!({"command": "ls"}));
    h.core_mut().seen = vec![("core-1".into(), Seen::Exit(0))];
    h.ready();
    assert!(
        !h.defer(&json!(2), "terminal/wait_for_exit", &wait),
        "ended"
    );
}

#[test]
fn closing_kills_the_terminals_the_agent_left_running() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    h.handle("terminal/create", &json!({"command": "sleep"}));
    h.close();
    assert_eq!(
        h.core().calls.last().map(String::as_str),
        Some("kill core-1")
    );
    h.close();
    assert_eq!(
        h.core()
            .calls
            .iter()
            .filter(|c| c.starts_with("kill"))
            .count(),
        1
    );
}

#[test]
fn dropping_the_host_kills_them_too_but_not_the_released_ones() {
    let dir = tempfile::tempdir().unwrap();
    let mirror = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let core = RecordingCore {
        mirror: Some(mirror.clone()),
        ..Default::default()
    };
    let mut h = Host::new(core, dir.path(), 1024);
    h.handle("terminal/create", &json!({"command": "sleep"}));
    drop(h);
    assert_eq!(
        mirror.lock().unwrap().last().map(String::as_str),
        Some("kill core-1")
    );

    let core = RecordingCore {
        mirror: Some(mirror.clone()),
        ..Default::default()
    };
    mirror.lock().unwrap().clear();
    let mut h = Host::new(core, dir.path(), 1024);
    h.handle("terminal/create", &json!({"command": "sleep"}));
    h.handle("terminal/release", &json!({"terminalId": "core-1"}));
    drop(h);
    assert_eq!(
        mirror
            .lock()
            .unwrap()
            .iter()
            .filter(|c| c.starts_with("kill"))
            .count(),
        1
    );
}

#[test]
fn a_wait_on_a_terminal_released_before_it_ends_is_answered_with_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    h.handle("terminal/create", &json!({"command": "sleep"}));
    let wait = json!({"terminalId": "core-1"});
    assert!(h.defer(&json!(7), "terminal/wait_for_exit", &wait));
    h.handle("terminal/release", &wait);
    let answers = h.ready();
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].0, json!(7));
    assert!(answers[0].1.is_err());
}

#[test]
fn closing_answers_the_parked_waits_with_an_error_too() {
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    h.handle("terminal/create", &json!({"command": "sleep"}));
    assert!(h.defer(
        &json!(8),
        "terminal/wait_for_exit",
        &json!({"terminalId": "core-1"})
    ));
    h.close();
    let answers = h.ready();
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert!(answers[0].1.is_err());
}

#[test]
fn what_the_agent_terminals_did_is_observed_in_order() {
    use aval_desktop_protocol::acp::terminals::{Observed, Seen};
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    h.handle(
        "terminal/create",
        &json!({"command": "cargo", "args": ["test", "-q"]}),
    );
    h.core_mut().seen = vec![
        ("core-1".into(), Seen::Output(b"ok\n".to_vec())),
        ("other".into(), Seen::Output(b"not ours".to_vec())),
        ("core-1".into(), Seen::Exit(0)),
    ];
    let cwd = dir.path().to_string_lossy().to_string();
    let want = vec![
        Observed::Started {
            id: "core-1".into(),
            command: "cargo test -q".into(),
            cwd,
        },
        Observed::Output {
            id: "core-1".into(),
            bytes: b"ok\n".to_vec(),
        },
        Observed::Exit {
            id: "core-1".into(),
            code: 0,
        },
    ];
    assert_eq!(h.observed(), want);
    assert!(h.observed().is_empty());
}

#[test]
fn a_release_or_kill_before_the_exit_is_observed_as_stopped() {
    use aval_desktop_protocol::acp::terminals::{Observed, Seen};
    let dir = tempfile::tempdir().unwrap();
    let mut h = host(dir.path());
    h.handle("terminal/create", &json!({"command": "sleep"}));
    h.observed();
    let id = json!({"terminalId": "core-1"});
    h.handle("terminal/kill", &id);
    assert_eq!(
        h.observed(),
        vec![Observed::Stopped {
            id: "core-1".into()
        }]
    );
    h.handle("terminal/release", &id);
    assert!(h.observed().is_empty(), "already reported");

    h.handle("terminal/create", &json!({"command": "sleep"}));
    h.observed();
    h.handle("terminal/release", &id);
    assert_eq!(
        h.observed(),
        vec![Observed::Stopped {
            id: "core-1".into()
        }]
    );

    h.handle("terminal/create", &json!({"command": "ls"}));
    h.observed();
    h.core_mut().seen = vec![("core-1".into(), Seen::Exit(0))];
    h.observed();
    h.handle("terminal/release", &id);
    assert!(h.observed().is_empty(), "it had exited");

    h.handle("terminal/create", &json!({"command": "sleep"}));
    h.observed();
    h.close();
    assert_eq!(
        h.observed(),
        vec![Observed::Stopped {
            id: "core-1".into()
        }]
    );
}
