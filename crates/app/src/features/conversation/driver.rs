//! The driver: the loop that owns the ACP client. Commands come in from the
//! window, events go out; the transcript stays with the window (the reducer is
//! pure). Dropping the command sender ends the loop, and dropping the client
//! (or the `Agent` that holds it) ends the `aval acp` child. Nothing here logs:
//! a log line must never carry a prompt, an answer or terminal bytes.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::Duration;

use aval_desktop_core::conversation::turn::stop_reason;
use aval_desktop_core::conversation::{Permission, StopReason, Transcript, Update, wire};
use aval_desktop_protocol::acp::client::{AcpClient, AcpError, Agent, Poll};
use aval_desktop_protocol::acp::host::Host;
use aval_desktop_protocol::acp::hypothesis::ResourceLink;
use aval_desktop_protocol::acp::messages::Incoming;
use aval_desktop_protocol::acp::socket_terminals::SocketTerminals;
use aval_desktop_protocol::acp::terminals::{CoreTerminals, Observed};
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use serde_json::Value;

/// How long the child gets to end by itself once its stdin closes.
const GRACE: Duration = Duration::from_secs(2);
/// The most output bytes kept per terminal of the agent.
const OUTPUT_CAP: usize = 64 * 1024;
const TICK: Duration = Duration::from_millis(50);

#[derive(Debug, PartialEq)]
pub enum Event {
    Update(Update),
    Ask(Permission),
    Finished(StopReason),
    /// What a terminal of the agent did.
    Terminal(Observed),
    /// The agent answered the prompt with a JSON-RPC error.
    Failed(String),
    /// The agent's stream ended.
    Exited,
    /// A new session has this id.
    Started(String),
    /// The loaded session has replayed its past: prompts may go.
    Resumed,
    /// The agent cannot load sessions, or refused this one.
    NotResumed,
}

pub enum Command {
    /// The text, and the absolute paths of the files it mentions.
    Prompt(String, Vec<PathBuf>),
    /// The answer to an agent request: its id and the `result`.
    Respond {
        id: Value,
        result: Value,
    },
    Cancel,
    /// `session/set_mode` with this mode id.
    SetMode(String),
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

/// JSON-RPC: the method does not exist, and the params are not acceptable.
const NO_METHOD: i64 = -32601;
const BAD_PARAMS: i64 = -32602;

/// Answers a request the window has no part in: the host's own, or a refusal so the
/// agent never waits for nothing. `None` when the line is not one of those.
fn answer<W: Write, C: CoreTerminals>(
    client: &mut AcpClient<W>,
    host: &mut Host<C>,
    line: &Incoming,
) -> Option<io::Result<()>> {
    let Incoming::Request { id, method, params } = line else {
        return None;
    };
    // Permission requests are the window's.
    if method == "session/request_permission" {
        return None;
    }
    // A wait for a command that still runs is answered later, by `host.ready()`.
    if host.defer(id, method, params) {
        return Some(Ok(()));
    }
    Some(match host.handle(method, params) {
        Some(Ok(result)) => client.respond(id, result),
        Some(Err(e)) => client.respond_error(id, BAD_PARAMS, &e),
        None => client.respond_error(id, NO_METHOD, &format!("method not found: {method}")),
    })
}

fn links(files: &[PathBuf]) -> Vec<ResourceLink> {
    files.iter().map(|f| ResourceLink::file(f)).collect()
}

/// Runs until the sender is dropped or the agent's stream ends.
pub fn run<W: Write, C: CoreTerminals>(
    client: &mut AcpClient<W>,
    session: &str,
    commands: Receiver<Command>,
    host: &mut Host<C>,
    mut emit: impl FnMut(Event),
) {
    let mut prompt = None;
    loop {
        loop {
            let sent = match commands.try_recv() {
                Ok(Command::Prompt(text, files)) => client
                    .send_prompt_with(session, &text, &links(&files))
                    .map(|id| {
                        prompt = Some(id);
                    }),
                Ok(Command::Respond { id, result }) => client.respond(&id, result),
                Ok(Command::Cancel) => client.cancel(session),
                Ok(Command::SetMode(mode)) => client.set_mode(session, &mode).map(drop),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            };
            if sent.is_err() {
                return emit(Event::Exited);
            }
        }
        match client.poll(TICK) {
            Poll::Line(line) => {
                if let Some(sent) = answer(client, host, &line) {
                    if sent.is_err() {
                        return emit(Event::Exited);
                    }
                } else if let Some(event) = translate(line, prompt) {
                    emit(event);
                }
            }
            Poll::Idle => {}
            Poll::Closed => return emit(Event::Exited),
        }
        for (id, answer) in host.ready() {
            let sent = match answer {
                Ok(result) => client.respond(&id, result),
                Err(e) => client.respond_error(&id, BAD_PARAMS, &e),
            };
            if sent.is_err() {
                return emit(Event::Exited);
            }
        }
        for seen in host.observed() {
            emit(Event::Terminal(seen));
        }
    }
}

/// What an event does to the transcript, at `now` ms; `agent` names the child for its notice.
pub fn reduce(transcript: &mut Transcript, event: Event, now: u64, agent: &str) {
    match event {
        Event::Update(u) => transcript.apply(u, now),
        Event::Ask(p) => transcript.ask(p),
        Event::Finished(reason) => transcript.finish(reason, now),
        Event::Terminal(Observed::Started { id, command, cwd }) => {
            transcript.command_started(&id, &command, &cwd, now)
        }
        Event::Terminal(Observed::Output { id, bytes }) => transcript.command_output(&id, &bytes),
        Event::Terminal(Observed::Exit { id, code }) => transcript.command_exited(&id, code, now),
        Event::Terminal(Observed::Stopped { id }) => transcript.command_stopped(&id, now),
        Event::Started(_) => {}
        Event::Resumed => transcript.resumed(now),
        Event::NotResumed => transcript.not_resumed(agent),
        Event::Failed(_) | Event::Exited => transcript.exited(agent, now),
    }
}

/// Starts `aval acp -- <agent>` in `cwd` on its own thread. The sender drives it
/// and the receiver brings its events; dropping the sender ends the loop and
/// the child. If the agent never starts, the receiver gets `Exited`. The agent's
/// terminals run in core at `socket`. With `load` the agent continues that past
/// session, and its replay ends with `Resumed`; if it cannot, `NotResumed` ends it.
pub fn spawn(
    aval: &Path,
    agent: &str,
    cwd: &Path,
    socket: Option<&Path>,
    load: Option<&str>,
) -> (Sender<Command>, UnboundedReceiver<Event>) {
    let (tx, commands) = mpsc::channel();
    let (events, rx) = unbounded();
    let (aval, cwd) = (aval.to_path_buf(), cwd.to_path_buf());
    let socket = socket.map(Path::to_path_buf);
    let load = load.map(str::to_string);
    let args = ["acp".to_string(), "--".to_string(), agent.to_string()];
    thread::spawn(move || {
        let send = |event: Event| {
            let _ = events.unbounded_send(event);
        };
        let Ok(mut child) = Agent::spawn(&aval, &args, &cwd, GRACE) else {
            return send(Event::Exited);
        };
        let cwd = cwd.to_string_lossy();
        let client = &mut child.client;
        let Ok(offered) = client.initialize() else {
            return send(Event::Exited);
        };
        let started = match &load {
            Some(_) if !offered.load_session => return send(Event::NotResumed),
            Some(past) => client.load_session(past, &cwd),
            None => client.new_session_result(&cwd),
        };
        let result = match started {
            Ok(result) => result,
            Err(AcpError::Rpc(_)) if load.is_some() => return send(Event::NotResumed),
            Err(_) => return send(Event::Exited),
        };
        let resumed = load.is_some();
        let session = load
            .or_else(|| result["sessionId"].as_str().map(str::to_string))
            .unwrap_or_default();
        if !resumed {
            send(Event::Started(session.clone()));
        }
        if let Some(modes) = wire::modes(&result) {
            send(Event::Update(modes));
        }
        let mut host = Host::new(SocketTerminals::new(socket), Path::new(&*cwd), OUTPUT_CAP);
        if resumed {
            // The replay came before the answer: it goes out before any prompt does.
            while let Some(line) = client.buffered() {
                // A failed write shows up again in `run`, which ends the loop.
                if answer(client, &mut host, &line).is_none()
                    && let Some(event) = translate(line, None)
                {
                    send(event);
                }
            }
            send(Event::Resumed);
        }
        run(client, &session, commands, &mut host, send);
    });
    (tx, rx)
}
