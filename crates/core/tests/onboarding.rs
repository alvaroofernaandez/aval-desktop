//! The pure rules of the first-run welcome (#24): the scan ranking, the
//! version rule and the rows of step 1.

use aval_desktop_core::onboarding::{
    Advance, Check, CheckState, Failure, Flow, Next, Project, Responds, Semver, Setup, Source,
    Status, Step, Value, Version, commit_days, first_run, parse_semver, rank, responds, source,
    version_check, week_dots,
};
use aval_desktop_core::settings::{KeyStyle, Settings, Theme};
use std::path::Path;

fn project(name: &str, days: u8) -> Project {
    Project {
        name: name.into(),
        path: format!("/code/{name}"),
        days,
        dots: [false; 7],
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

/// aval prints a release as `aval 0.6.1 (darwin/arm64)` and a pre-release as `aval 0.7.0-rc.1 (...)`
/// (cmd/aval/version.go, no `v`). A pre-release of the minimum comes before the minimum.
#[test]
fn version_check_rejects_a_prerelease_of_the_minimum() {
    let old = Semver {
        major: 0,
        minor: 6,
        patch: 0,
    };
    assert_eq!(
        version_check("aval 0.6.0-rc.1 (darwin/arm64)\n  channel: prerelease\n"),
        Version::Old(old)
    );
    assert_eq!(version_check("aval 0.6.0-beta.2"), Version::Old(old));
    assert_eq!(
        version_check("aval 0.7.0-rc.1 (darwin/arm64)"),
        Version::Current,
        "a pre-release of a later version is later than the minimum"
    );
    assert_eq!(
        version_check("aval 0.6.1 (darwin/arm64)\n  channel: stable\n"),
        Version::Current
    );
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

#[test]
fn the_flow_walks_three_steps_and_finishes() {
    let mut flow = Flow::default();
    assert_eq!(flow.step, Step::Connect);
    assert_eq!(flow.advance(), Advance::Moved);
    assert_eq!(flow.step, Step::Theme);
    assert_eq!(flow.advance(), Advance::Moved);
    assert_eq!(flow.step, Step::Space);
    assert_eq!(flow.advance(), Advance::Finished);
    assert_eq!(flow.step, Step::Space);
}

#[test]
fn back_stops_at_the_first_step() {
    let mut flow = Flow::default();
    flow.back();
    assert_eq!(flow.step, Step::Connect);
    flow.advance();
    flow.back();
    assert_eq!(flow.step, Step::Connect);
    assert_eq!(Step::Space.number(), 3);
}

#[test]
fn continue_waits_for_the_checks_only_on_step_one() {
    let mut flow = Flow::default();
    assert!(!flow.can_continue(false));
    assert!(flow.can_continue(true));
    flow.advance();
    assert!(flow.can_continue(false));
}

#[test]
fn week_dots_mark_the_days_with_commits_ending_today() {
    let dots = week_dots(
        "2026-12-13",
        &["2026-12-13", "2026-12-11", "2026-12-07", "2026-12-06"],
    );
    // Index 6 is today; 2026-12-07 is six days back (index 0); 12-06 is out.
    assert_eq!(dots, [true, false, false, false, true, false, true]);
}

#[test]
fn week_dots_cross_a_month_and_a_year() {
    let dots = week_dots("2027-01-02", &["2026-12-31", "2027-01-02"]);
    assert_eq!(dots, [false, false, false, false, true, false, true]);
}

fn found(n: usize) -> Vec<Project> {
    (0..n)
        .map(|i| project(&format!("p{i}"), 7 - i as u8))
        .collect()
}

#[test]
fn first_run_shows_the_welcome_until_it_is_seen() {
    let mut settings = Settings::default();
    assert!(first_run(&settings));
    settings.onboarding.seen = true;
    assert!(!first_run(&settings));
}

#[test]
fn a_new_setup_is_checking_and_continue_waits() {
    let setup = Setup::new(Theme::System, KeyStyle::Standard);
    assert!(setup.checking);
    assert!(!setup.can_continue());
    assert_eq!(setup.check, Check::default());
}

#[test]
fn a_failed_check_still_lets_the_person_continue() {
    let mut setup = Setup::new(Theme::System, KeyStyle::Standard);
    let mut check = Check::default();
    check.rows[0] = CheckState::Fail(Failure::NotFound);
    setup.finish_checks(check);
    assert!(!setup.checking);
    assert!(!setup.check.connected());
    assert!(setup.can_continue());
}

#[test]
fn retry_starts_the_checks_again_from_pending() {
    let mut setup = Setup::new(Theme::System, KeyStyle::Standard);
    let mut check = Check::default();
    check.rows[0] = CheckState::Fail(Failure::NotFound);
    setup.finish_checks(check);
    setup.retry();
    assert!(setup.checking);
    assert_eq!(setup.check, Check::default());
}

#[test]
fn the_last_step_opens_the_chosen_project() {
    let mut setup = Setup::new(Theme::System, KeyStyle::Standard);
    setup.set_projects(found(3));
    setup.pick_folder(1);
    assert_eq!(setup.on_continue(), Next::Step);
    assert_eq!(setup.on_continue(), Next::Step);
    let Next::Open(Some(chosen)) = setup.on_continue() else {
        panic!("want a project");
    };
    assert_eq!(chosen.name, "p1");
}

#[test]
fn with_no_projects_the_last_step_opens_nothing() {
    let mut setup = Setup::new(Theme::System, KeyStyle::Standard);
    setup.on_continue();
    setup.on_continue();
    assert_eq!(setup.on_continue(), Next::Open(None));
}

#[test]
fn picking_a_folder_past_the_list_is_ignored() {
    let mut setup = Setup::new(Theme::System, KeyStyle::Standard);
    setup.set_projects(found(2));
    setup.pick_folder(5);
    assert_eq!(setup.folder, 0);
}

#[test]
fn new_projects_reset_the_choice() {
    let mut setup = Setup::new(Theme::System, KeyStyle::Standard);
    setup.set_projects(found(3));
    setup.pick_folder(2);
    setup.set_projects(found(1));
    assert_eq!(setup.folder, 0);
}

#[test]
fn a_welcome_with_the_intro_starts_on_it_and_leaves_it_once() {
    let mut setup = Setup::new(Theme::Dark, KeyStyle::Standard).with_intro(true);
    assert!(setup.intro);
    setup.end_intro();
    assert!(!setup.intro);
    assert_eq!(setup.flow.step, Step::Connect);
}

#[test]
fn a_welcome_without_the_intro_opens_on_the_setup() {
    let setup = Setup::new(Theme::Dark, KeyStyle::Standard).with_intro(false);
    assert!(!setup.intro);
}

/// The line under the rows on the Onboarding board: "Buscando aval…" before anything came back,
/// "Comprobando aval…" while rows are still coming, "Conectado a aval." when all four passed.
#[test]
fn the_status_line_follows_the_rows() {
    let mut check = Check::default();
    assert_eq!(check.status(), Status::Searching);
    check.rows[0] = CheckState::Ok(Value::Yes);
    assert_eq!(check.status(), Status::Checking);
    check.rows[1] = CheckState::Ok(Value::Yes);
    check.rows[2] = CheckState::Ok(Value::Yes);
    assert_eq!(check.status(), Status::Checking, "one row is still pending");
    check.rows[3] = CheckState::Ok(Value::Yes);
    assert_eq!(check.status(), Status::Connected);
    check.rows[1] = CheckState::Fail(Failure::TooOld);
    assert_eq!(check.status(), Status::Failed);
    check.rows[3] = CheckState::Skipped;
    assert_eq!(check.status(), Status::Failed, "a failure wins over a skip");
}
