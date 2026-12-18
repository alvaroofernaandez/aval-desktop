//! The driver over the fake agent: commands in, events out, child ends with the sender.

use std::path::PathBuf;
use std::sync::mpsc;

use aval_desktop::features::conversation::driver::{Command, Event, run};
use aval_desktop_core::conversation::{Choice, StopReason, Update};
use aval_desktop_protocol::acp::client::AcpClient;
use aval_desktop_protocol::fake::{Script, acp::serve};

fn fixture(name: &str) -> Script {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../protocol/tests/fixtures")
        .join(format!("{name}.jsonl"));
    Script::load(&path).unwrap()
}

#[test]
fn a_turn_streams_asks_and_finishes() {
    let (stream, agent) = serve(fixture("acp-conversation"));
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    client.initialize().unwrap();
    let session = client.new_session("/work").unwrap();
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Prompt("hola".into())).unwrap();
    let mut tx = Some(tx);
    let mut events = Vec::new();
    run(client, &session, rx, |e| {
        match &e {
            Event::Ask(p) => {
                let (id, result) = (p.request_id.clone(), p.result(Choice::Once).unwrap());
                tx.as_ref()
                    .unwrap()
                    .send(Command::Respond { id, result })
                    .unwrap();
            }
            // The window closing: the sender goes away and the loop ends.
            Event::Finished(_) => drop(tx.take()),
            _ => {}
        }
        events.push(e);
    });
    assert_eq!(events.len(), 4, "{events:?}");
    assert_eq!(events[0], Event::Update(Update::Thought("Pienso".into())));
    assert_eq!(events[1], Event::Update(Update::Answer("Hola".into())));
    assert!(matches!(events[2], Event::Ask(_)));
    assert_eq!(events[3], Event::Finished(StopReason::EndTurn));
    assert_eq!(agent.join().unwrap(), Ok(()));
}

#[test]
fn an_agent_that_hangs_up_is_an_exit() {
    let script = Script::parse(
        "hangup",
        r#"{"recv":{"id":1,"method":"session/prompt"}}
{"close":true}"#,
    )
    .unwrap();
    let (stream, agent) = serve(script);
    let client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Prompt("hola".into())).unwrap();
    let mut events = Vec::new();
    run(client, "s1", rx, |e| events.push(e));
    assert_eq!(events, vec![Event::Exited]);
    assert_eq!(agent.join().unwrap(), Ok(()));
}

#[test]
fn cancel_reaches_the_agent_as_a_notification() {
    let script = Script::parse(
        "cancel",
        r#"{"recv":{"method":"session/cancel","params":{"sessionId":"s1"}}}
{"send":{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"s1","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"x"}}}}}
{"close":true}"#,
    )
    .unwrap();
    let (stream, agent) = serve(script);
    let client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Cancel).unwrap();
    let mut events = Vec::new();
    run(client, "s1", rx, |e| events.push(e));
    assert_eq!(events.last(), Some(&Event::Exited));
    assert_eq!(agent.join().unwrap(), Ok(()));
}
