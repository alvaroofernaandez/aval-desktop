use std::path::{Path, PathBuf};
use std::time::Duration;

use aval_desktop_protocol::acp::client::{AcpClient, AcpError, Agent};
use aval_desktop_protocol::acp::messages::{Incoming, relay};
use aval_desktop_protocol::fake::{Script, acp::serve};

fn client(name: &str) -> (AcpClient<std::os::unix::net::UnixStream>, impl FnOnce()) {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    let (stream, agent) = serve(Script::load(&path).unwrap());
    let c = AcpClient::new(stream.try_clone().unwrap(), stream);
    (c, move || assert_eq!(agent.join().unwrap(), Ok(())))
}

#[test]
fn initialize_reads_version_and_sessions_are_created() {
    let (mut c, done) = client("acp-start");
    let init = c.initialize().unwrap();
    assert!(init.load_session);
    assert_eq!(c.new_session("/work").unwrap(), "s1");
    // The relay arrived before the answer and was set aside, not lost.
    let seen = c.recv().and_then(|l| relay(&l)).unwrap();
    assert_eq!((seen.from.as_str(), seen.tokens), ("a", 84000));
    c.close_input();
    done();
}

#[test]
fn an_agent_without_credentials_answers_an_rpc_error() {
    let (mut c, done) = client("acp-no-credentials");
    c.initialize().unwrap();
    match c.new_session("/work") {
        Err(AcpError::Rpc(e)) => assert_eq!(e.code, -32000),
        other => panic!("want rpc error, got {other:?}"),
    }
    c.close_input();
    done();
}

#[test]
fn another_protocol_version_is_refused() {
    let (mut c, done) = client("acp-old-version");
    assert!(matches!(c.initialize(), Err(AcpError::Version(2))));
    c.close_input();
    done();
}

#[test]
fn a_closed_stream_ends_next() {
    let (mut c, done) = client("acp-start");
    c.initialize().unwrap();
    c.new_session("/work").unwrap();
    assert!(matches!(c.recv(), Some(Incoming::Notification { .. })));
    assert!(c.recv().is_none());
    done();
}

fn sh(script: &str) -> (PathBuf, Vec<String>) {
    (PathBuf::from("/bin/sh"), vec!["-c".into(), script.into()])
}

#[test]
fn dropping_the_agent_closes_stdin_and_the_child_exits_by_itself() {
    let dir = tempfile::tempdir().unwrap();
    let mark = dir.path().join("exited");
    let (p, a) = sh(&format!("cat >/dev/null; echo ok > {}", mark.display()));
    drop(Agent::spawn(&p, &a, Path::new("/"), Duration::from_secs(5)).unwrap());
    assert!(mark.exists(), "the child did not finish on its own");
}

#[test]
fn a_child_that_ignores_stdin_is_killed_after_the_grace() {
    let (p, a) = sh("sleep 30");
    let started = std::time::Instant::now();
    drop(Agent::spawn(&p, &a, Path::new("/"), Duration::from_millis(100)).unwrap());
    assert!(started.elapsed() < Duration::from_secs(5));
}
