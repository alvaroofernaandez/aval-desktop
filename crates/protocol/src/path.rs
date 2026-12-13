//! Where core's socket lives (docs/core-contract.md section 2).

use std::path::PathBuf;

/// The socket path core listens on, from the variables `var` looks up.
/// `None` when neither an absolute XDG variable nor `HOME` is set.
pub fn socket_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    if let Some(runtime) = absolute(&var, "XDG_RUNTIME_DIR") {
        return Some(runtime.join("aval/core.sock"));
    }
    Some(state_home(&var)?.join("aval/core/core.sock"))
}

/// The desktop's own state directory, which holds `core.log` (docs/build.md, Logs).
pub fn desktop_dir(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    Some(state_home(&var)?.join("aval/desktop"))
}

fn state_home(var: &impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    absolute(var, "XDG_STATE_HOME")
        .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local/state")))
}

fn absolute(var: &impl Fn(&str) -> Option<String>, key: &str) -> Option<PathBuf> {
    var(key).map(PathBuf::from).filter(|p| p.is_absolute())
}

/// Where core keeps one JSON file per task run (docs/core-contract.md section 11).
pub fn runs_dir(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    Some(state_home(&var)?.join("aval/runs"))
}
