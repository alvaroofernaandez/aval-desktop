use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use aval_desktop_protocol::aval_version;
use aval_desktop_protocol::path::desktop_dir;
use aval_desktop_protocol::spawn::{find_aval, login_env, start_core};

/// Written by a child shell: a write fd open in this process leaks into a parallel
/// test's fork, and on Linux exec of the script then fails with ETXTBSY.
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

/// Waits for a file the detached script writes; it runs on its own.
fn read_when_ready(path: &Path) -> String {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && text.ends_with('\n')
        {
            return text.trim().to_string();
        }
        assert!(
            Instant::now() < deadline,
            "{} never appeared",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .status()
        .unwrap()
        .success()
}

#[test]
fn desktop_dir_sits_beside_core_in_the_state_dir() {
    let var = |k: &str| (k == "HOME").then(|| "/h".to_string());
    assert_eq!(
        desktop_dir(var),
        Some(PathBuf::from("/h/.local/state/aval/desktop"))
    );
}

#[test]
fn the_setting_wins_over_path() {
    let dir = tempfile::tempdir().unwrap();
    script(dir.path(), "aval", "");
    let pinned = Path::new("/opt/aval/bin/aval");
    let path = dir.path().to_str().unwrap();
    assert_eq!(find_aval(Some(pinned), path), Some(pinned.to_path_buf()));
}

#[test]
fn aval_is_the_first_executable_on_path() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    fs::write(a.path().join("aval"), "not executable").unwrap();
    let want = script(b.path(), "aval", "");
    let path = format!("/nowhere:{}:{}", a.path().display(), b.path().display());
    assert_eq!(find_aval(None, &path), Some(want));
    assert_eq!(find_aval(None, "/nowhere"), None);
}

#[test]
fn the_login_environment_ignores_what_the_profile_prints() {
    let dir = tempfile::tempdir().unwrap();
    let shell = script(
        dir.path(),
        "shell",
        "echo 'welcome back'\nexport AVAL_TEST_FROM_PROFILE=yes\nexec /bin/sh -c \"$4\"",
    );
    let env = login_env(&shell, Duration::from_secs(10)).unwrap();
    assert_eq!(
        env.get("AVAL_TEST_FROM_PROFILE").map(String::as_str),
        Some("yes")
    );
}

#[test]
fn a_login_shell_that_hangs_gives_none_at_the_timeout() {
    let dir = tempfile::tempdir().unwrap();
    let shell = script(dir.path(), "shell", "exec sleep 30");
    let started = Instant::now();
    assert_eq!(login_env(&shell, Duration::from_millis(200)), None);
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn core_starts_detached_with_its_output_appended_to_the_log() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().display();
    let aval = script(
        dir.path(),
        "aval",
        &format!(
            "echo out\necho err >&2\ncat > {d}/stdin\necho \"$@\" > {d}/args\n\
             ps -o pgid= -p $$ | tr -d ' ' > {d}/pgid\necho $$ > {d}/pid\nexec sleep 30"
        ),
    );
    let log = dir.path().join("desktop/core.log");
    fs::create_dir_all(log.parent().unwrap()).unwrap();
    fs::write(&log, "earlier run\n").unwrap();
    let env = HashMap::from([("PATH".to_string(), "/usr/bin:/bin".to_string())]);

    start_core(&aval, &env, &log).unwrap();

    let pid = read_when_ready(&dir.path().join("pid"));
    assert_eq!(read_when_ready(&dir.path().join("args")), "ctl serve");
    // A new session makes the process its own group leader.
    assert_eq!(read_when_ready(&dir.path().join("pgid")), pid);
    assert_eq!(fs::read(dir.path().join("stdin")).unwrap(), b"");
    assert_eq!(fs::read_to_string(&log).unwrap(), "earlier run\nout\nerr\n");
    // The client kept no handle: core outlives it.
    assert!(alive(&pid));
    Command::new("kill").arg(&pid).status().unwrap();
}

#[test]
fn the_update_check_gives_up_at_its_timeout_and_reads_its_output() {
    let dir = tempfile::tempdir().unwrap();
    let env = HashMap::new();
    let slow = script(dir.path(), "slow", "exec sleep 30");
    let started = Instant::now();
    let err = aval_version::update_check_within(&slow, &env, Duration::from_millis(300))
        .expect_err("a check that hangs is an error");
    assert_eq!(err.kind(), std::io::ErrorKind::TimedOut);
    assert!(started.elapsed() < Duration::from_secs(5));
    let quick = script(dir.path(), "quick", r#"echo "$@""#);
    let out = aval_version::update_check_within(&quick, &env, Duration::from_secs(5)).unwrap();
    assert_eq!(out.trim(), "update --check --channel stable");
}
