//! What the client answers on its own: `terminal/*` through core and `fs/*` in the folder.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::files;
use super::terminals::{CoreTerminals, Seen, Terminals};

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

    /// Answers `terminal/*` and `fs/*`; `None` for any other method.
    pub fn handle(&mut self, method: &str, params: &Value) -> Option<Result<Value, String>> {
        match method {
            "fs/read_text_file" => Some(files::read(&self.cwd, params)),
            "fs/write_text_file" => Some(files::write(&self.cwd, params)),
            m if m.starts_with("terminal/") => {
                // What core printed so far goes in before the answer.
                for (id, seen) in self.terminals.core_mut().drain() {
                    match seen {
                        Seen::Output(bytes) => self.terminals.feed(&id, &bytes),
                        Seen::Exit(code) => self.terminals.exited(&id, code),
                    }
                }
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
