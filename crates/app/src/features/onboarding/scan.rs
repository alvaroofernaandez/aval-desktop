//! Step 3: the projects in the person's own folders, with the days they had
//! commits in the last week.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use aval_desktop_core::onboarding::{self, Project};

/// Where projects usually live, under the home folder.
pub const ROOTS: [&str; 5] = ["code", "Projects", "Proyectos", "Developer", "src"];

pub fn roots(home: &Path) -> Vec<PathBuf> {
    ROOTS.iter().map(|r| home.join(r)).collect()
}

/// One level under each root: folders with a `.git`, ranked. `today` is
/// `YYYY-MM-DD` in local time.
pub fn scan(roots: &[PathBuf], today: &str) -> Vec<Project> {
    let found = roots
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(".git").exists())
        .map(|path| project(&path, today))
        .collect();
    onboarding::rank(found)
}

/// One folder as a project, with its commit days.
pub fn project(path: &Path, today: &str) -> Project {
    let dates = commit_dates(path);
    let dates: Vec<&str> = dates.lines().collect();
    Project {
        name: path
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        path: path.display().to_string(),
        days: onboarding::commit_days(&dates),
        dots: onboarding::week_dots(today, &dates),
    }
}

/// The author date of each commit of the last week, one `YYYY-MM-DD` a line.
/// A repo git cannot read has no commits.
fn commit_dates(path: &Path) -> String {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args([
            "log",
            "--since=7.days",
            "--format=%ad",
            "--date=format-local:%Y-%m-%d",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// Today's date in local time, `YYYY-MM-DD`.
pub fn today() -> String {
    Command::new("date")
        .arg("+%F")
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}
