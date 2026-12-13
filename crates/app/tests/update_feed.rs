//! The update check against a local fake of the GitHub API (#37, #38).

mod support {
    pub mod http;
}

use std::collections::HashMap;

use aval_desktop::features::app_life::feed::{Feed, fetch};
use aval_desktop_core::update::{Failure, Latest};
use support::http::{Reply, serve};

const RELEASE: &str = r#"{"tag_name":"v0.6.0","assets":[
  {"name":"SHA256SUMS","size":90},
  {"name":"aval-desktop-0.6.0-macos-arm64.tar.gz","size":4096}]}"#;

const LATEST: &str = "/repos/o/r/releases/latest";

fn feed(api: String) -> Feed {
    Feed {
        api,
        repo: "https://github.com/o/r".into(),
        timeout_secs: 2,
    }
}

fn api(reply: Reply) -> String {
    serve(HashMap::from([(LATEST.to_string(), reply)]))
}

#[test]
fn the_check_reads_the_latest_release() {
    let api = api(Reply::Ok(RELEASE.as_bytes().to_vec()));
    assert_eq!(
        fetch(&feed(api)),
        Ok(Latest {
            version: "0.6.0".into(),
            size: 4096
        })
    );
}

#[test]
fn a_403_is_the_rate_limit() {
    assert_eq!(
        fetch(&feed(api(Reply::Status(403)))),
        Err(Failure::RateLimited)
    );
}

#[test]
fn another_status_names_itself() {
    assert_eq!(
        fetch(&feed(api(Reply::Status(500)))),
        Err(Failure::Check("HTTP 500".into()))
    );
}

#[test]
fn a_refused_connection_is_offline() {
    // Nothing listens on port 1.
    assert_eq!(
        fetch(&feed("http://127.0.0.1:1".into())),
        Err(Failure::Offline)
    );
}

#[test]
fn a_server_that_never_answers_times_out() {
    let mut f = feed(api(Reply::Silent));
    f.timeout_secs = 1;
    assert_eq!(fetch(&f), Err(Failure::Check("timeout".into())));
}
