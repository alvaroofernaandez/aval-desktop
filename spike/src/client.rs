//! Throwaway client of aval core (docs/core-contract.md). Not the protocol crate (#31).

use std::io::{self, BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// The socket path rule of docs/core-contract.md section 2.
pub fn socket_path(xdg_runtime: Option<&str>, xdg_state: Option<&str>, home: &str) -> PathBuf {
    let abs = |v: Option<&str>| v.filter(|v| v.starts_with('/')).map(PathBuf::from);
    if let Some(run) = abs(xdg_runtime) {
        return run.join("aval/core.sock");
    }
    let state = abs(xdg_state).unwrap_or_else(|| Path::new(home).join(".local/state"));
    state.join("aval/core/core.sock")
}

pub fn default_socket_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    socket_path(
        std::env::var("XDG_RUNTIME_DIR").ok().as_deref(),
        std::env::var("XDG_STATE_HOME").ok().as_deref(),
        &home,
    )
}

// Fields are only read through Debug, in error messages.
#[allow(dead_code)]
#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Core { code: String, message: String },
    Closed,
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

/// One connection, after `hello`.
pub struct Conn {
    writer: UnixStream,
    reader: BufReader<UnixStream>,
    next_id: u64,
}

impl Conn {
    pub fn connect(path: &Path) -> Result<Self, Error> {
        let writer = UnixStream::connect(path)?;
        let reader = BufReader::new(writer.try_clone()?);
        let mut conn = Conn {
            writer,
            reader,
            next_id: 1,
        };
        conn.call("hello", hello())?;
        Ok(conn)
    }

    /// Sends one request and reads lines until its response. Events met on the way are dropped.
    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let id = self.next_id;
        self.next_id += 1;
        let mut req = json!({"id": id, "method": method});
        if !params.is_null() {
            req["params"] = params;
        }
        write_line(&mut self.writer, &req)?;
        loop {
            let line = read_line(&mut self.reader)?;
            if line.get("event").is_some() {
                continue;
            }
            // An error with id 0 belongs to the current call (contract section 4).
            let rid = line["id"].as_u64().unwrap_or(0);
            if rid != id && rid != 0 {
                continue;
            }
            if let Some(err) = line.get("error") {
                return Err(Error::Core {
                    code: err["code"].as_str().unwrap_or("").to_owned(),
                    message: err["message"].as_str().unwrap_or("").to_owned(),
                });
            }
            return Ok(line.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    /// Reads the next event line. Only for a subscribed connection.
    pub fn next_event(&mut self) -> Result<Value, Error> {
        loop {
            let line = read_line(&mut self.reader)?;
            if line.get("event").is_some() {
                return Ok(line);
            }
        }
    }
}

fn write_line(w: &mut UnixStream, v: &Value) -> io::Result<()> {
    let mut line = serde_json::to_vec(v)?;
    line.push(b'\n');
    w.write_all(&line)
}

fn read_line(r: &mut BufReader<UnixStream>) -> Result<Value, Error> {
    let mut line = String::new();
    if r.read_line(&mut line)? == 0 {
        return Err(Error::Closed);
    }
    serde_json::from_str(&line).map_err(|e| Error::Io(e.into()))
}

fn hello() -> Value {
    json!({"version": 1})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;
    use std::thread;

    #[test]
    fn socket_path_prefers_absolute_runtime_dir() {
        assert_eq!(
            socket_path(Some("/run/user/1"), Some("/s"), "/h"),
            PathBuf::from("/run/user/1/aval/core.sock")
        );
    }

    #[test]
    fn socket_path_falls_back_to_state_dir_then_home() {
        assert_eq!(
            socket_path(Some("rel"), Some("/s"), "/h"),
            PathBuf::from("/s/aval/core/core.sock")
        );
        assert_eq!(
            socket_path(None, Some("rel"), "/h"),
            PathBuf::from("/h/.local/state/aval/core/core.sock")
        );
    }

    /// A fake core: answers `hello`, then plays `script` (recv method, send line) in order.
    fn fake(script: Vec<(&'static str, Value)>) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.sock");
        let listener = UnixListener::bind(&path).unwrap();
        thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut w = stream.try_clone().unwrap();
            let mut r = BufReader::new(stream);
            let req = read_line(&mut r).unwrap();
            assert_eq!(req["method"], "hello");
            assert_eq!(req["params"]["version"], 1);
            write_line(&mut w, &json!({"id": req["id"], "result": {"version": 1}})).unwrap();
            for (method, mut reply) in script {
                if method.is_empty() {
                    write_line(&mut w, &reply).unwrap();
                    continue;
                }
                let req = read_line(&mut r).unwrap();
                assert_eq!(req["method"], method);
                if reply.get("event").is_none() {
                    reply["id"] = req["id"].clone();
                }
                write_line(&mut w, &reply).unwrap();
            }
        });
        (dir, path)
    }

    #[test]
    fn call_returns_the_result_matched_by_id() {
        let (_dir, path) = fake(vec![("ls", json!({"result": [{"id": "t1"}]}))]);
        let mut conn = Conn::connect(&path).unwrap();
        let v = conn.call("ls", Value::Null).unwrap();
        assert_eq!(v, json!([{"id": "t1"}]));
    }

    #[test]
    fn call_maps_an_error_response() {
        let (_dir, path) = fake(vec![(
            "send",
            json!({"error": {"code": "not_running", "message": "x"}}),
        )]);
        let mut conn = Conn::connect(&path).unwrap();
        match conn.call("send", json!({"id": "t1", "data": ""})) {
            Err(Error::Core { code, .. }) => assert_eq!(code, "not_running"),
            other => panic!("want not_running, got {other:?}"),
        }
    }

    #[test]
    fn subscribed_connection_reads_events() {
        let (_dir, path) = fake(vec![
            ("subscribe", json!({"result": {}})),
            (
                "",
                json!({"event": "terminal.output", "terminal": "t1", "data": "aGk="}),
            ),
        ]);
        let mut conn = Conn::connect(&path).unwrap();
        conn.call("subscribe", json!({"replay": true})).unwrap();
        let ev = conn.next_event().unwrap();
        assert_eq!(ev["event"], "terminal.output");
        assert_eq!(ev["data"], "aGk=");
    }
}
