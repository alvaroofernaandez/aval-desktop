//! `terminal/*` requests of the agent mapped onto core (issue #39). The shapes
//! are the ACP schema's and are not in aval's profile: hypothesis. The same
//! core terminal is the pane the person can open.

use std::collections::HashMap;

use serde_json::{Value, json};

/// What core said about a terminal since the last look.
#[derive(Debug, PartialEq)]
pub enum Seen {
    Output(Vec<u8>),
    Exit(i32),
}

/// What the mapping needs from core: `run`, `wait` and `kill`.
pub trait CoreTerminals {
    fn run(&mut self, command: Vec<String>, cwd: &str) -> Result<String, String>;
    /// Blocks until the terminal ends; its exit code.
    fn wait(&mut self, id: &str) -> Result<i32, String>;
    fn kill(&mut self, id: &str) -> Result<(), String>;
    /// The `terminal.output` and `terminal.exit` events that arrived, oldest first.
    fn drain(&mut self) -> Vec<(String, Seen)> {
        Vec::new()
    }
}

/// What the terminals of the agent did, for the window to draw.
#[derive(Debug, PartialEq)]
pub enum Observed {
    Started {
        id: String,
        command: String,
        cwd: String,
    },
    Output {
        id: String,
        bytes: Vec<u8>,
    },
    Exit {
        id: String,
        code: i32,
    },
    /// Released or killed before it exited.
    Stopped {
        id: String,
    },
}

struct Term {
    output: Vec<u8>,
    truncated: bool,
    exit: Option<i32>,
    /// `Observed::Stopped` was reported.
    stopped: bool,
}

pub struct Terminals<C: CoreTerminals> {
    core: C,
    cap: usize,
    live: HashMap<String, Term>,
    /// `wait_for_exit` requests (their JSON-RPC ids) waiting for a terminal to end.
    waiting: Vec<(Value, String)>,
    seen: Vec<Observed>,
}

impl<C: CoreTerminals> Terminals<C> {
    /// `cap`: the most output bytes kept per terminal; the oldest go first.
    pub fn new(core: C, cap: usize) -> Self {
        Terminals {
            core,
            cap,
            live: HashMap::new(),
            waiting: Vec::new(),
            seen: Vec::new(),
        }
    }

    pub fn core(&self) -> &C {
        &self.core
    }

    pub fn core_mut(&mut self) -> &mut C {
        &mut self.core
    }

    /// A `terminal.output` event of core.
    pub fn feed(&mut self, id: &str, bytes: &[u8]) {
        let cap = self.cap;
        let Some(t) = self.live.get_mut(id) else {
            return;
        };
        t.output.extend_from_slice(bytes);
        let output = Observed::Output {
            id: id.to_string(),
            bytes: bytes.to_vec(),
        };
        self.seen.push(output);
        if t.output.len() > cap {
            let mut cut = t.output.len() - cap;
            // Do not start in the middle of a UTF-8 character.
            while cut < t.output.len() && t.output[cut] & 0b1100_0000 == 0b1000_0000 {
                cut += 1;
            }
            t.output.drain(..cut);
            t.truncated = true;
        }
    }

    /// A `terminal.exit` event of core.
    pub fn exited(&mut self, id: &str, code: i32) {
        if let Some(t) = self.live.get_mut(id)
            && t.exit.replace(code).is_none()
        {
            let id = id.to_string();
            self.seen.push(Observed::Exit { id, code });
        }
    }

    /// What the terminals did since the last look, oldest first.
    pub fn take_seen(&mut self) -> Vec<Observed> {
        std::mem::take(&mut self.seen)
    }

    /// Parks request `request` to wait for the terminal in `params` if it has not
    /// ended; false when it is unknown or already ended (answer it with `handle`).
    pub fn park(&mut self, request: &Value, params: &Value) -> bool {
        let Ok(id) = self.known(params) else {
            return false;
        };
        if self.live[&id].exit.is_some() {
            return false;
        }
        self.waiting.push((request.clone(), id));
        true
    }

    /// Reports a terminal that went away before its exit, once.
    fn stop(&mut self, id: &str) {
        if let Some(t) = self.live.get_mut(id)
            && t.exit.is_none()
            && !std::mem::replace(&mut t.stopped, true)
        {
            self.seen.push(Observed::Stopped { id: id.to_string() });
        }
    }

    /// The parked waits that can be answered: the exit code of a terminal that
    /// ended, or an error for one that was released or killed first (ACP does not
    /// say what a pending wait gets then; the agent must not wait forever).
    pub fn answered(&mut self) -> Vec<(Value, Result<Value, String>)> {
        let mut still = Vec::new();
        let mut done = Vec::new();
        for (req, id) in std::mem::take(&mut self.waiting) {
            match self.live.get(&id) {
                Some(t) => match t.exit {
                    Some(code) => done.push((req, Ok(json!({"exitCode": code})))),
                    None => still.push((req, id)),
                },
                None => done.push((req, Err(format!("terminal {id} was released")))),
            }
        }
        self.waiting = still;
        done
    }

    /// Kills every terminal not released: the agent is gone.
    /// Parked waits stay: `answered` refuses them, so none is left hanging.
    pub fn kill_all(&mut self) {
        let ids: Vec<String> = self.live.keys().cloned().collect();
        for id in ids {
            self.stop(&id);
            let _ = self.core.kill(&id);
        }
        self.live.clear();
    }

    /// Answers `terminal/create`, `output`, `wait_for_exit`, `kill` and
    /// `release`; `None` for any other method.
    pub fn handle(&mut self, method: &str, params: &Value) -> Option<Result<Value, String>> {
        let op = method.strip_prefix("terminal/")?;
        Some(match op {
            "create" => self.create(params),
            "output" | "wait_for_exit" | "kill" | "release" => match self.known(params) {
                Ok(id) => self.on(op, &id),
                Err(e) => Err(e),
            },
            _ => return None,
        })
    }

    fn create(&mut self, params: &Value) -> Result<Value, String> {
        let program = params["command"].as_str().ok_or("command missing")?;
        let args = params["args"].as_array().into_iter().flatten();
        let command: Vec<String> = std::iter::once(program)
            .chain(args.filter_map(Value::as_str))
            .map(str::to_string)
            .collect();
        let command_line = command.join(" ");
        let cwd = params["cwd"].as_str().unwrap_or_default();
        let id = self.core.run(command, cwd)?;
        let term = Term {
            output: Vec::new(),
            truncated: false,
            exit: None,
            stopped: false,
        };
        self.seen.push(Observed::Started {
            id: id.clone(),
            command: command_line,
            cwd: cwd.to_string(),
        });
        self.live.insert(id.clone(), term);
        Ok(json!({"terminalId": id}))
    }

    fn known(&self, params: &Value) -> Result<String, String> {
        let id = params["terminalId"].as_str().ok_or("terminalId missing")?;
        self.live
            .contains_key(id)
            .then(|| id.to_string())
            .ok_or_else(|| format!("unknown terminal {id}"))
    }

    fn on(&mut self, op: &str, id: &str) -> Result<Value, String> {
        match op {
            "output" => {
                let t = &self.live[id];
                let mut out =
                    json!({"output": String::from_utf8_lossy(&t.output), "truncated": t.truncated});
                if let Some(code) = t.exit {
                    out["exitStatus"] = json!({"exitCode": code});
                }
                Ok(out)
            }
            "wait_for_exit" => {
                let code = self.core.wait(id)?;
                if let Some(t) = self.live.get_mut(id) {
                    t.exit = Some(code);
                }
                Ok(json!({"exitCode": code}))
            }
            "kill" => {
                self.core.kill(id)?;
                self.stop(id);
                Ok(json!({}))
            }
            _ => {
                // release: forget it, and kill it if it has not ended.
                self.stop(id);
                let ended = self.live.remove(id).is_some_and(|t| t.exit.is_some());
                if !ended {
                    let _ = self.core.kill(id);
                }
                Ok(json!({}))
            }
        }
    }
}

impl<C: CoreTerminals> Drop for Terminals<C> {
    fn drop(&mut self) {
        // The agent is gone: its parked waits are dropped with it, nobody is left to answer.
        self.kill_all();
    }
}
