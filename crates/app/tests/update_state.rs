//! What the updater remembers in `state.json`, and when it asks the network
//! (#37): the skipped version, the 6 h cache, the failed check that leaves
//! the cache alone. The feed is a local fake; port 1 stands for "no request".

mod support {
    pub mod http;
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use aval_desktop::features::app_life::feed::Feed;
use aval_desktop::features::app_life::updater::Updater;
use aval_desktop::features::settings::store::{load_state, save_state};
use aval_desktop_core::settings::State;
use aval_desktop_core::update::{CACHE_SECS, Event, Failure};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use futures::executor::block_on;
use support::http::{Reply, serve};

const RELEASE: &str = r#"{"tag_name":"v0.6.0","assets":[
  {"name":"SHA256SUMS","size":90},
  {"name":"aval-desktop-0.6.0-macos-arm64.tar.gz","size":4096}]}"#;
const NOW: u64 = 1_700_000_000;

fn feed(api: &str) -> Feed {
    Feed {
        api: api.into(),
        repo: "https://github.com/o/r".into(),
        timeout_secs: 2,
    }
}

fn updater(api: &str, state: &Path) -> Updater {
    Updater::new(feed(api), Some(state.to_path_buf()), None, false)
}

fn release_api() -> String {
    serve(HashMap::from([(
        "/repos/o/r/releases/latest".to_string(),
        Reply::Ok(RELEASE.as_bytes().to_vec()),
    )]))
}

fn all(rx: UnboundedReceiver<Event>) -> Vec<Event> {
    block_on(rx.collect())
}

fn state_file() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    (dir, path)
}

#[test]
fn an_updater_that_is_off_does_nothing() {
    let off = Updater::off();
    assert!(off.check(true, NOW).is_none());
    assert!(off.download("0.6.0").is_none());
    assert_eq!(off.skipped(), None);
}

#[test]
fn a_skipped_version_survives_a_restart_and_keeps_the_rest_of_the_state() {
    let (_dir, path) = state_file();
    let before = State {
        last_space: Some("w1".into()),
        ..State::default()
    };
    save_state(&path, &before).unwrap();
    updater("http://127.0.0.1:1", &path).remember_skip("0.6.0");
    let again = updater("http://127.0.0.1:1", &path);
    assert_eq!(again.skipped().as_deref(), Some("0.6.0"));
    let state = load_state(&path);
    assert_eq!(state.last_space.as_deref(), Some("w1"));
}

#[test]
fn a_check_asks_the_feed_and_remembers_what_it_found() {
    let (_dir, path) = state_file();
    let u = updater(&release_api(), &path);
    let events = all(u.check(false, NOW).unwrap());
    assert_eq!(events, [Event::Checked(Ok("0.6.0".into()))]);
    let state = load_state(&path);
    assert_eq!(state.last_check, Some(NOW));
    assert_eq!(state.latest_version.as_deref(), Some("0.6.0"));
}

#[test]
fn a_fresh_cache_answers_without_a_request() {
    let (_dir, path) = state_file();
    let cached = State {
        last_check: Some(NOW - CACHE_SECS + 60),
        latest_version: Some("0.6.0".into()),
        ..State::default()
    };
    save_state(&path, &cached).unwrap();
    // Port 1 refuses: a request would give Offline.
    let u = updater("http://127.0.0.1:1", &path);
    let events = all(u.check(false, NOW).unwrap());
    assert_eq!(events, [Event::Checked(Ok("0.6.0".into()))]);
}

#[test]
fn a_forced_check_ignores_the_cache() {
    let (_dir, path) = state_file();
    let cached = State {
        last_check: Some(NOW),
        latest_version: Some("0.5.9".into()),
        ..State::default()
    };
    save_state(&path, &cached).unwrap();
    let u = updater(&release_api(), &path);
    let events = all(u.check(true, NOW + 1).unwrap());
    assert_eq!(events, [Event::Checked(Ok("0.6.0".into()))]);
}

#[test]
fn a_failed_check_leaves_the_cache_alone() {
    let (_dir, path) = state_file();
    let u = updater("http://127.0.0.1:1", &path);
    let events = all(u.check(false, NOW).unwrap());
    assert_eq!(events, [Event::Checked(Err(Failure::Offline))]);
    assert_eq!(load_state(&path).last_check, None);
}

#[test]
fn a_loose_binary_cannot_be_replaced() {
    let (_dir, path) = state_file();
    let loose = Some(PathBuf::from("/repo/target/debug/aval-desktop"));
    let u = Updater::new(feed("http://127.0.0.1:1"), Some(path), loose, false);
    assert_eq!(
        all(u.download("0.6.0").unwrap()),
        [Event::Failed(Failure::CannotReplace)]
    );
}
