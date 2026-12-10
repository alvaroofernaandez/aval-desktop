//! Where core's socket lives (docs/core-contract.md section 2).

use std::path::PathBuf;

/// The socket path core listens on, from the variables `var` looks up.
/// `None` when neither an absolute XDG variable nor `HOME` is set.
pub fn socket_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let absolute = |key| var(key).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(runtime) = absolute("XDG_RUNTIME_DIR") {
        return Some(runtime.join("aval/core.sock"));
    }
    let state = absolute("XDG_STATE_HOME")
        .or_else(|| var("HOME").map(|h| PathBuf::from(h).join(".local/state")))?;
    Some(state.join("aval/core/core.sock"))
}
