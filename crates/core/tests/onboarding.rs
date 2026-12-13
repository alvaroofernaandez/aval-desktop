//! The pure rules of the first-run welcome (#24): the scan ranking, the
//! version rule and the rows of step 1.

use aval_desktop_core::onboarding::{
    Check, CheckState, Failure, Project, Responds, Semver, Source, Value, Version, commit_days,
    parse_semver, rank, responds, source, version_check,
};
use std::path::Path;

fn project(name: &str, days: u8) -> Project {
    Project {
        name: name.into(),
        path: format!("/home/me/code/{name}"),
        days,
    }
}

#[test]
fn scan_ranks_projects_by_commit_days() {
    let ranked = rank(vec![
        project("site", 1),
        project("aval", 6),
        project("zeta", 3),
        project("alpha", 3),
    ]);
    let names: Vec<_> = ranked.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["aval", "alpha", "zeta", "site"]);
}

#[test]
fn scan_lists_at_most_eight() {
    let many = (0..12).map(|i| project(&format!("p{i:02}"), i)).collect();
    let ranked = rank(many);
    assert_eq!(ranked.len(), 8);
    assert_eq!(ranked[0].days, 11);
}

#[test]
fn commit_days_counts_distinct_days() {
    let log = ["2026-12-13", "2026-12-13", "2026-12-12", "2026-12-10"];
    assert_eq!(commit_days(&log), 3);
    assert_eq!(commit_days(&[]), 0);
}

#[test]
fn version_check_accepts_0_6_0_and_rejects_0_5_9() {
    assert_eq!(version_check("aval 0.6.0"), Version::Current);
    assert_eq!(
        version_check("aval v0.7.2 (darwin/arm64)"),
        Version::Current
    );
    assert_eq!(
        version_check("aval v0.5.9"),
        Version::Old(Semver {
            major: 0,
            minor: 5,
            patch: 9
        })
    );
    assert_eq!(version_check("aval 1.0.0"), Version::Current);
}

#[test]
fn a_dev_build_without_semver_counts_as_current() {
    let dev = "aval dev (darwin/arm64)\n  commit:  8f7b3c5\n  built:   2026-12-07T20:59:57Z\n  channel: dev\n";
    assert_eq!(version_check(dev), Version::Dev);
    assert!(Version::Dev.is_ok());
    assert!(Version::Current.is_ok());
    assert!(!version_check("aval 0.5.9").is_ok());
}

#[test]
fn the_first_semver_in_the_text_wins() {
    assert_eq!(
        parse_semver("aval v0.6.1 built with go1.24.3"),
        Some(Semver {
            major: 0,
            minor: 6,
            patch: 1
        })
    );
    assert_eq!(parse_semver("no numbers here 12.5"), None);
}

#[test]
fn the_source_names_where_aval_was_found() {
    assert_eq!(
        source(Path::new("/opt/homebrew/bin/aval"), false),
        Source::Homebrew
    );
    assert_eq!(
        source(Path::new("/usr/local/bin/aval"), false),
        Source::Path
    );
    assert_eq!(
        source(Path::new("/opt/homebrew/bin/aval"), true),
        Source::Chosen
    );
}

#[test]
fn a_round_trip_under_500_ms_reads_as_instant() {
    assert_eq!(responds(120), Responds::Instant);
    assert_eq!(responds(499), Responds::Instant);
    assert_eq!(responds(500), Responds::Ms(500));
    assert_eq!(responds(812), Responds::Ms(812));
}

#[test]
fn connected_needs_every_row_ok() {
    let ok = CheckState::Ok(Value::Yes);
    let mut check = Check::default();
    assert!(!check.connected());
    check.rows = [ok.clone(), ok.clone(), ok.clone(), ok.clone()];
    assert!(check.connected());
    check.rows[1] = CheckState::Fail(Failure::TooOld);
    assert!(!check.connected());
}

#[test]
fn a_skipped_row_is_not_connected() {
    let ok = CheckState::Ok(Value::Yes);
    let check = Check {
        rows: [ok.clone(), ok.clone(), CheckState::Skipped, ok],
    };
    assert!(!check.connected());
}
