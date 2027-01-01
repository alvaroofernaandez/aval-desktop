//! The driver over the fake agent: commands in, events out, child ends with the sender.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use aval_desktop::features::conversation::driver::{Command, Event, reduce, run, spawn};
use aval_desktop_core::conversation::{Choice, Item, Led, StopReason, Transcript, Update};
use aval_desktop_protocol::acp::client::AcpClient;
use aval_desktop_protocol::acp::host::Host;
use aval_desktop_protocol::fake::Script;
use aval_desktop_protocol::fake::acp::{RecordingCore, serve};

fn host() -> Host<RecordingCore> {
    Host::new(RecordingCore::default(), Path::new("/work"), 1024)
}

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
    tx.send(Command::Prompt("hola".into(), vec![])).unwrap();
    let mut tx = Some(tx);
    let mut events = Vec::new();
    run(&mut client, &session, rx, &mut host(), |e| {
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
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Prompt("hola".into(), vec![])).unwrap();
    let mut events = Vec::new();
    run(&mut client, "s1", rx, &mut host(), |e| events.push(e));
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
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Cancel).unwrap();
    let mut events = Vec::new();
    run(&mut client, "s1", rx, &mut host(), |e| events.push(e));
    assert_eq!(events.last(), Some(&Event::Exited));
    assert_eq!(agent.join().unwrap(), Ok(()));
}

#[test]
fn events_reduce_into_the_transcript() {
    let mut t = Transcript::default();
    t.submit("hola".into(), 0);
    reduce(
        &mut t,
        Event::Update(Update::Answer("Hola".into())),
        10,
        "Claude Code",
    );
    reduce(
        &mut t,
        Event::Finished(StopReason::EndTurn),
        2_000,
        "Claude Code",
    );
    assert!(matches!(t.items().last(), Some(Item::Footer(_))));
    assert_eq!(t.led(), Led::Done);
    reduce(&mut t, Event::Exited, 3_000, "Claude Code");
    assert!(matches!(t.items().last(), Some(Item::Notice(_))));
    assert_eq!(t.led(), Led::Error);
}

#[test]
fn dropping_the_sender_ends_the_child() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};
    let dir = tempfile::tempdir().unwrap();
    let ended = dir.path().join("ended");
    let script = dir.path().join("aval");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\ntrap 'touch {}' EXIT\nread l\necho '{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"protocolVersion\":1}}}}'\nread l\necho '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{{\"sessionId\":\"s1\"}}}}'\ncat >/dev/null\n",
            ended.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (tx, _events) = spawn(&script, "claude", dir.path(), None, None);
    tx.send(Command::Prompt("hola".into(), vec![])).unwrap();
    drop(tx);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !ended.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(ended.exists(), "the child kept running");
}

#[test]
fn the_agent_requests_are_answered_and_the_unknown_ones_refused() {
    let script = Script::parse(
        "requests",
        r#"{"recv":{"id":1,"method":"session/prompt"}}
{"send":{"jsonrpc":"2.0","id":200,"method":"terminal/create","params":{"sessionId":"s1","command":"ls"}}}
{"recv":{"id":200,"result":{"terminalId":"core-1"}}}
{"send":{"jsonrpc":"2.0","id":201,"method":"fs/read_text_file","params":{"sessionId":"s1","path":"/etc/hosts"}}}
{"recv":{"id":201,"error":{"code":-32602}}}
{"send":{"jsonrpc":"2.0","id":202,"method":"foo/bar","params":{}}}
{"recv":{"id":202,"error":{"code":-32601}}}
{"send":{"jsonrpc":"2.0","id":1,"result":{"stopReason":"end_turn"}}}
{"close":true}"#,
    )
    .unwrap();
    let (stream, agent) = serve(script);
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Prompt("hola".into(), vec![])).unwrap();
    let mut tx = Some(tx);
    let mut host = host();
    run(&mut client, "s1", rx, &mut host, |e| {
        if matches!(e, Event::Finished(_)) {
            drop(tx.take());
        }
    });
    assert_eq!(host.core().calls, ["run ls @ /work"]);
    assert_eq!(agent.join().unwrap(), Ok(()));
}

/// A core whose `wait` really blocks, as core's does until the command ends.
struct Slow;

impl aval_desktop_protocol::acp::terminals::CoreTerminals for Slow {
    fn run(&mut self, _: Vec<String>, _: &str) -> Result<String, String> {
        Ok("core-1".into())
    }
    fn wait(&mut self, _: &str) -> Result<i32, String> {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        Ok(0)
    }
    fn kill(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn a_cancel_is_delivered_while_a_wait_for_exit_is_pending() {
    let script = Script::parse(
        "wait-cancel",
        r#"{"recv":{"id":1,"method":"session/prompt"}}
{"send":{"jsonrpc":"2.0","id":200,"method":"terminal/create","params":{"sessionId":"s1","command":"sleep"}}}
{"recv":{"id":200,"result":{"terminalId":"core-1"}}}
{"send":{"jsonrpc":"2.0","id":201,"method":"terminal/wait_for_exit","params":{"sessionId":"s1","terminalId":"core-1"}}}
{"recv":{"method":"session/cancel","params":{"sessionId":"s1"}}}
{"send":{"jsonrpc":"2.0","id":1,"result":{"stopReason":"cancelled"}}}
{"close":true}"#,
    )
    .unwrap();
    let (stream, agent) = serve(script);
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Prompt("hola".into(), vec![])).unwrap();
    let canceller = tx.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let _ = canceller.send(Command::Cancel);
    });
    let mut tx = Some(tx);
    let mut host = Host::new(Slow, std::path::Path::new("/work"), 1024);
    run(&mut client, "s1", rx, &mut host, |e| {
        if matches!(e, Event::Finished(_)) {
            drop(tx.take());
        }
    });
    assert_eq!(agent.join().unwrap(), Ok(()));
}

/// A core whose command prints and ends right after it starts.
#[derive(Default)]
struct Printing(bool);

impl aval_desktop_protocol::acp::terminals::CoreTerminals for Printing {
    fn run(&mut self, _: Vec<String>, _: &str) -> Result<String, String> {
        self.0 = true;
        Ok("core-1".into())
    }
    fn wait(&mut self, _: &str) -> Result<i32, String> {
        Ok(0)
    }
    fn kill(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn drain(&mut self) -> Vec<(String, aval_desktop_protocol::acp::terminals::Seen)> {
        use aval_desktop_protocol::acp::terminals::Seen;
        match std::mem::take(&mut self.0) {
            true => vec![
                ("core-1".into(), Seen::Output(b"hi\n".to_vec())),
                ("core-1".into(), Seen::Exit(3)),
            ],
            false => Vec::new(),
        }
    }
}

#[test]
fn a_command_of_the_agent_reaches_the_window_and_the_transcript() {
    let script = Script::parse(
        "command",
        r#"{"recv":{"id":1,"method":"session/prompt"}}
{"send":{"jsonrpc":"2.0","id":200,"method":"terminal/create","params":{"sessionId":"s1","command":"ls","args":["-l"]}}}
{"recv":{"id":200,"result":{"terminalId":"core-1"}}}
{"send":{"jsonrpc":"2.0","id":1,"result":{"stopReason":"end_turn"}}}
{"close":true}"#,
    )
    .unwrap();
    let (stream, agent) = serve(script);
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::Prompt("hola".into(), vec![])).unwrap();
    let mut tx = Some(tx);
    let mut host = Host::new(Printing::default(), std::path::Path::new("/work"), 1024);
    let mut transcript = Transcript::default();
    run(&mut client, "s1", rx, &mut host, |e| {
        if matches!(e, Event::Finished(_)) {
            drop(tx.take());
        }
        reduce(&mut transcript, e, 0, "agent");
    });
    assert_eq!(agent.join().unwrap(), Ok(()));
    let card = transcript.items().iter().find_map(|i| match i {
        Item::Command(c) => Some(c),
        _ => None,
    });
    let card = card.expect("a command card");
    assert_eq!(
        (card.command.as_str(), card.cwd.as_str()),
        ("ls -l", "/work")
    );
    assert_eq!((card.lines(), card.exit), (vec!["hi".to_string()], Some(3)));
}

#[test]
fn a_mentioned_file_goes_in_the_prompt_as_a_resource_link() {
    let (stream, agent) = serve(fixture("acp-prompt-links"));
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    let file = PathBuf::from("/work/src/main.rs");
    tx.send(Command::Prompt("mira @src/main.rs".into(), vec![file]))
        .unwrap();
    let mut tx = Some(tx);
    let mut events = Vec::new();
    run(&mut client, "s1", rx, &mut host(), |e| {
        if let Event::Finished(_) = e {
            drop(tx.take());
        }
        events.push(e);
    });
    assert_eq!(events, [Event::Finished(StopReason::EndTurn)]);
    assert_eq!(agent.join().unwrap(), Ok(()));
}

#[test]
fn a_mode_change_reaches_the_agent_as_set_mode() {
    let (stream, agent) = serve(fixture("acp-set-mode"));
    let mut client = AcpClient::new(stream.try_clone().unwrap(), stream);
    let (tx, rx) = mpsc::channel();
    tx.send(Command::SetMode("plan".into())).unwrap();
    let mut events = Vec::new();
    run(&mut client, "s1", rx, &mut host(), |e| events.push(e));
    // The agent hangs up after its answer: the loop ends with `Exited`.
    assert_eq!(events, [Event::Exited]);
    assert_eq!(agent.join().unwrap(), Ok(()));
}

#[test]
fn the_id_and_the_modes_of_a_new_session_come_first() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("aval");
    let modes = r#"{"sessionId":"s1","modes":{"currentModeId":"default","availableModes":[{"id":"default","name":"Preguntar antes"}]}}"#;
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nread l\necho '{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"protocolVersion\":1}}}}'\nread l\necho '{{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{modes}}}'\ncat >/dev/null\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (tx, mut events) = spawn(&script, "claude", dir.path(), None, None);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut first = Vec::new();
    while first.len() < 2 {
        match events.try_recv() {
            Ok(event) => first.push(event),
            Err(_) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
            Err(_) => break,
        }
    }
    drop(tx);
    let mode = aval_desktop_core::conversation::Mode {
        id: "default".into(),
        name: "Preguntar antes".into(),
    };
    assert_eq!(
        first,
        [
            Event::Started("s1".into()),
            Event::Update(Update::Modes {
                available: vec![mode],
                current: Some("default".into())
            })
        ]
    );
}

/// Runs `spawn` with a session to load against a shell agent whose `initialize` says
/// `load` and which answers the next request with `answer`; returns the events up to
/// the first that is not an update, and what the agent received after `initialize`.
fn resume(load: bool, answer: &str) -> (Vec<Event>, String) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (script, seen) = (dir.path().join("aval"), dir.path().join("seen"));
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nread l\necho '{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{\"protocolVersion\":1,\"agentCapabilities\":{{\"loadSession\":{load}}}}}}}'\nread l\necho \"$l\" > '{}'\n{answer}cat >/dev/null\n",
            seen.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let (tx, mut rx) = spawn(&script, "claude", dir.path(), None, Some("s7"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut events = Vec::new();
    while std::time::Instant::now() < deadline {
        match rx.try_recv() {
            Ok(event) => {
                let last = !matches!(event, Event::Update(_));
                events.push(event);
                if last {
                    break;
                }
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
    drop(tx);
    let seen = std::fs::read_to_string(&seen).unwrap_or_default();
    (events, seen.replace(&*dir.path().to_string_lossy(), "DIR"))
}

#[test]
fn a_resumed_session_replays_its_past_and_then_takes_prompts() {
    let update = |kind: &str, text: &str| {
        format!(
            r#"echo '{{"jsonrpc":"2.0","method":"session/update","params":{{"sessionId":"s7","update":{{"sessionUpdate":"{kind}","content":{{"type":"text","text":"{text}"}}}}}}}}'"#
        ) + "\n"
    };
    let answer = update("user_message_chunk", "hola")
        + &update("agent_message_chunk", "buenas")
        + "echo '{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":null}'\n";
    let (events, seen) = resume(true, &answer);
    assert_eq!(
        events,
        [
            Event::Update(Update::User("hola".into())),
            Event::Update(Update::Answer("buenas".into())),
            Event::Resumed,
        ]
    );
    let sent: serde_json::Value = serde_json::from_str(&seen).unwrap();
    assert_eq!(sent["method"], "session/load");
    assert_eq!(
        sent["params"],
        serde_json::json!({"sessionId": "s7", "cwd": "DIR", "mcpServers": []})
    );
}

#[test]
fn an_agent_that_cannot_load_a_session_says_so_and_starts_none() {
    let (events, seen) = resume(false, "");
    assert_eq!(events, [Event::NotResumed]);
    assert_eq!(seen.trim(), "", "nothing is asked of it");
}

#[test]
fn a_session_the_agent_refuses_to_load_is_not_resumed() {
    let refused = "echo '{\"jsonrpc\":\"2.0\",\"id\":2,\"error\":{\"code\":-32002,\"message\":\"not found\"}}'\n";
    assert_eq!(resume(true, refused).0, [Event::NotResumed]);
}
