//! The ACP client: blocking I/O, one reader thread, `mpsc` (as the core client).

use std::collections::VecDeque;
use std::io::{self, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::messages::{
    self, Incoming, Initialized, PROTOCOL_VERSION, RpcError, initialized, notification, request,
    response,
};
use crate::framing::{read_line, write_line};

#[derive(Debug)]
pub enum AcpError {
    Io(io::Error),
    Rpc(RpcError),
    /// The agent speaks a protocol version other than 1.
    Version(u64),
    /// The stream ended before the answer.
    Closed,
    Malformed(String),
}

/// What `poll` found: a line, nothing yet, or the agent's stream has ended.
#[derive(Debug)]
pub enum Poll {
    Line(Incoming),
    Idle,
    Closed,
}

pub struct AcpClient<W: Write> {
    writer: Option<W>,
    lines: Receiver<Incoming>,
    /// Lines that arrived while `call` waited for its answer.
    backlog: VecDeque<Incoming>,
    next_id: u64,
}

impl<W: Write> AcpClient<W> {
    pub fn new<R: Read + Send + 'static>(reader: R, writer: W) -> Self {
        let (tx, lines) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(reader);
            while let Ok(Some(line)) = read_line(&mut reader) {
                // A line that is not JSON-RPC is dropped: logging it would log content.
                if let Ok(incoming) = messages::parse(&line)
                    && tx.send(incoming).is_err()
                {
                    return;
                }
            }
        });
        AcpClient {
            writer: Some(writer),
            lines,
            backlog: VecDeque::new(),
            next_id: 1,
        }
    }

    fn write(&mut self, msg: &Value) -> io::Result<()> {
        match self.writer.as_mut() {
            Some(w) => write_line(w, msg),
            None => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }

    /// Sends a request without waiting; its answer is the `Response` with the returned id.
    pub fn send(&mut self, method: &str, params: Value) -> io::Result<u64> {
        let id = self.next_id;
        self.next_id += 1;
        self.write(&request(id, method, params))?;
        Ok(id)
    }

    /// Sends a request and waits for its answer; other lines wait in the backlog.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, AcpError> {
        let id = self.send(method, params).map_err(AcpError::Io)?;
        loop {
            let line = self.lines.recv().map_err(|_| AcpError::Closed)?;
            match line {
                Incoming::Response { id: got, outcome } if got == id => {
                    return outcome.map_err(AcpError::Rpc);
                }
                other => self.backlog.push_back(other),
            }
        }
    }

    /// The next line that arrived while `call` waited, without waiting for more.
    pub fn buffered(&mut self) -> Option<Incoming> {
        self.backlog.pop_front()
    }

    pub fn notify(&mut self, method: &str, params: Value) -> io::Result<()> {
        self.write(&notification(method, params))
    }

    /// Answers a request of the agent with the id it sent.
    pub fn respond(&mut self, id: &Value, result: Value) -> io::Result<()> {
        self.write(&response(id, result))
    }

    /// Refuses a request of the agent.
    pub fn respond_error(&mut self, id: &Value, code: i64, message: &str) -> io::Result<()> {
        self.write(&messages::error_response(id, code, message))
    }

    /// The next line from the agent: what `call` set aside first, then the stream.
    pub fn recv(&mut self) -> Option<Incoming> {
        self.backlog.pop_front().or_else(|| self.lines.recv().ok())
    }

    /// As `recv`, but `None` too when nothing arrives within `wait`
    /// (the prompt timeout of the conversation).
    pub fn recv_timeout(&mut self, wait: Duration) -> Option<Incoming> {
        self.backlog
            .pop_front()
            .or_else(|| self.lines.recv_timeout(wait).ok())
    }

    /// As `recv_timeout`, but tells an idle wait from an ended stream.
    pub fn poll(&mut self, wait: Duration) -> Poll {
        if let Some(line) = self.backlog.pop_front() {
            return Poll::Line(line);
        }
        match self.lines.recv_timeout(wait) {
            Ok(line) => Poll::Line(line),
            Err(mpsc::RecvTimeoutError::Timeout) => Poll::Idle,
            Err(mpsc::RecvTimeoutError::Disconnected) => Poll::Closed,
        }
    }

    pub fn initialize(&mut self) -> Result<Initialized, AcpError> {
        let result = self.call("initialize", json!({"protocolVersion": PROTOCOL_VERSION}))?;
        let init = initialized(&result).ok_or_else(|| AcpError::Malformed("initialize".into()))?;
        match init.protocol_version {
            PROTOCOL_VERSION => Ok(init),
            other => Err(AcpError::Version(other)),
        }
    }

    pub fn new_session(&mut self, cwd: &str) -> Result<String, AcpError> {
        let result = self.new_session_result(cwd)?;
        result["sessionId"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| AcpError::Malformed("session/new".into()))
    }

    /// `session/new`, whole: the session id and what the agent lists with it (its modes).
    pub fn new_session_result(&mut self, cwd: &str) -> Result<Value, AcpError> {
        let result = self.call("session/new", json!({"cwd": cwd, "mcpServers": []}))?;
        match result["sessionId"].is_string() {
            true => Ok(result),
            false => Err(AcpError::Malformed("session/new".into())),
        }
    }

    /// Closes the agent's stdin: the proxy ends the agent when it sees that.
    pub fn close_input(&mut self) {
        self.writer = None;
    }
}

/// A running `aval acp` child; dropping it ends the child.
pub struct Agent {
    pub client: AcpClient<ChildStdin>,
    child: Child,
    grace: Duration,
}

impl Agent {
    pub fn spawn(
        program: &Path,
        args: &[String],
        cwd: &Path,
        grace: Duration,
    ) -> io::Result<Agent> {
        let mut child = Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        let (Some(stdin), Some(stdout)) = (stdin, stdout) else {
            let _ = child.kill();
            return Err(io::Error::other("agent pipes missing"));
        };
        Ok(Agent {
            client: AcpClient::new(stdout, stdin),
            child,
            grace,
        })
    }
}

impl Drop for Agent {
    /// Closes stdin and waits `grace` for the child to end by itself, then kills it.
    fn drop(&mut self) {
        self.client.close_input();
        let deadline = Instant::now() + self.grace;
        while Instant::now() < deadline {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
