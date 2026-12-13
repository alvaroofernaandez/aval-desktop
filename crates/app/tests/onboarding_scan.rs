//! The step 3 scan, against real git repositories in a temp folder.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use aval_desktop::features::onboarding::scan::{roots, scan, today};

/// Git's raw date for `days` days before now.
fn ago(days: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    format!("@{} +0000", now - days * 86_400)
}

fn git(dir: &Path, args: &[&str], when: &str) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_AUTHOR_DATE", when)
        .env("GIT_COMMITTER_DATE", when)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn repo(root: &Path, name: &str, commits: &[u64]) {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q"], &ago(0));
    for (i, days) in commits.iter().enumerate() {
        let when = ago(*days);
        fs::write(dir.join("f"), i.to_string()).unwrap();
        git(&dir, &["add", "f"], &when);
        git(&dir, &["commit", "-q", "-m", "c"], &when);
    }
}

#[test]
fn the_scan_lists_repos_one_level_deep_most_active_first() {
    let home = tempfile::tempdir().unwrap();
    let code = home.path().join("code");
    repo(&code, "busy", &[0, 2, 3]);
    repo(&code, "calm", &[0]);
    repo(&code, "old", &[40]);
    fs::create_dir_all(code.join("plain")).unwrap();
    repo(&code.join("plain"), "nested", &[0]);
    let found = scan(&roots(home.path()), &today());
    let names: Vec<_> = found.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["busy", "calm", "old"]);
    assert_eq!(found[0].days, 3);
    assert_eq!(found[1].days, 1);
    assert_eq!(found[2].days, 0);
    assert!(found[0].dots[6], "today has a commit");
    assert_eq!(found[0].path, code.join("busy").display().to_string());
}

#[test]
fn nothing_found_gives_an_empty_list() {
    let home = tempfile::tempdir().unwrap();
    assert!(scan(&roots(home.path()), &today()).is_empty());
}

#[test]
fn repos_in_several_roots_are_merged_and_capped_at_eight() {
    let home = tempfile::tempdir().unwrap();
    for i in 0..6 {
        repo(&home.path().join("code"), &format!("a{i}"), &[0]);
        repo(&home.path().join("src"), &format!("b{i}"), &[0]);
    }
    assert_eq!(scan(&roots(home.path()), &today()).len(), 8);
}

#[test]
fn today_is_a_date() {
    let t = today();
    assert_eq!(t.len(), 10);
    assert_eq!(t.as_bytes()[4], b'-');
}
