use std::collections::VecDeque;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use aval_desktop_protocol::client::ClientError;
use aval_desktop_protocol::errors::{CoreError, ErrorCode};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::fake::{FakeCore, Script};
use aval_desktop_protocol::link::{Backoff, Core, LinkState, establish, startup};

const S: fn(u64) -> Duration = Duration::from_secs;

#[test]
fn backoff_doubles_to_a_cap_of_30_s_and_resets() {
    let mut b = Backoff::default();
    let delays: Vec<Duration> = (0..7).map(|_| b.next_delay()).collect();
    assert_eq!(delays, [S(1), S(2), S(4), S(8), S(16), S(30), S(30)]);
    b.reset();
    assert_eq!(b.next_delay(), S(1));
}

/// A core whose answers the test scripts, with a recorded clock.
#[derive(Default)]
struct Scripted {
    answers: VecDeque<Result<(), ClientError>>,
    /// The socket appears after this many polls once core is started.
    appears_after: Option<usize>,
    started: usize,
    polls: usize,
    slept: Vec<Duration>,
}

impl Core for Scripted {
    type Session = ();
    fn startup(&mut self) -> Result<(), ClientError> {
        self.answers.pop_front().expect("startup called too often")
    }
    fn socket_exists(&mut self) -> bool {
        self.polls += 1;
        self.appears_after
            .is_some_and(|n| self.started > 0 && self.polls > n)
    }
    fn start(&mut self) -> io::Result<()> {
        self.started += 1;
        Ok(())
    }
    fn sleep(&mut self, d: Duration) {
        self.slept.push(d);
    }
}

fn io_err(kind: io::ErrorKind) -> Result<(), ClientError> {
    Err(ClientError::Io(io::Error::from(kind)))
}

fn core_err(code: ErrorCode) -> Result<(), ClientError> {
    Err(ClientError::Core(CoreError {
        code,
        message: String::new(),
        data: None,
    }))
}

fn run(core: &mut Scripted) -> (Result<(), LinkState>, Vec<LinkState>) {
    let mut states = Vec::new();
    let got = establish(core, |s| states.push(s.clone()));
    (got, states)
}

#[test]
fn a_missing_socket_starts_core_once_and_polls_every_50_ms() {
    let mut core = Scripted {
        answers: [io_err(io::ErrorKind::NotFound), Ok(())].into(),
        appears_after: Some(3),
        ..Scripted::default()
    };
    let (got, states) = run(&mut core);
    assert!(got.is_ok());
    assert_eq!(core.started, 1);
    assert_eq!(core.slept, [Duration::from_millis(50); 3]);
    assert_eq!(states, [LinkState::Connecting, LinkState::Ready]);
}

#[test]
fn a_core_that_never_listens_is_polled_for_5_s_then_backs_off() {
    let mut core = Scripted {
        answers: [
            io_err(io::ErrorKind::ConnectionRefused),
            io_err(io::ErrorKind::ConnectionRefused),
            Ok(()),
        ]
        .into(),
        ..Scripted::default()
    };
    let (got, _) = run(&mut core);
    assert!(got.is_ok());
    assert_eq!(core.slept.len(), 100 + 1);
    assert_eq!(core.slept.last(), Some(&S(1)));
}

#[test]
fn lost_connections_back_off_1_2_4_8_16_30_30() {
    let mut answers: VecDeque<_> = (0..7)
        .map(|_| io_err(io::ErrorKind::UnexpectedEof))
        .collect();
    answers.push_back(Ok(()));
    let mut core = Scripted {
        answers,
        ..Scripted::default()
    };
    let (got, states) = run(&mut core);
    assert!(got.is_ok());
    assert_eq!(core.slept, [S(1), S(2), S(4), S(8), S(16), S(30), S(30)]);
    assert_eq!(states[1], LinkState::Reconnecting { retry_in: S(1) });
    assert_eq!(states.last(), Some(&LinkState::Ready));
    assert_eq!(core.started, 0);
}

#[test]
fn version_stops_at_mismatch_with_no_retry() {
    let mut core = Scripted {
        answers: [core_err(ErrorCode::Version)].into(),
        ..Scripted::default()
    };
    let (got, states) = run(&mut core);
    assert_eq!(got, Err(LinkState::Mismatch));
    assert_eq!(states.last(), Some(&LinkState::Mismatch));
    assert!(core.slept.is_empty());
}

#[test]
fn peer_stops_at_unresponsive_with_no_retry() {
    let mut core = Scripted {
        answers: [core_err(ErrorCode::Peer)].into(),
        ..Scripted::default()
    };
    let (got, _) = run(&mut core);
    assert_eq!(got, Err(LinkState::Unresponsive));
    assert!(core.slept.is_empty());
}

fn fixture(name: &str) -> Script {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.jsonl"));
    Script::load(&path).unwrap()
}

#[test]
fn startup_subscribes_before_ls_and_queues_events_after_the_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    // The fake accepts connections in order: the subscribed one must come first.
    let core = FakeCore::serve(
        dir.path(),
        vec![fixture("startup-subscribed"), fixture("startup-requests")],
    )
    .unwrap();
    // `usage` is not in the recipe: it can take seconds and must not hold Ready.
    let session = startup(core.socket(), &["/w".to_string()], true);
    assert!(session.is_ok(), "{:?}", session.err());
    let session = session.unwrap();
    assert_eq!(session.snapshot.terminals[0].id, "t1");
    assert!(session.snapshot.tasks[0].1.is_empty());
    let seqs: Vec<u64> = session
        .events
        .iter()
        .map(|e| match e {
            Event::TerminalOutput { seq, .. } => seq,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(seqs, [10, 11]);
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn startup_asks_for_the_model_after_subscribe_and_a_core_without_it_is_none() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(
        dir.path(),
        vec![fixture("startup-subscribed"), fixture("startup-requests")],
    )
    .unwrap();
    let session = startup(core.socket(), &["/w".to_string()], true).unwrap();
    assert!(session.model.is_none(), "bad_request: a core before G1");
    assert_eq!(core.finish(), Ok(()));
}

#[test]
fn startup_keeps_the_model_snapshot_of_a_core_with_g1() {
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(
        dir.path(),
        vec![
            fixture("startup-subscribed"),
            fixture("startup-requests-model"),
        ],
    )
    .unwrap();
    let session = startup(core.socket(), &[], true).unwrap();
    let model = session.model.expect("the snapshot");
    assert_eq!(model.seq, 5);
    assert_eq!(model.workspaces[0]["id"], "bg");
    assert_eq!(core.finish(), Ok(()));
}
