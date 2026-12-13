use aval_desktop_core::update::*;

const SUMS: &str =
    "aaa111  aval-desktop-0.6.0-macos.zip\nbbb222  aval-desktop-0.6.0-linux.tar.gz\n";

fn ctx<'a>(skipped: Option<&'a str>) -> Context<'a> {
    Context {
        current: "0.5.0",
        skipped,
    }
}

fn found(latest: &str) -> Event {
    Event::Checked(Ok(latest.into()))
}

fn downloaded(sha: &str) -> Event {
    Event::Downloaded {
        asset: "aval-desktop-0.6.0-macos.zip".into(),
        sha256: sha.into(),
        sums: SUMS.into(),
    }
}

#[test]
fn versions_compare_by_number_not_by_text() {
    assert!(is_newer("0.5.0", "0.6.0"));
    assert!(is_newer("0.9.0", "v0.10.0"));
    assert!(!is_newer("0.6.0", "0.6.0"));
    assert!(!is_newer("0.6.1", "0.6.0"));
    assert!(!is_newer("0.5.0", "garbage"));
}

#[test]
fn a_check_is_due_after_the_cache_expires() {
    assert!(check_due(100, None));
    assert!(!check_due(CACHE_SECS - 1, Some(0)));
    assert!(check_due(CACHE_SECS, Some(0)));
}

#[test]
fn the_pill_goes_through_its_four_states() {
    let none = Update::Idle;
    assert_eq!(none.pill(), None);

    let available = none.step(found("0.6.0"), &ctx(None));
    assert_eq!(
        available.pill().map(|p| (p.label_key, p.version)),
        Some(("update.pill.available", "0.6.0".to_string()))
    );

    let downloading = available
        .step(Event::Start, &ctx(None))
        .step(Event::Progress(62), &ctx(None));
    let pill = downloading.pill().unwrap();
    assert_eq!(pill.label_key, "update.pill.updating");
    assert_eq!(pill.percent, Some(62));

    let ready = downloading
        .step(downloaded("aaa111"), &ctx(None))
        .step(Event::Installed, &ctx(None));
    assert_eq!(ready.pill().unwrap().label_key, "update.pill.restart");
}

#[test]
fn an_older_or_equal_release_leaves_no_pill() {
    let got = Update::Idle.step(found("0.5.0"), &ctx(None));
    assert_eq!(got, Update::Idle);
}

#[test]
fn skipping_a_version_hides_the_pill_for_that_version_only() {
    let skipped = Update::Idle.step(found("0.6.0"), &ctx(Some("0.6.0")));
    assert_eq!(skipped.pill(), None);
    let newer = Update::Idle.step(found("0.7.0"), &ctx(Some("0.6.0")));
    assert!(newer.pill().is_some());
}

#[test]
fn a_download_whose_sha_differs_installs_nothing() {
    let got = Update::Idle
        .step(found("0.6.0"), &ctx(None))
        .step(Event::Start, &ctx(None))
        .step(downloaded("ffffff"), &ctx(None));
    assert_eq!(got, Update::Failed(Failure::ChecksumMismatch));
    assert_eq!(got.pill(), None);
    // A stray install event cannot move a failed update on.
    assert_eq!(
        got.clone().step(Event::Installed, &ctx(None)),
        Update::Failed(Failure::ChecksumMismatch)
    );
}

#[test]
fn a_failed_check_keeps_its_cause() {
    let got = Update::Idle.step(Event::Checked(Err(Failure::Offline)), &ctx(None));
    assert_eq!(got, Update::Failed(Failure::Offline));
}

#[test]
fn verify_matches_only_the_named_asset() {
    assert!(verify("aval-desktop-0.6.0-macos.zip", "aaa111", SUMS));
    assert!(!verify("aval-desktop-0.6.0-macos.zip", "bbb222", SUMS));
    assert!(!verify("missing.zip", "aaa111", SUMS));
    assert!(verify("aval-desktop-0.6.0-macos.zip", "AAA111", SUMS));
}

const RELEASE: &str = r#"{
  "tag_name": "v0.6.0",
  "draft": false,
  "prerelease": false,
  "assets": [
    {"name": "SHA256SUMS", "size": 90},
    {"name": "aval-desktop-0.6.0-macos-arm64.tar.gz", "size": 4096}
  ]
}"#;

#[test]
fn parses_the_latest_release() {
    assert_eq!(
        parse_latest(RELEASE),
        Ok(Latest {
            version: "0.6.0".into(),
            size: 4096
        })
    );
}

#[test]
fn a_release_that_cannot_be_installed_is_a_failed_check() {
    let no_archive = r#"{"tag_name": "v0.6.0", "assets": [{"name": "SHA256SUMS", "size": 9}]}"#;
    let no_sums = RELEASE.replace("SHA256SUMS", "other");
    let bad_tag = RELEASE.replace("v0.6.0", "nightly");
    for text in [
        no_archive,
        no_sums.as_str(),
        bad_tag.as_str(),
        "not json",
        "{}",
    ] {
        assert!(
            matches!(parse_latest(text), Err(Failure::Check(_))),
            "{text}"
        );
    }
}

#[test]
fn http_status_maps_to_a_failure() {
    assert_eq!(failure_of_status(403), Failure::RateLimited);
    assert_eq!(failure_of_status(429), Failure::RateLimited);
    assert_eq!(failure_of_status(404), Failure::Check("HTTP 404".into()));
    assert_eq!(failure_of_status(500), Failure::Check("HTTP 500".into()));
}

#[test]
fn asset_names_follow_the_release_workflow() {
    assert_eq!(asset_name("0.6.0"), "aval-desktop-0.6.0-macos-arm64.tar.gz");
    assert_eq!(SUMS_ASSET, "SHA256SUMS");
    assert_eq!(
        download_url("https://github.com/o/r", "0.6.0", SUMS_ASSET),
        "https://github.com/o/r/releases/download/v0.6.0/SHA256SUMS"
    );
}

#[test]
fn the_repository_slug_comes_from_the_cargo_url() {
    assert_eq!(
        repo_slug("https://github.com/alvaroofernaandez/aval-desktop"),
        Some("alvaroofernaandez/aval-desktop".into())
    );
    assert_eq!(repo_slug("https://github.com/o/r.git/"), Some("o/r".into()));
    assert_eq!(repo_slug("https://example.com/o/r"), None);
    assert_eq!(repo_slug(""), None);
}

#[test]
fn bundle_root_rejects_translocation_and_loose_binaries() {
    assert_eq!(
        bundle_root("/Applications/aval desktop.app/Contents/MacOS/aval-desktop"),
        Ok("/Applications/aval desktop.app".into())
    );
    assert_eq!(
        bundle_root(
            "/private/var/folders/x/AppTranslocation/ABC/d/aval desktop.app/Contents/MacOS/aval-desktop"
        ),
        Err(Failure::Translocated)
    );
    assert_eq!(
        bundle_root("/repo/target/debug/aval-desktop"),
        Err(Failure::CannotReplace)
    );
}
