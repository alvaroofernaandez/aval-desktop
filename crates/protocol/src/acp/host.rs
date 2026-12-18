//! What the client answers on its own: `terminal/*` through core and `fs/*` in the folder.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::files;
use super::terminals::{CoreTerminals, Observed, Seen, Terminals};

pub struct Host<C: CoreTerminals> {
    terminals: Terminals<C>,
    cwd: PathBuf,
}

impl<C: CoreTerminals> Host<C> {
    pub fn new(core: C, cwd: &Path, cap: usize) -> Self {
        Host {
            terminals: Terminals::new(core, cap),
            cwd: cwd.to_path_buf(),
        }
    }

    pub fn core(&self) -> &C {
        self.terminals.core()
    }

    pub fn core_mut(&mut self) -> &mut C {
        self.terminals.core_mut()
    }

    /// Parks a `terminal/wait_for_exit` on a terminal that has not ended, so the
    /// loop keeps serving other messages; `ready` answers it later.
    pub fn defer(&mut self, request: &Value, method: &str, params: &Value) -> bool {
        self.pump();
        method == "terminal/wait_for_exit" && self.terminals.park(request, params)
    }

    /// The parked waits whose terminal has ended: the request id and its answer.
    pub fn ready(&mut self) -> Vec<(Value, Result<Value, String>)> {
        self.pump();
        self.terminals.answered()
    }

    /// What the agent's terminals did since the last look, oldest first.
    pub fn observed(&mut self) -> Vec<Observed> {
        self.pump();
        self.terminals.take_seen()
    }

    /// Kills every terminal the agent left running.
    pub fn close(&mut self) {
        self.terminals.kill_all();
    }

    /// What core printed so far goes in.
    fn pump(&mut self) {
        for (id, seen) in self.terminals.core_mut().drain() {
            match seen {
                Seen::Output(bytes) => self.terminals.feed(&id, &bytes),
                Seen::Exit(code) => self.terminals.exited(&id, code),
            }
        }
    }

    /// Answers `terminal/*` and `fs/*`; `None` for any other method.
    pub fn handle(&mut self, method: &str, params: &Value) -> Option<Result<Value, String>> {
        match method {
            "fs/read_text_file" => Some(files::read(&self.cwd, params)),
            "fs/write_text_file" => Some(files::write(&self.cwd, params)),
            m if m.starts_with("terminal/") => {
                self.pump();
                let mut params = params.clone();
                if params["cwd"].is_null() {
                    params["cwd"] = Value::from(self.cwd.to_string_lossy());
                }
                self.terminals.handle(method, &params)
            }
            _ => None,
        }
    }
}
