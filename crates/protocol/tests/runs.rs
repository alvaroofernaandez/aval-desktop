//! The runs reader and the plan watcher (docs/core-contract.md section 11).
//! Temporary: replaced by the G9 read method (aval#416) when it lands.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use aval_desktop_protocol::path::runs_dir;
use aval_desktop_protocol::runs::*;

const SAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

#[test]
fn run_json_sample_parses() {
    let text = fs::read_to_string(format!("{SAMPLES}/runs/r1.json")).unwrap();
    let run = parse_run(&text).unwrap();
    assert_eq!(run.item, "T3");
    assert_eq!(run.state, RunState::Running);
    assert_eq!(run.branch, "review-send");
    assert_eq!(run.terminal, "t7");
}

#[test]
fn a_state_a_newer_core_adds_is_not_fatal() {
    let text = r#"{"id":"r","file":"f","item":"T1","path":"/p","branch":"b","terminal":"t","state":"paused","started":1}"#;
    assert_eq!(parse_run(text).unwrap().state, RunState::Unknown);
}

#[test]
fn read_runs_skips_unreadable_files_and_sorts_by_id() {
    let runs = read_runs(Path::new(&format!("{SAMPLES}/runs")));
    let ids: Vec<&str> = runs.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(ids, ["r1", "r2"]);
    assert!(read_runs(Path::new("/no/such/dir")).is_empty());
}

#[test]
fn runs_dir_is_under_the_state_home() {
    let var = |k: &str| (k == "XDG_STATE_HOME").then(|| "/s".to_string());
    assert_eq!(runs_dir(var), Some(PathBuf::from("/s/aval/runs")));
}

#[test]
fn plan_files_lists_the_md_files_of_odd_tasks() {
    let repo = tempfile::tempdir().unwrap();
    let tasks = repo.path().join("odd/tasks");
    fs::create_dir_all(&tasks).unwrap();
    fs::write(tasks.join("a.md"), "- [ ] **T1** one\n").unwrap();
    fs::write(tasks.join("notes.txt"), "x").unwrap();
    let files = plan_files(repo.path());
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, tasks.join("a.md"));
    assert_eq!(files[0].text.as_deref(), Some("- [ ] **T1** one\n"));
    assert!(files[0].modified > 0);
    assert!(plan_files(Path::new("/no/such/repo")).is_empty());
}

fn changes(rx: &Receiver<()>) -> bool {
    rx.recv_timeout(Duration::from_secs(5)).is_ok()
}

#[test]
fn plan_change_is_seen_without_reload() {
    let dir = tempfile::tempdir().unwrap();
    let plan = dir.path().join("plan.md");
    let runs = dir.path().join("runs");
    fs::create_dir_all(&runs).unwrap();
    fs::write(&plan, "- [ ] **T1** one\n").unwrap();
    let (tx, rx) = channel();
    let _follow = follow(&plan, &runs, Duration::from_millis(10), move || {
        let _ = tx.send(());
    });
    // Nothing changed yet: no call.
    assert!(rx.recv_timeout(Duration::from_millis(150)).is_err());
    fs::write(&plan, "- [x] **T1** one\n").unwrap();
    assert!(changes(&rx), "a plan edit is seen");
    while rx.try_recv().is_ok() {}
    fs::write(runs.join("r9.json"), "{}").unwrap();
    assert!(changes(&rx), "a new run file is seen");
}

#[test]
fn git_log_lists_the_branch_newest_first() {
    let repo = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-C"])
            .arg(repo.path())
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["commit", "-q", "--allow-empty", "-m", "feat: T1 first"]);
    git(&["commit", "-q", "--allow-empty", "-m", "feat: T2 second"]);
    let log = git_log(repo.path(), "main", 5);
    let subjects: Vec<&str> = log.iter().map(|c| c.subject.as_str()).collect();
    assert_eq!(subjects, ["feat: T2 second", "feat: T1 first"]);
    assert!(!log[0].hash.is_empty());
    assert!(git_log(repo.path(), "nope", 5).is_empty());
    assert!(git_log(Path::new("/no/such"), "main", 5).is_empty());
}

#[test]
fn git_branch_is_the_checked_out_branch() {
    let repo = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-C"])
            .arg(repo.path())
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    };
    git(&["init", "-q", "-b", "feature"]);
    git(&["commit", "-q", "--allow-empty", "-m", "first"]);
    assert_eq!(git_branch(repo.path()).as_deref(), Some("feature"));
    assert_eq!(git_branch(Path::new("/no/such")), None);
}

#[test]
fn runs_ls_decodes_a_run_with_and_without_the_optional_fields() {
    let bare = r#"{"id":"r1","file":"odd/tasks/a.md","item":"T1","path":"/p","branch":"b","terminal":"t1","state":"running","started":"2026-12-18T10:00:00Z"}"#;
    let full = r#"{"id":"r2","file":"odd/tasks/a.md","item":"T2","title":"Second","commit":"abc1234","path":"/p","branch":"c","terminal":"t2","state":"done","started":1,"tests":{"passed":6,"total":9}}"#;
    let list: Vec<RunInfo> = serde_json::from_str(&format!("[{bare},{full}]")).unwrap();
    assert_eq!(
        (list[0].title.clone(), list[0].commit.clone(), list[0].tests),
        (None, None, None)
    );
    assert_eq!(list[1].title.as_deref(), Some("Second"));
    assert_eq!(list[1].commit.as_deref(), Some("abc1234"));
    assert_eq!(
        list[1].tests,
        Some(RunTests {
            passed: 6,
            total: 9
        })
    );
    assert_eq!(
        <RunsLs as aval_desktop_protocol::types::Request>::METHOD,
        "runs.ls"
    );
}

#[test]
fn run_changed_decodes_with_removed() {
    use aval_desktop_protocol::events::Event;
    let line = |removed: bool| {
        format!(
            r#"{{"event":"run.changed","removed":{removed},"run":{{"id":"r1","file":"f","item":"T1","path":"/p","branch":"b","terminal":"t","state":"stopped","started":1,"tests":{{"passed":1,"total":2}}}}}}"#
        )
    };
    for removed in [false, true] {
        match serde_json::from_str(&line(removed)).unwrap() {
            Event::RunChanged { run, removed: got } => {
                assert_eq!(got, removed);
                assert_eq!(run.state, RunState::Stopped);
                assert_eq!(
                    run.tests,
                    Some(RunTests {
                        passed: 1,
                        total: 2
                    })
                );
            }
            other => panic!("not run.changed: {other:?}"),
        }
    }
}
