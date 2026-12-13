use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use aval_desktop_protocol::usage_cli::*;

fn sample(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/samples")
        .join(name);
    fs::read_to_string(path).unwrap()
}

#[test]
fn usage_5h_sample_parses() {
    let report = parse_report(&sample("aval-usage-5h.json")).unwrap();
    assert_eq!(report.billing, Billing::Subscription);
    let block = report.block.expect("block_5h");
    assert!(block.active);
    assert_eq!(block.start, "2026-12-13T13:00:00Z");
    assert_eq!(block.end, "2026-12-13T18:00:00Z");
    assert_eq!(block.remaining_seconds, 16777);
    assert_eq!(block.share_percent, None);
}

#[test]
fn usage_by_day_sample_parses() {
    let report = parse_report(&sample("aval-usage-day.json")).unwrap();
    assert_eq!(report.days.len(), 7);
    assert_eq!(report.days[0].key, "2026-12-06");
    assert_eq!(report.days[0].total, 207_103_212);
    assert_eq!(report.days[0].cost_usd, None);
    assert!(report.block.is_some());

    let api = parse_report(&sample("aval-usage-day-api.json")).unwrap();
    assert_eq!(api.billing, Billing::Api);
    assert_eq!(api.days[0].cost_usd, Some(0.42));
    assert_eq!(api.days[1].cost_usd, None);
    assert_eq!(api.block.unwrap().share_percent, Some(40.5));
}

#[test]
fn text_that_is_not_the_report_is_an_error() {
    assert!(parse_report("usage: aval usage [--by ...]").is_err());
    assert!(parse_report(r#"{"billing":"api"}"#).is_err());
}

#[test]
fn billing_read_from_config_sample() {
    assert_eq!(
        billing_from_config(&sample("aval-config.txt")),
        Some(Billing::Api)
    );
    assert_eq!(
        billing_from_config("usage.billing = subscription\n"),
        Some(Billing::Subscription)
    );
    assert_eq!(billing_from_config("theme = dark\n"), None);
    assert_eq!(billing_from_config("usage.billing = free\n"), None);
}

/// Written by a child shell, as in `aval_version.rs`.
fn script(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("aval");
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
fn read_runs_aval_usage_and_parses_it() {
    let dir = tempfile::tempdir().unwrap();
    let sample = dir.path().join("sample.json");
    fs::write(&sample, self::sample("aval-usage-day-api.json")).unwrap();
    let aval = script(
        dir.path(),
        &format!(
            r#"[ "$*" = "usage --window 7d --by day --json" ] && cat '{}'"#,
            sample.display()
        ),
    );
    let report = read(&aval, &HashMap::new()).unwrap();
    assert_eq!(report.billing, Billing::Api);
    assert_eq!(report.days.len(), 2);
}

#[test]
fn read_fails_when_aval_exits_non_zero() {
    let dir = tempfile::tempdir().unwrap();
    let aval = script(dir.path(), "exit 3");
    assert!(read(&aval, &HashMap::new()).is_err());
}
