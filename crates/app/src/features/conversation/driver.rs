//! The driver: the loop that owns the ACP client. Commands come in from the
//! window, events go out; the transcript stays with the window (the reducer is
//! pure). Dropping the command sender ends the loop, and dropping the client
//! (or the `Agent` that holds it) ends the `aval acp` child. Nothing here logs:
//! a log line must never carry a prompt, an answer or terminal bytes.

use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use aval_desktop_core::conversation::turn::stop_reason;
use aval_desktop_core::conversation::{Permission, StopReason, Transcript, Update, wire};
use aval_desktop_protocol::acp::client::{AcpClient, Agent, Poll};
use aval_desktop_protocol::acp::messages::Incoming;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use serde_json::Value;

/// How long the child gets to end by itself once its stdin closes.
const GRACE: Duration = Duration::from_secs(2);
const TICK: Duration = Duration::from_millis(50);

#[derive(Debug, PartialEq)]
pub enum Event {
    Update(Update),
    Ask(Permission),
    Finished(StopReason),
    /// The agent answered the prompt with a JSON-RPC error.
    Failed(String),
    /// The agent's stream ended.
    Exited,
}

pub enum Command {
    Prompt(String),
    /// The answer to an agent request: its id and the `result`.
    Respond {
        id: Value,
        result: Value,
    },
    Cancel,
}

/// What a line from the agent means to the window; `prompt` is the id of the turn in flight.
fn translate(line: Incoming, prompt: Option<u64>) -> Option<Event> {
    match line {
        Incoming::Notification { method, params } if method == "session/update" => {
            wire::update(&params).map(Event::Update)
        }
        Incoming::Request { id, method, params } if method == "session/request_permission" => {
            Permission::from_request(&id, &params).map(Event::Ask)
        }
        Incoming::Response { id, outcome } if Some(id) == prompt => Some(match outcome {
            Ok(result) => Event::Finished(stop_reason(&result)?),
            Err(e) => Event::Failed(e.message),
        }),
        _ => None,
    }
}

/// Runs until the sender is dropped or the agent's stream ends.
pub fn run<W: Write>(
    client: &mut AcpClient<W>,
    session: &str,
    commands: Receiver<Command>,
    mut emit: impl FnMut(Event),
) {
    let mut prompt = None;
    loop {
        loop {
            let sent = match commands.try_recv() {
                Ok(Command::Prompt(text)) => client.send_prompt(session, &text).map(|id| {
                    prompt = Some(id);
                }),
                Ok(Command::Respond { id, result }) => client.respond(&id, result),
                Ok(Command::Cancel) => client.cancel(session),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            };
            if sent.is_err() {
                return emit(Event::Exited);
            }
        }
        match client.poll(TICK) {
            Poll::Line(line) => {
                if let Some(event) = translate(line, prompt) {
                    emit(event);
                }
            }
            Poll::Idle => {}
            Poll::Closed => return emit(Event::Exited),
        }
    }
}

/// What an event does to the transcript, at `now` ms; `agent` names the child for its notice.
pub fn reduce(transcript: &mut Transcript, event: Event, now: u64, agent: &str) {
    match event {
        Event::Update(u) => transcript.apply(u, now),
        Event::Ask(p) => transcript.ask(p),
        Event::Finished(reason) => transcript.finish(reason, now),
        Event::Failed(_) | Event::Exited => transcript.exited(agent),
    }
}

/// Starts `aval acp -- <agent>` in `cwd` on its own thread. The sender drives it
/// and the receiver brings its events; dropping the sender ends the loop and
/// the child. If the agent never starts, the receiver gets `Exited`.
pub fn spawn(aval: &Path, agent: &str, cwd: &Path) -> (Sender<Command>, UnboundedReceiver<Event>) {
    let (tx, commands) = mpsc::channel();
    let (events, rx) = unbounded();
    let (aval, cwd) = (aval.to_path_buf(), cwd.to_path_buf());
    let args = ["acp".to_string(), "--".to_string(), agent.to_string()];
    thread::spawn(move || {
        let gone = |events: &UnboundedSender<Event>| {
            let _ = events.unbounded_send(Event::Exited);
        };
        let Ok(mut child) = Agent::spawn(&aval, &args, &cwd, GRACE) else {
            return gone(&events);
        };
        let cwd = cwd.to_string_lossy();
        let started = child
            .client
            .initialize()
            .and_then(|_| child.client.new_session(&cwd));
        let Ok(session) = started else {
            return gone(&events);
        };
        run(&mut child.client, &session, commands, |e| {
            let _ = events.unbounded_send(e);
        });
    });
    (tx, rx)
}
