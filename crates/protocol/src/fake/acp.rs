//! A fake ACP agent: plays a `Script` on the far end of a socket pair.

use std::os::unix::net::UnixStream;
use std::thread::{self, JoinHandle};

use crate::acp::terminals::Seen;
use crate::fake::Script;

/// The client's end of the pipe, and the agent thread: it returns the first
/// line where the client's traffic left the script (`<fixture>:<line>: <what>`).
pub fn serve(script: Script) -> (UnixStream, JoinHandle<Result<(), String>>) {
    let (client, agent) = UnixStream::pair().expect("socket pair");
    (client, thread::spawn(move || script.play(agent)))
}

/// A core that records what the terminal mapping asked of it.
#[derive(Default)]
pub struct RecordingCore {
    pub calls: Vec<String>,
    /// Every call also lands here, so a test can read it after the core is dropped.
    pub mirror: Option<std::sync::Arc<std::sync::Mutex<Vec<String>>>>,
    pub exit_code: i32,
    /// What `drain` hands over, once.
    pub seen: Vec<(String, Seen)>,
}

impl RecordingCore {
    fn note(&mut self, call: String) {
        if let Some(m) = &self.mirror {
            m.lock().unwrap().push(call.clone());
        }
        self.calls.push(call);
    }
}

impl crate::acp::terminals::CoreTerminals for RecordingCore {
    fn run(&mut self, command: Vec<String>, cwd: &str) -> Result<String, String> {
        self.note(format!("run {} @ {cwd}", command.join(" ")));
        Ok("core-1".into())
    }

    fn wait(&mut self, id: &str) -> Result<i32, String> {
        self.note(format!("wait {id}"));
        Ok(self.exit_code)
    }

    fn kill(&mut self, id: &str) -> Result<(), String> {
        self.note(format!("kill {id}"));
        Ok(())
    }

    fn drain(&mut self) -> Vec<(String, Seen)> {
        std::mem::take(&mut self.seen)
    }
}
