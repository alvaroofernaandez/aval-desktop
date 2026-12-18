//! Connections to core (docs/core-contract.md section 6).
//!
//! Open one for the short calls, one to subscribe, and one per `wait` or
//! `ui.wait`, which hold their connection until the answer. Blocking std I/O:
//! each connection is used from one thread.

use std::fmt;
use std::io::{self, BufReader};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use serde::Serialize;
use serde_json::Value;

use crate::errors::CoreError;
use crate::events::Event;
use crate::framing::{read_line, write_line};
use crate::types::{
    Envelope, Hello, Incoming, PROTOCOL, Request, ReviewUnwatch, ReviewWatch, Subscribe,
};

#[derive(Debug)]
pub enum ClientError {
    /// The socket failed or closed, or a request was over `MAX_LINE`.
    Io(io::Error),
    /// Core answered with an error code.
    Core(CoreError),
    /// Core sent a line this client cannot read.
    Protocol(String),
}

impl fmt::Display for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ClientError::Io(e) => write!(f, "core socket: {e}"),
            ClientError::Core(e) => write!(f, "core error {}: {}", e.code.as_str(), e.message),
            ClientError::Protocol(what) => write!(f, "core protocol: {what}"),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<io::Error> for ClientError {
    fn from(e: io::Error) -> Self {
        ClientError::Io(e)
    }
}

/// A terminal id no terminal has: a `watch` subscription wants no output.
/// `subscribe` for no terminal: only the events that are not about one.
pub const NO_TERMINAL: &str = "-";

#[derive(Debug)]
pub struct Connection {
    reader: BufReader<UnixStream>,
    writer: UnixStream,
    next_id: u64,
    /// Events read while waiting for the `subscribe` reply.
    early: Vec<Value>,
    hello: Hello,
}

impl Connection {
    /// Connects and says `hello`. A `version` or `peer` error comes back as
    /// `ClientError::Core`.
    pub fn open(socket: &Path) -> Result<Self, ClientError> {
        let writer = UnixStream::connect(socket)?;
        let mut conn = Connection {
            reader: BufReader::new(writer.try_clone()?),
            writer,
            next_id: 1,
            early: Vec::new(),
            hello: Hello {
                version: PROTOCOL,
                build: None,
                started: None,
                methods: Vec::new(),
                events: Vec::new(),
            },
        };
        conn.hello = conn.call(&Hello {
            version: PROTOCOL,
            build: None,
            started: None,
            methods: Vec::new(),
            events: Vec::new(),
        })?;
        Ok(conn)
    }

    /// What core said to our `hello`.
    pub fn hello(&self) -> &Hello {
        &self.hello
    }

    pub fn call<R: Request>(&mut self, params: &R) -> Result<R::Response, ClientError> {
        let result = self.call_value(R::METHOD, params)?;
        serde_json::from_value(result)
            .map_err(|e| ClientError::Protocol(format!("{} result: {e}", R::METHOD)))
    }

    /// A call by method name, with its params and result as JSON.
    pub fn call_value(
        &mut self,
        method: &str,
        params: &impl Serialize,
    ) -> Result<Value, ClientError> {
        let id = self.next_id;
        self.next_id += 1;
        write_line(&mut self.writer, &Envelope { id, method, params })?;
        self.response(id)
    }

    fn response(&mut self, id: u64) -> Result<Value, ClientError> {
        loop {
            let line = read_line(&mut self.reader)?.ok_or_else(|| {
                ClientError::Io(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "core closed the connection",
                ))
            })?;
            let incoming =
                Incoming::parse(&line).map_err(|e| ClientError::Protocol(e.to_string()))?;
            match incoming {
                Incoming::Event(event) => self.early.push(event),
                // Id 0 was not matched to a request: it is the current call's.
                Incoming::Response { id: got, outcome } if got == id || got == 0 => {
                    return outcome.map_err(ClientError::Core);
                }
                Incoming::Response { id: got, .. } => {
                    return Err(ClientError::Protocol(format!(
                        "response {got} to request {id}"
                    )));
                }
            }
        }
    }

    /// Subscribes and hands the connection to a reader thread. The channel
    /// closes when the connection ends; the caller then reconnects.
    pub fn subscribe(mut self, params: &Subscribe) -> Result<Receiver<Event>, ClientError> {
        self.call(params)?;
        let raw = self.events();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for value in raw {
                let Ok(event) = serde_json::from_value(value) else {
                    return;
                };
                if tx.send(event).is_err() {
                    return;
                }
            }
        });
        Ok(rx)
    }

    /// Hands the connection to a reader thread that passes on each event as
    /// received. Call it after `subscribe`.
    pub fn events(mut self) -> Receiver<Value> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for event in self.early.drain(..) {
                if tx.send(event).is_err() {
                    return;
                }
            }
            while let Ok(Some(line)) = read_line(&mut self.reader) {
                match Incoming::parse(&line) {
                    Ok(Incoming::Event(event)) => {
                        if tx.send(event).is_err() {
                            return;
                        }
                    }
                    Ok(Incoming::Response { .. }) => {}
                    Err(_) => return,
                }
            }
        });
        rx
    }

    /// Subscribes to no terminal, watches the repository holding `cwd` and
    /// hands the connection to a reader. Events that came before the reply
    /// are delivered first, in order.
    pub fn watch(mut self, cwd: &str) -> Result<Watch, ClientError> {
        self.call(&Subscribe {
            terminals: vec![NO_TERMINAL.to_string()],
            replay: false,
        })?;
        self.call(&ReviewWatch {
            cwd: cwd.to_string(),
        })?;
        let writer = self.writer.try_clone()?;
        let next_id = self.next_id;
        let raw = self.events();
        let (tx, events) = mpsc::channel();
        thread::spawn(move || {
            for value in raw {
                // A line this client cannot read is skipped, not the end.
                let Ok(event) = serde_json::from_value(value) else {
                    continue;
                };
                if tx.send(event).is_err() {
                    return;
                }
            }
        });
        Ok(Watch {
            events,
            writer,
            next_id,
        })
    }

    /// A handle that closes this connection from another thread, which
    /// cancels a blocking `wait` or `ui.wait`.
    pub fn closer(&self) -> io::Result<Closer> {
        Ok(Closer(self.writer.try_clone()?))
    }
}

impl Watch {
    /// Asks core to stop the watch, then closes the connection. A hang-up
    /// alone ends it too; the request makes it immediate.
    pub fn unwatch(&mut self, cwd: &str) -> Result<(), ClientError> {
        let params = ReviewUnwatch {
            cwd: cwd.to_string(),
        };
        let envelope = Envelope {
            id: self.next_id,
            method: ReviewUnwatch::METHOD,
            params: &params,
        };
        self.next_id += 1;
        write_line(&mut self.writer, &envelope)?;
        let _ = self.writer.shutdown(Shutdown::Both);
        Ok(())
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.writer.shutdown(Shutdown::Both);
    }
}

/// A connection that watches a repository (`review.watch`): its events, and
/// the way to stop. Replies and events are read by one reader.
pub struct Watch {
    pub events: Receiver<Event>,
    writer: UnixStream,
    next_id: u64,
}

pub struct Closer(UnixStream);

impl Closer {
    pub fn close(&self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}
