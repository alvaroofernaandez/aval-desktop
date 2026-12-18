//! `CoreTerminals` over core's socket: the agent's terminals are core terminals.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use super::terminals::{CoreTerminals, Seen};
use crate::client::Connection;
use crate::events::Event;
use crate::types::{Kill, Run, Subscribe, Wait};

pub struct SocketTerminals {
    socket: Option<PathBuf>,
    watching: Vec<(String, Receiver<Event>)>,
}

impl SocketTerminals {
    pub fn new(socket: Option<PathBuf>) -> Self {
        SocketTerminals {
            socket,
            watching: Vec::new(),
        }
    }

    fn open(&self) -> Result<Connection, String> {
        let socket = self.socket.as_ref().ok_or("no core socket")?;
        Connection::open(socket).map_err(|e| e.to_string())
    }
}

impl CoreTerminals for SocketTerminals {
    fn run(&mut self, command: Vec<String>, cwd: &str) -> Result<String, String> {
        let run = Run {
            command,
            cwd: cwd.to_string(),
            ..Run::default()
        };
        let id = self.open()?.call(&run).map_err(|e| e.to_string())?.id;
        // Replay from the first byte: the output printed before this call is not lost.
        let subscribe = Subscribe {
            terminals: vec![id.clone()],
            replay: true,
        };
        let events = self
            .open()?
            .subscribe(&subscribe)
            .map_err(|e| e.to_string())?;
        self.watching.push((id.clone(), events));
        Ok(id)
    }

    fn wait(&mut self, id: &str) -> Result<i32, String> {
        let wait = Wait {
            id: id.to_string(),
            timeout_ms: None,
        };
        let done = self.open()?.call(&wait).map_err(|e| e.to_string())?;
        Ok(done.terminal.exit_code)
    }

    fn kill(&mut self, id: &str) -> Result<(), String> {
        let kill = Kill {
            id: id.to_string(),
            children: false,
        };
        self.open()?.call(&kill).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn drain(&mut self) -> Vec<(String, Seen)> {
        let mut seen = Vec::new();
        for (id, events) in &self.watching {
            for event in events.try_iter() {
                match event {
                    Event::TerminalOutput { data, .. } => {
                        seen.push((id.clone(), Seen::Output(data)))
                    }
                    Event::TerminalExit { exit_code, .. } => {
                        seen.push((id.clone(), Seen::Exit(exit_code)))
                    }
                    _ => {}
                }
            }
        }
        seen
    }
}
