//! The driver: the loop that owns the ACP client. Commands come in from the
//! window, events go out; the transcript stays with the window (the reducer is
//! pure). Dropping the command sender ends the loop, and dropping the client
//! (or the `Agent` that holds it) ends the `aval acp` child. Nothing here logs:
//! a log line must never carry a prompt, an answer or terminal bytes.

use std::io::Write;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use aval_desktop_core::conversation::turn::stop_reason;
use aval_desktop_core::conversation::{Permission, StopReason, Update, wire};
use aval_desktop_protocol::acp::client::{AcpClient, Poll};
use aval_desktop_protocol::acp::messages::Incoming;
use serde_json::Value;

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
    mut client: AcpClient<W>,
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
