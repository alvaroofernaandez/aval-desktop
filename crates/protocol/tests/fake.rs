use std::io::{BufReader, ErrorKind, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::framing::read_line;
use serde_json::{Value, json};

fn fixture(name: &str) -> Script {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    Script::load(&path).unwrap()
}

fn exchange(stream: &mut UnixStream, request: Value) -> Option<Value> {
    // A closed connection can refuse the write, and on Linux a peer that
    // closes with unread input resets the read: both mean the end.
    let _ = writeln!(stream, "{request}");
    let line = match read_line(&mut BufReader::new(stream.try_clone().unwrap())) {
        Err(e) if e.kind() == ErrorKind::ConnectionReset => return None,
        read => read.unwrap()?,
    };
    Some(serde_json::from_slice(&line).unwrap())
}

#[test]
fn a_bound_id_comes_back_in_the_reply() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hello")]).unwrap();
    let mut stream = UnixStream::connect(core.socket()).unwrap();
    let reply = exchange(
        &mut stream,
        json!({"id": 7, "method": "hello", "params": {"version": 1}, "extra": true}),
    );
    assert_eq!(reply, Some(json!({"id": 7, "result": {"version": 1}})));
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn a_recv_that_does_not_match_names_the_fixture_line() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![fixture("hello")]).unwrap();
    let mut stream = UnixStream::connect(core.socket()).unwrap();
    let reply = exchange(&mut stream, json!({"id": 1, "method": "ls"}));
    assert_eq!(reply, None);
    let err = core.finish().unwrap_err();
    assert!(err.starts_with("hello.jsonl:1:"), "{err}");
}

#[test]
fn close_ends_the_connection_and_each_script_takes_one_connection() {
    let close = Script::parse("close.jsonl", r#"{"close": true}"#).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![close, fixture("hello")]).unwrap();
    let mut first = UnixStream::connect(core.socket()).unwrap();
    assert_eq!(
        exchange(&mut first, json!({"id": 1, "method": "hello"})),
        None
    );
    let mut second = UnixStream::connect(core.socket()).unwrap();
    let reply = exchange(
        &mut second,
        json!({"id": 2, "method": "hello", "params": {"version": 1}}),
    );
    assert_eq!(reply, Some(json!({"id": 2, "result": {"version": 1}})));
    assert_eq!(core.finish(), Ok(()));
}
