use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aval_desktop_protocol::acp::client::AcpClient;
use aval_desktop_protocol::acp::hypothesis::ResourceLink;
use aval_desktop_protocol::acp::messages::Incoming;
use aval_desktop_protocol::fake::{Script, acp::serve};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(2);

fn over(name: &str) -> (AcpClient<std::os::unix::net::UnixStream>, impl FnOnce()) {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    let (stream, agent) = serve(Script::load(&path).unwrap());
    let end = stream.try_clone().unwrap();
    let c = AcpClient::new(stream.try_clone().unwrap(), stream);
    (c, move || {
        // Hangs up, so a script still waiting for a request fails instead of hanging.
        let _ = end.shutdown(std::net::Shutdown::Both);
        assert_eq!(agent.join().unwrap(), Ok(()))
    })
}

#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn cancel_is_a_notification_without_id() {
    let sink = Sink::default();
    let mut c = AcpClient::new(io::empty(), sink.clone());
    c.cancel("s1").unwrap();
    let sent: Value = serde_json::from_slice(&sink.0.lock().unwrap()).unwrap();
    assert_eq!(sent["method"], "session/cancel");
    assert_eq!(sent["params"], json!({"sessionId": "s1"}));
    assert!(
        sent.get("id").is_none(),
        "a notification carries no id: {sent}"
    );
}

#[test]
fn a_prompt_streams_updates_then_its_stop_reason() {
    let (mut c, done) = over("acp-turn");
    let id = c.send_prompt("s1", "hola").unwrap();
    assert!(
        matches!(c.recv_timeout(WAIT), Some(Incoming::Notification { method, .. }) if method == "session/update")
    );
    match c.recv_timeout(WAIT) {
        Some(Incoming::Response { id: got, outcome }) => {
            assert_eq!(got, id);
            assert_eq!(outcome.unwrap()["stopReason"], "end_turn");
        }
        other => panic!("want the prompt response, got {other:?}"),
    }
    done();
}

#[test]
fn a_cancelled_turn_ends_with_the_prompt_response() {
    let (mut c, done) = over("acp-cancel");
    let id = c.send_prompt("s1", "hola").unwrap();
    c.cancel("s1").unwrap();
    let line = c.recv_timeout(WAIT);
    assert!(
        matches!(&line, Some(Incoming::Response { id: got, outcome: Ok(v) }) if *got == id && v["stopReason"] == "cancelled"),
        "got {line:?}"
    );
    done();
}

#[test]
fn load_session_sends_the_session_and_cwd() {
    let (mut c, done) = over("acp-load");
    assert_eq!(c.load_session("s1", "/work").unwrap(), Value::Null);
    done();
}

#[test]
fn a_prompt_carries_the_mentioned_files_as_resource_links() {
    let (mut c, done) = over("acp-prompt-links");
    let link = ResourceLink::file(std::path::Path::new("/work/src/main.rs"));
    c.send_prompt_with("s1", "mira @src/main.rs", &[link])
        .unwrap();
    assert!(matches!(
        c.recv_timeout(WAIT),
        Some(Incoming::Response { .. })
    ));
    done();
}

#[test]
fn a_file_link_escapes_what_a_uri_cannot_hold() {
    let link = ResourceLink::file(std::path::Path::new("/work/a b/ñ%.rs"));
    assert_eq!(link.name, "ñ%.rs");
    assert_eq!(link.uri, "file:///work/a%20b/%C3%B1%25.rs");
}

#[test]
fn set_mode_asks_the_agent_for_the_mode_by_id() {
    let (mut c, done) = over("acp-set-mode");
    let id = c.set_mode("s1", "plan").unwrap();
    let line = c.recv_timeout(WAIT);
    assert!(
        matches!(&line, Some(Incoming::Response { id: got, outcome: Ok(_) }) if *got == id),
        "got {line:?}"
    );
    done();
}
