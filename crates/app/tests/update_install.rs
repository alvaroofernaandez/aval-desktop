//! Download, verify and install against a local fake of the release assets
//! (#37, #38). The bundle on disk changes only after the checksum matches.

mod support {
    pub mod http;
}

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use aval_desktop::features::app_life::download::{Target, run};
use aval_desktop::features::app_life::feed::Feed;
use aval_desktop_core::update::{Event, Failure, Latest, SUMS_ASSET, asset_name};
use sha2::{Digest, Sha256};
use support::http::{Reply, serve};

const NAME: &str = "aval desktop.app";

struct Setup {
    dir: tempfile::TempDir,
    feed: Feed,
    latest: Latest,
}

impl Setup {
    fn bundle(&self) -> std::path::PathBuf {
        self.dir.path().join("Applications").join(NAME)
    }

    fn marker(&self) -> String {
        fs::read_to_string(self.bundle().join("Contents/MacOS/aval-desktop")).unwrap()
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.dir.path().join("Applications"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        names.sort();
        names
    }
}

/// An installed bundle whose binary says `old`, and a release whose archive
/// holds a bundle that says `new`. `sum` overrides the published checksum.
fn setup(sum: Option<&str>) -> Setup {
    let dir = tempfile::tempdir().unwrap();
    let installed = dir.path().join("Applications").join(NAME);
    fs::create_dir_all(installed.join("Contents/MacOS")).unwrap();
    fs::write(installed.join("Contents/MacOS/aval-desktop"), "old").unwrap();

    let build = dir.path().join("build");
    fs::create_dir_all(build.join(NAME).join("Contents/MacOS")).unwrap();
    fs::write(build.join(NAME).join("Contents/MacOS/aval-desktop"), "new").unwrap();
    let archive = dir.path().join("release.tar.gz");
    let made = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(&build)
        .arg(NAME)
        .status()
        .unwrap();
    assert!(made.success());
    let bytes = fs::read(&archive).unwrap();

    let asset = asset_name("0.6.0");
    let real = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let sums = format!("{}  {asset}\n", sum.unwrap_or(&real));
    let base = "/o/r/releases/download/v0.6.0";
    let routes = HashMap::from([
        (format!("{base}/{asset}"), Reply::Ok(bytes.clone())),
        (format!("{base}/{SUMS_ASSET}"), Reply::Ok(sums.into_bytes())),
    ]);
    let api = serve(routes);
    Setup {
        feed: Feed {
            api: api.clone(),
            repo: format!("{api}/o/r"),
            timeout_secs: 5,
        },
        latest: Latest {
            version: "0.6.0".into(),
            size: bytes.len() as u64,
        },
        dir,
    }
}

fn install(setup: &Setup, check_signature: bool) -> Vec<Event> {
    let mut events = Vec::new();
    let target = Target {
        bundle: setup.bundle(),
        check_signature,
    };
    run(&setup.feed, &setup.latest, &target, |e| events.push(e));
    events
}

#[test]
fn a_good_download_replaces_the_bundle_and_leaves_nothing_behind() {
    let s = setup(None);
    let events = install(&s, false);
    assert_eq!(events.last(), Some(&Event::Installed), "{events:?}");
    assert!(events.contains(&Event::Progress(100)));
    assert!(
        matches!(events.iter().find(|e| matches!(e, Event::Downloaded { .. })),
        Some(Event::Downloaded { asset, .. }) if *asset == asset_name("0.6.0"))
    );
    assert_eq!(s.marker(), "new");
    assert_eq!(s.names(), [NAME], "no staging or old copy remains");
}

#[test]
fn a_sum_that_differs_installs_nothing() {
    let s = setup(Some(&"0".repeat(64)));
    let events = install(&s, false);
    // The machine turns this Downloaded into ChecksumMismatch; no Installed follows.
    assert!(events.iter().any(|e| matches!(e, Event::Downloaded { .. })));
    assert!(!events.contains(&Event::Installed), "{events:?}");
    assert_eq!(s.marker(), "old");
    assert_eq!(s.names(), [NAME]);
}

#[test]
fn a_bundle_that_fails_the_signature_check_is_not_installed() {
    let s = setup(None);
    let events = install(&s, true);
    assert_eq!(events.last(), Some(&Event::Failed(Failure::CannotReplace)));
    assert_eq!(s.marker(), "old");
    assert_eq!(s.names(), [NAME]);
}

#[cfg(unix)]
#[test]
fn a_folder_we_cannot_write_in_fails_and_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let s = setup(None);
    let apps = s.dir.path().join("Applications");
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o555)).unwrap();
    // Root ignores the mode; the check is meaningful only for a normal user.
    let writable = fs::write(apps.join(".probe"), "").is_ok();
    let events = install(&s, false);
    fs::set_permissions(&apps, fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        return;
    }
    assert_eq!(events.last(), Some(&Event::Failed(Failure::CannotReplace)));
    assert_eq!(s.marker(), "old");
}

#[test]
fn a_missing_asset_is_a_failed_download() {
    let s = setup(None);
    let feed = Feed {
        repo: format!("{}/o/missing", s.feed.api),
        ..s.feed
    };
    let mut events = Vec::new();
    let target = Target {
        bundle: s.dir.path().join("Applications").join(NAME),
        check_signature: false,
    };
    run(&feed, &s.latest, &target, |e| events.push(e));
    assert!(
        matches!(events.last(), Some(Event::Failed(Failure::Check(_)))),
        "{events:?}"
    );
    assert_eq!(
        fs::read_to_string(Path::new(&target.bundle).join("Contents/MacOS/aval-desktop")).unwrap(),
        "old"
    );
}
