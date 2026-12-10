//! `review.watch` on a subscribed connection: replies and events share one
//! reader (docs/core-contract.md, section 8).

use std::path::PathBuf;
use std::time::Duration;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::fake::{FakeCore, Script};

fn serve(name: &str) -> (tempfile::TempDir, FakeCore) {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![Script::load(&path).unwrap()]).unwrap();
    (dir, core)
}

fn changed() -> Event {
    Event::DiffChanged {
        root: "/private/w".into(),
    }
}

#[test]
fn an_event_sent_before_the_reply_is_not_lost() {
    let (_dir, core) = serve("watch");
    let mut watch = Connection::open(core.socket())
        .unwrap()
        .watch("/w")
        .unwrap();
    let wait = Duration::from_secs(5);
    assert_eq!(watch.events.recv_timeout(wait), Ok(changed()));
    assert_eq!(watch.events.recv_timeout(wait), Ok(changed()));
    // An event this client does not know comes through as `Unknown`.
    assert_eq!(watch.events.recv_timeout(wait), Ok(Event::Unknown));
    assert_eq!(watch.events.recv_timeout(wait), Ok(changed()));
    watch.unwatch("/w").unwrap();
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn a_refused_watch_is_the_core_error() {
    let (_dir, core) = serve("watch-refused");
    let err = Connection::open(core.socket())
        .unwrap()
        .watch("/tmp")
        .map(|_| ())
        .unwrap_err();
    match err {
        ClientError::Core(e) => assert_eq!(e.code, ErrorCode::BadRequest),
        other => panic!("{other:?}"),
    }
    assert_eq!(core.finish(), Ok(()));
}
