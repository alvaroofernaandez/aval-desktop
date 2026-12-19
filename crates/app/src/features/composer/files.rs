//! The project files the `@` menu searches: a listing of the conversation
//! folder, relative paths with `/`. A git folder is read by `git ls-files`
//! (tracked and new files, `.gitignore` honoured); any other folder is walked
//! without hidden entries, `node_modules` or `target`.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

/// The most paths one listing returns: a folder like `~` must not stall the box.
pub const CAP: usize = 20_000;

pub fn list(root: &Path) -> Vec<String> {
    let mut files = git(root).unwrap_or_else(|| {
        let mut files = Vec::new();
        walk(root, "", &mut files);
        files.sort();
        files
    });
    files.truncate(CAP);
    files
}

fn git(root: &Path) -> Option<Vec<String>> {
    let out = Command::new("git")
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(root)
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status.success().then(|| {
        let text = String::from_utf8_lossy(&out.stdout);
        text.split('\0')
            .filter(|p| !p.is_empty())
            .map(String::from)
            .collect()
    })
}

fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if out.len() >= CAP
            || name.starts_with('.')
            || matches!(name.as_str(), "node_modules" | "target")
        {
            continue;
        }
        let rel = format!("{prefix}{name}");
        match entry.file_type() {
            Ok(t) if t.is_dir() => walk(&entry.path(), &format!("{rel}/"), out),
            Ok(t) if t.is_file() => out.push(rel),
            _ => {}
        }
    }
}
