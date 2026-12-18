//! A fake core for tests: plays JSON-line fixtures over a unix socket
//! (docs/build.md, Tests).

use std::collections::HashMap;
use std::io::{self, BufReader};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread::{self, JoinHandle};

use serde_json::Value;

use crate::framing::{read_line, write_line};

/// One fixture: what the client must send and what the fake sends back.
pub mod acp;

pub struct Script {
    name: String,
    steps: Vec<(usize, Step)>,
}

enum Step {
    /// A request; the listed fields must be present, extra fields pass.
    Recv(Value),
    Send(Value),
    Close,
}

impl Script {
    pub fn load(path: &Path) -> io::Result<Self> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Self::parse(&name, &std::fs::read_to_string(path)?)
    }

    pub fn parse(name: &str, text: &str) -> io::Result<Self> {
        let bad = |n: usize, what: String| {
            io::Error::new(io::ErrorKind::InvalidData, format!("{name}:{n}: {what}"))
        };
        let mut steps = Vec::new();
        for (i, line) in text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
        {
            let n = i + 1;
            let mut value: Value = serde_json::from_str(line).map_err(|e| bad(n, e.to_string()))?;
            let step = if let Some(v) = value.get_mut("recv") {
                Step::Recv(v.take())
            } else if let Some(v) = value.get_mut("send") {
                Step::Send(v.take())
            } else if value.get("close") == Some(&Value::Bool(true)) {
                Step::Close
            } else {
                return Err(bad(n, "want recv, send or close".into()));
            };
            steps.push((n, step));
        }
        Ok(Script {
            name: name.to_string(),
            steps,
        })
    }

    pub(crate) fn play(&self, stream: UnixStream) -> Result<(), String> {
        let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        let mut writer = stream;
        let mut bound = HashMap::new();
        for (n, step) in &self.steps {
            let fail = |what: String| format!("{}:{n}: {what}", self.name);
            match step {
                Step::Recv(want) => {
                    let line = read_line(&mut reader)
                        .map_err(|e| fail(e.to_string()))?
                        .ok_or_else(|| fail(format!("connection closed, want {want}")))?;
                    let got: Value =
                        serde_json::from_slice(&line).map_err(|e| fail(e.to_string()))?;
                    if !matches(want, &got, &mut bound) {
                        return Err(fail(format!("got {got}, want {want}")));
                    }
                }
                Step::Send(line) => write_line(&mut writer, &substitute(line, &bound))
                    .map_err(|e| fail(e.to_string()))?,
                Step::Close => return Ok(()),
            }
        }
        Ok(())
    }
}

/// `want` is a subset of `got`; a string `"@name"` binds the value it meets,
/// and a name met again must see the same value.
fn matches(want: &Value, got: &Value, bound: &mut HashMap<String, Value>) -> bool {
    match (want, got) {
        (Value::String(s), _) if s.starts_with('@') => {
            bound.entry(s.clone()).or_insert_with(|| got.clone()) == got
        }
        (Value::Object(w), Value::Object(g)) => w
            .iter()
            .all(|(k, v)| g.get(k).is_some_and(|gv| matches(v, gv, bound))),
        _ => want == got,
    }
}

fn substitute(value: &Value, bound: &HashMap<String, Value>) -> Value {
    match value {
        Value::String(s) if bound.contains_key(s) => bound[s].clone(),
        Value::Object(map) => Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), substitute(v, bound)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(|v| substitute(v, bound)).collect()),
        _ => value.clone(),
    }
}

/// Serves one script per accepted connection, in order. Each plays on its own
/// thread, so a connection that waits (a watch) does not hold up the next one.
pub struct FakeCore {
    socket: PathBuf,
    thread: JoinHandle<Result<(), String>>,
}

impl FakeCore {
    /// Listens on `core.sock` in `dir`, a directory the caller owns.
    pub fn serve(dir: &Path, scripts: Vec<Script>) -> io::Result<Self> {
        let socket = dir.join("core.sock");
        let listener = UnixListener::bind(&socket)?;
        let thread = thread::spawn(move || {
            let mut plays = Vec::new();
            for script in scripts {
                let (stream, _) = listener.accept().map_err(|e| e.to_string())?;
                plays.push(thread::spawn(move || script.play(stream)));
            }
            for play in plays {
                play.join().map_err(|_| "a script panicked".to_string())??;
            }
            Ok(())
        });
        Ok(FakeCore { socket, thread })
    }

    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Waits for every script to end. `Err` is `<fixture>:<line>: <what>`.
    pub fn finish(self) -> Result<(), String> {
        self.thread
            .join()
            .map_err(|_| "fake core panicked".to_string())?
    }
}
