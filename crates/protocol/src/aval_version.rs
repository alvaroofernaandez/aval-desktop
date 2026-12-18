//! `aval version`: runs it and reads the lines. The format is not pinned
//! yet (#3, #31). `tests/samples/aval-version-dev.txt` is the output of an
//! installed binary; the release and pre-release samples follow aval's
//! `cmd/aval/version.go` (`aval <version> (<os>/<arch>)`, no `v`). The number
//! itself is read by `aval_desktop_core::onboarding::version_check`.

use std::collections::HashMap;
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvalVersion {
    /// The whole output, for `version_check`.
    pub text: String,
    /// The first line, as printed.
    pub headline: String,
    pub commit: Option<String>,
    pub built: Option<String>,
    pub channel: Option<String>,
}

/// How long `aval version` may take: it prints and exits.
const TIMEOUT: Duration = Duration::from_secs(5);

pub fn parse(text: &str) -> AvalVersion {
    let field = |name: &str| {
        text.lines().find_map(|line| {
            let (key, value) = line.trim().split_once(':')?;
            (key == name).then(|| value.trim().to_string())
        })
    };
    AvalVersion {
        text: text.to_string(),
        headline: text.lines().next().unwrap_or_default().trim().to_string(),
        commit: field("commit"),
        built: field("built"),
        channel: field("channel"),
    }
}

/// Runs `aval version` with `env` (the login environment) and reads what it
/// prints. An error: it did not start, did not end in time, or exited non-zero.
pub fn read(aval: &Path, env: &HashMap<String, String>) -> io::Result<AvalVersion> {
    capture(aval, env, &["version"], TIMEOUT).map(|text| parse(&text))
}

/// Runs `aval args` with `env` and returns its stdout; an error when it did
/// not start, did not end within `timeout`, or exited non-zero.
pub(crate) fn capture(
    aval: &Path,
    env: &HashMap<String, String>,
    args: &[&str],
    timeout: Duration,
) -> io::Result<String> {
    let label = args.first().copied().unwrap_or_default();
    let mut child = Command::new(aval)
        .args(args)
        .env_clear()
        .envs(env)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        stdout.read_to_string(&mut text).map(|_| text)
    });
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                format!("aval {label} timed out"),
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let text = reader
        .join()
        .map_err(|_| io::Error::other("reader panicked"))??;
    if !status.success() {
        return Err(io::Error::other(format!(
            "aval {label} exited with {status}"
        )));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// `read` leans on `capture`'s deadline: a hanging `aval version` must not hang the card.
    #[test]
    fn capture_gives_up_at_its_timeout_and_reads_what_ends_in_time() {
        let dir = std::env::temp_dir().join(format!("aval-capture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = |name: &str, body: &str| {
            let path = dir.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path
        };
        let env = HashMap::new();
        let slow = script("slow", "exec sleep 30");
        let started = Instant::now();
        let err = capture(&slow, &env, &["version"], Duration::from_millis(300))
            .expect_err("a command that hangs is an error");
        assert_eq!(err.kind(), io::ErrorKind::TimedOut);
        assert!(started.elapsed() < Duration::from_secs(5));
        let quick = script("quick", r#"echo "$@""#);
        let out = capture(&quick, &env, &["version"], Duration::from_secs(5)).unwrap();
        assert_eq!(out.trim(), "version");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
