//! How the open review view learns of changes (#6): `review.watch` when core
//! has it, polling when it does not. Over the fake core, which fails
//! `finish()` on any request the script does not list.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use aval_desktop::features::review::follow::{Change, watch};
use aval_desktop_protocol::fake::{FakeCore, Script};

const WATCHED: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@sub", "method": "subscribe", "params": {"terminals": ["-"]}}}
{"send": {"id": "@sub", "result": {}}}
{"recv": {"id": "@watch", "method": "review.watch", "params": {"cwd": "/w"}}}
{"send": {"id": "@watch", "result": {}}}
{"send": {"event": "diff.changed", "root": "/private/w"}}
{"send": {"event": "terminal.size", "terminal": "t1"}}
{"send": {"event": "diff.changed", "root": "/private/w"}}
{"recv": {"id": "@unwatch", "method": "review.unwatch", "params": {"cwd": "/w"}}}
"#;

const REFUSED: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
{"recv": {"id": "@sub", "method": "subscribe"}}
{"send": {"id": "@sub", "result": {}}}
{"recv": {"id": "@watch", "method": "review.watch", "params": {"cwd": "/w"}}}
{"send": {"id": "@watch", "error": {"code": "bad_request", "message": "unknown method"}}}
"#;

fn serve(script: &str) -> (tempfile::TempDir, FakeCore) {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![Script::parse("follow", script).unwrap()]).unwrap();
    (dir, core)
}

#[test]
fn a_watched_diff_reports_each_change_and_asks_nothing_else() {
    let (_dir, core) = serve(WATCHED);
    let (tx, rx) = mpsc::channel();
    let feed = watch(core.socket(), "/w", move |c| {
        let _ = tx.send(c);
    })
    .expect("core has review.watch");
    let wait = Duration::from_secs(5);
    let root = || Change::Diff("/private/w".into());
    assert_eq!(rx.recv_timeout(wait), Ok(root()));
    // `terminal.size` is not ours: the next change is the second `diff.changed`.
    assert_eq!(rx.recv_timeout(wait), Ok(root()));
    // Closing the view says `review.unwatch`, the last line of the script, and
    // the reader ends without calling back.
    drop(feed);
    assert_eq!(rx.recv_timeout(wait), Err(RecvTimeoutError::Disconnected));
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn a_refused_watch_means_polling() {
    let (_dir, core) = serve(REFUSED);
    let feed = watch(core.socket(), "/w", |_| {});
    assert!(feed.is_none());
    assert_eq!(core.finish(), Ok(()));
}
