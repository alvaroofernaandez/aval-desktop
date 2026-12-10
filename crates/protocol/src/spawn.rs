//! Starting core when its socket is absent (ADR 0002, Lifecycle).

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Separates what the profile prints from the environment.
const MARKER: &str = "__AVAL_DESKTOP_ENV__";

/// The user's environment from a login shell; `None` when it fails or takes
/// longer than `timeout`, and the caller then uses its own.
pub fn login_env(shell: &Path, timeout: Duration) -> Option<HashMap<String, String>> {
    let mut child = Command::new(shell)
        .args(["-i", "-l", "-c", &format!("printf {MARKER}; env -0")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut out = Vec::new();
        let _ = tx.send(stdout.read_to_end(&mut out).map(|_| out));
    });
    let out = match rx.recv_timeout(timeout) {
        Ok(Ok(out)) => out,
        _ => {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
    };
    let _ = child.wait();
    let text = String::from_utf8_lossy(&out);
    let (_, vars) = text.split_once(MARKER)?;
    Some(
        vars.split('\0')
            .filter_map(|pair| pair.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
    )
}

/// The `aval` binary: the `core.aval_path` setting, else the first
/// executable `aval` on `path`.
pub fn find_aval(setting: Option<&Path>, path: &str) -> Option<PathBuf> {
    if let Some(pinned) = setting {
        return Some(pinned.to_path_buf());
    }
    path.split(':')
        .map(|dir| Path::new(dir).join("aval"))
        .find(|candidate| {
            fs::metadata(candidate)
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        })
}

/// Spawns `aval ctl serve` detached, in a new session, with stdin from
/// `/dev/null` and stdout and stderr appended to `log`. Never a pipe: core
/// would get SIGPIPE once the app quits. Core outlives the client.
pub fn start_core(aval: &Path, env: &HashMap<String, String>, log: &Path) -> io::Result<()> {
    if let Some(dir) = log.parent() {
        fs::create_dir_all(dir)?;
    }
    let out = OpenOptions::new().create(true).append(true).open(log)?;
    let mut command = Command::new(aval);
    command
        .args(["ctl", "serve"])
        .env_clear()
        .envs(env)
        .stdin(Stdio::null())
        .stdout(out.try_clone()?)
        .stderr(out);
    // SAFETY: setsid is async-signal-safe, as pre_exec requires.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    // Reap core if it exits while the app runs; it is never killed.
    thread::spawn(move || child.wait());
    Ok(())
}
