//! The git runner against a real temporary repository (#19).

use std::path::Path;
use std::process::Command;

use aval_desktop::features::git::runner::{branches, history, read, switch};
use aval_desktop_core::git::Letter;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.name", "t"]);
    git(dir.path(), &["config", "user.email", "t@t"]);
    git(dir.path(), &["config", "commit.gpgsign", "false"]);
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-q", "-m", "first"]);
    dir
}

#[test]
fn reads_branch_staged_and_unstaged_with_counts() {
    let dir = repo();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::create_dir(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/new.rs"), "x\ny\nz\n").unwrap();
    git(dir.path(), &["add", "src/new.rs"]);
    std::fs::write(dir.path().join("loose.txt"), "q\n").unwrap();

    let snap = read(dir.path().to_str().unwrap()).unwrap();
    assert_eq!(snap.status.branch.as_deref(), Some("main"));
    let staged = &snap.sections.staged;
    assert_eq!(staged.len(), 1);
    assert_eq!(
        (staged[0].path.as_str(), staged[0].letter),
        ("src/new.rs", Letter::Added)
    );
    assert_eq!(staged[0].delta(), "+3 \u{2212}0");
    let names: Vec<_> = snap
        .sections
        .unstaged
        .iter()
        .map(|r| r.path.as_str())
        .collect();
    assert_eq!(names, ["a.txt", "loose.txt"]);
    assert_eq!(snap.sections.unstaged[0].delta(), "+1 \u{2212}0");
}

#[test]
fn a_folder_that_is_no_repository_reports_gits_message() {
    let dir = tempfile::tempdir().unwrap();
    let err = read(dir.path().to_str().unwrap()).unwrap_err();
    assert!(err.contains("not a git repository"), "{err}");
}

#[test]
fn staging_and_unstaging_move_a_file_between_the_lists() {
    use aval_desktop::features::git::runner::{stage, unstage};
    let dir = repo();
    let cwd = dir.path().to_str().unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    stage(cwd, "a.txt").unwrap();
    let snap = read(cwd).unwrap();
    assert_eq!(snap.sections.staged.len(), 1);
    assert!(snap.sections.unstaged.is_empty());
    unstage(cwd, "a.txt").unwrap();
    let snap = read(cwd).unwrap();
    assert!(snap.sections.staged.is_empty());
    assert_eq!(snap.sections.unstaged.len(), 1);
}

#[test]
fn a_failed_stage_returns_gits_message_and_changes_nothing() {
    use aval_desktop::features::git::runner::stage;
    let dir = repo();
    let cwd = dir.path().to_str().unwrap();
    let before = read(cwd).unwrap();
    let err = stage(cwd, "missing.txt").unwrap_err();
    assert!(err.contains("did not match any files"), "{err}");
    assert_eq!(read(cwd).unwrap(), before);
}

#[test]
fn unstaging_works_before_the_first_commit() {
    use aval_desktop::features::git::runner::{stage, unstage};
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    let cwd = dir.path().to_str().unwrap();
    stage(cwd, "a.txt").unwrap();
    unstage(cwd, "a.txt").unwrap();
    let snap = read(cwd).unwrap();
    assert!(snap.sections.staged.is_empty());
    assert_eq!(snap.sections.unstaged.len(), 1, "back to untracked");
}

fn out(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn the_preview_counts_are_those_of_cached_numstat() {
    use aval_desktop::features::git::runner::preview;
    use aval_desktop_core::git::preview_totals;
    let dir = repo();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\nthree\n").unwrap();
    std::fs::write(dir.path().join("b.txt"), "x\n").unwrap();
    git(dir.path(), &["add", "a.txt", "b.txt"]);
    let want = preview_totals(&out(dir.path(), &["diff", "--cached", "--numstat", "-z"]));
    let got = preview(dir.path().to_str().unwrap()).unwrap();
    assert_eq!(got, want);
    assert_eq!((got.files, got.add, got.del), (2, 3, 0));
}

#[test]
fn a_commit_takes_the_staged_files_and_leaves_the_unstaged_ones() {
    use aval_desktop::features::git::runner::commit;
    let dir = repo();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    std::fs::write(dir.path().join("b.txt"), "x\n").unwrap();
    git(dir.path(), &["add", "a.txt"]);
    let cwd = dir.path().to_str().unwrap();
    let hash = commit(cwd, "second").unwrap();
    assert_eq!(hash, out(dir.path(), &["rev-parse", "--short", "HEAD"]));
    assert_eq!(
        out(dir.path(), &["show", "--name-only", "--format=%s", "HEAD"]),
        "second\n\na.txt"
    );
    let snap = read(cwd).unwrap();
    assert!(snap.sections.staged.is_empty());
    assert_eq!(snap.sections.unstaged.len(), 1, "b.txt stays out");
    assert_eq!(snap.status.ahead, 0, "nothing was pushed");
}

#[cfg(unix)]
#[test]
fn a_failed_commit_returns_the_hooks_output_and_keeps_the_lists() {
    use aval_desktop::features::git::runner::commit;
    use std::os::unix::fs::PermissionsExt;
    let dir = repo();
    let hook = dir.path().join(".git/hooks/pre-commit");
    std::fs::write(&hook, "#!/bin/sh\necho hook says no\nexit 1\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\n").unwrap();
    git(dir.path(), &["add", "a.txt"]);
    let cwd = dir.path().to_str().unwrap();
    let before = read(cwd).unwrap();
    let err = commit(cwd, "second").unwrap_err();
    assert!(err.contains("hook says no"), "{err}");
    assert_eq!(read(cwd).unwrap(), before);
}

#[test]
fn lists_branches_and_history_and_switches() {
    let dir = repo();
    let cwd = dir.path().to_str().unwrap();
    git(dir.path(), &["branch", "other"]);
    let list = branches(cwd).unwrap();
    assert_eq!(
        list.iter()
            .map(|b| (b.name.as_str(), b.current))
            .collect::<Vec<_>>(),
        [("main", true), ("other", false)]
    );
    let log = history(cwd).unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].subject, "first");
    switch(cwd, "other").unwrap();
    assert_eq!(read(cwd).unwrap().status.branch.as_deref(), Some("other"));
}

#[test]
fn a_failed_switch_says_why_and_changes_nothing() {
    let dir = repo();
    let cwd = dir.path().to_str().unwrap();
    let err = switch(cwd, "nope").unwrap_err();
    assert!(err.contains("nope"), "{err}");
    assert_eq!(read(cwd).unwrap().status.branch.as_deref(), Some("main"));
}

#[test]
fn history_before_the_first_commit_is_empty() {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    assert!(history(dir.path().to_str().unwrap()).unwrap().is_empty());
}
