//! The permission round trip: a fake agent asks, core's model answers, the
//! client sends the answer back with the agent's own request id.

use std::path::PathBuf;
use std::time::Duration;

use aval_desktop_core::conversation::{Choice, Permission, Transcript};
use aval_desktop_protocol::acp::client::AcpClient;
use aval_desktop_protocol::acp::messages::Incoming;
use aval_desktop_protocol::fake::{Script, acp::serve};

fn round_trip(fixture: &str, choice: Choice) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../protocol/tests/fixtures")
        .join(format!("{fixture}.jsonl"));
    let (stream, agent) = serve(Script::load(&path).unwrap());
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let Some(Incoming::Request { id, method, params }) =
        client.recv_timeout(Duration::from_secs(2))
    else {
        panic!("the agent did not ask");
    };
    assert_eq!(method, "session/request_permission");
    let mut transcript = Transcript::default();
    transcript.ask(Permission::from_request(&id, &params).unwrap());
    let (request_id, result) = transcript.answer(choice).unwrap();
    client.respond(&request_id, result).unwrap();
    assert_eq!(agent.join().unwrap(), Ok(()));
}

#[test]
fn allow_always_answers_with_its_option_id() {
    round_trip("acp-permission-always", Choice::Always);
}

#[test]
fn escape_answers_cancelled() {
    round_trip("acp-permission-esc", Choice::Cancelled);
}
