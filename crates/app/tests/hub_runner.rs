//! The hub's owned-terminal runner (#46): Plain captures, Tty runs in a PTY the
//! app owns. The secret case is in `hub_runner_log.rs`, alone in its binary.

use std::path::Path;

use aval_desktop::features::hub::runner::{Job, run};

const SH: &str = "/bin/sh";

fn sh(script: &str) -> Vec<String> {
    vec!["-c".into(), script.into()]
}

#[test]
fn plain_captures_stdout_stderr_and_the_exit_code() {
    let out = run(
        Path::new(SH),
        &Job::plain(sh("echo out; echo err >&2; exit 3")),
    );
    assert_eq!(out.code, Some(3));
    assert_eq!(out.stdout, "out\n");
    assert_eq!(out.stderr, "err\n");
}

#[test]
fn every_run_speaks_english_for_the_parsers() {
    let out = run(Path::new(SH), &Job::plain(sh("printf %s \"$LC_ALL\"")));
    assert_eq!(out.stdout, "C");
}

#[test]
fn a_program_that_does_not_start_is_a_failure_with_its_reason() {
    let out = run(Path::new("/nowhere/aval"), &Job::plain(vec![]));
    assert_eq!(out.code, None);
    assert!(!out.stderr.is_empty());
    let out = run(Path::new("/nowhere/aval"), &Job::tty(vec![]));
    assert_eq!(out.code, None);
}

#[test]
fn tty_runs_in_a_terminal_and_takes_the_confirmed_answer() {
    let script = "[ -t 0 ] || exit 9; printf 'Write 3 new file(s)? [y/N] '; read a; [ \"$a\" = y ] && echo wrote";
    let out = run(Path::new(SH), &Job::tty(sh(script)).answer("y\n"));
    assert_eq!(out.code, Some(0), "{out:?}");
    assert!(out.stdout.contains("[y/N]"), "{out:?}");
    assert!(out.stdout.contains("wrote"), "{out:?}");
    let out = run(Path::new(SH), &Job::tty(sh("exit 4")));
    assert_eq!(out.code, Some(4));
}
