//! Runs `git` in a repository (D11: the app does, not core). Blocking: call
//! it on the background executor. Reads only; the writes come with the commit.

use std::process::{Command, Stdio};

use aval_desktop_core::git::{Sections, Status, parse_numstat, parse_status, sections};

/// What one look at the repository found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub status: Status,
    pub sections: Sections,
}

/// Reads branch, files and counts of the repository at `cwd`. The error is
/// git's own message (a folder that is no repository, for one).
pub fn read(cwd: &str) -> Result<Snapshot, String> {
    let status = parse_status(&run(cwd, &["status", "--porcelain=v2", "--branch", "-z"])?);
    let unstaged = parse_numstat(&run(cwd, &["diff", "--numstat", "-z"])?);
    let staged = parse_numstat(&run(cwd, &["diff", "--cached", "--numstat", "-z"])?);
    let sections = sections(&status, &staged, &unstaged);
    Ok(Snapshot { status, sections })
}

/// Git's stdout, or its last stderr line when it fails. `LC_ALL=C` keeps the
/// message and the output format the same on every machine.
fn run(cwd: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).into_owned());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(err.trim().to_string())
}
