use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use aval_desktop_protocol::aval_version::{AvalVersion, parse, read};

fn sample(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/samples")
        .join(name);
    fs::read_to_string(path).unwrap()
}

/// Written by a child shell, as in `spawn.rs`: no write fd leaks into a fork.
fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    let status = Command::new("/bin/sh")
        .args(["-c", r#"printf '%s' "$2" > "$1" && chmod 755 "$1""#, "sh"])
        .arg(&path)
        .arg(format!("#!/bin/sh\n{body}\n"))
        .status()
        .unwrap();
    assert!(status.success());
    path
}

#[test]
fn aval_version_sample_parses() {
    let text = sample("aval-version-dev.txt");
    let dev = parse(&text);
    assert_eq!(
        dev,
        AvalVersion {
            text,
            headline: "aval dev (darwin/arm64)".into(),
            commit: Some("8f7b3c5".into()),
            built: Some("2026-12-07T20:59:57Z".into()),
            channel: Some("dev".into()),
        }
    );
    // The release and pre-release samples follow `cmd/aval/version.go`: `aval <version> (<os>/<arch>)`,
    // the version without a `v`. Only the dev sample is real output of an installed binary.
    let release = parse(&sample("aval-version-release.txt"));
    assert_eq!(release.headline, "aval 0.6.1 (darwin/arm64)");
    assert_eq!(release.channel.as_deref(), Some("stable"));
    let pre = parse(&sample("aval-version-prerelease.txt"));
    assert_eq!(pre.headline, "aval 0.7.0-rc.1 (darwin/arm64)");
    assert_eq!(pre.channel.as_deref(), Some("prerelease"));
}

#[test]
fn text_without_fields_keeps_its_first_line() {
    let bare = parse("aval 0.6.0\n");
    assert_eq!(bare.headline, "aval 0.6.0");
    assert_eq!(bare.commit, None);
}

#[test]
fn read_runs_aval_version_and_returns_its_output() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(
        dir.path(),
        "aval",
        r#"[ "$1" = version ] && printf 'aval v0.5.9\n'"#,
    );
    let got = read(&aval, &HashMap::new()).unwrap();
    assert_eq!(got.headline, "aval v0.5.9");
}

#[test]
fn read_fails_when_the_command_does_not_exist() {
    assert!(read(Path::new("/nonexistent/aval"), &HashMap::new()).is_err());
}

#[test]
fn read_fails_when_aval_exits_with_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "aval", "exit 3");
    assert!(read(&aval, &HashMap::new()).is_err());
}

/// Against the real binary, where one is installed: the headline starts with `aval ` and the
/// three fields are there. Skipped (it passes) on a machine without `aval` on the `PATH`.
#[test]
fn an_installed_aval_prints_the_fields_the_reader_expects() {
    let Ok(real) = read(Path::new("aval"), &std::env::vars().collect()) else {
        eprintln!("skipped: no `aval` on the PATH");
        return;
    };
    assert!(real.headline.starts_with("aval "), "{}", real.headline);
    assert!(real.commit.is_some() && real.built.is_some() && real.channel.is_some());
}
