//! A core terminal wired to an emulator through the #31 client: a reader thread
//! feeds the screen, a writer thread sends input.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Instant;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::stream::{Apply, TerminalStream};
use aval_desktop_protocol::types::{Kill, Run, SendData, Subscribe, TerminalState};
use futures::channel::mpsc as fmpsc;

use crate::screen::{Screen, Size};
use crate::view::Shared;

pub struct Wired {
    pub id: String,
    pub shared: Arc<Shared>,
    pub input: mpsc::Sender<Vec<u8>>,
    pub changed: fmpsc::UnboundedReceiver<()>,
    pub exited: Arc<AtomicBool>,
}

pub fn open(socket: &Path, command: Vec<String>) -> Result<Wired, ClientError> {
    let mut req = Connection::open(socket)?;
    let cwd = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let id = req
        .call(&Run {
            command,
            cwd,
            ..Default::default()
        })?
        .id;
    let events = Connection::open(socket)?.subscribe(&Subscribe {
        terminals: vec![id.clone()],
        replay: true,
    })?;
    let shared = Arc::new(Shared {
        screen: Mutex::new(Screen::new(Size { cols: 80, rows: 24 })),
        dirty: AtomicBool::new(false),
        bytes_in: AtomicU64::new(0),
        fed_at: Mutex::new(None),
    });
    let exited = Arc::new(AtomicBool::new(false));

    let (tx, changed) = fmpsc::unbounded();
    {
        let (shared, exited, id) = (shared.clone(), exited.clone(), id.clone());
        let pane = format!("{id}.pane");
        thread::spawn(move || {
            let mut stream = TerminalStream::default();
            for ev in events {
                match ev {
                    Event::TerminalOutput {
                        terminal,
                        data,
                        seq,
                    } if terminal == id => {
                        let Ok(mut s) = shared.screen.lock() else {
                            break;
                        };
                        let fed = match stream.output(seq, &data) {
                            Apply::Reset(bytes) => {
                                s.reset(seq);
                                s.feed(bytes);
                                bytes.len()
                            }
                            Apply::Feed(bytes) => {
                                s.feed(bytes);
                                bytes.len()
                            }
                            Apply::Skip => continue,
                        };
                        drop(s);
                        shared.bytes_in.fetch_add(fed as u64, Ordering::AcqRel);
                        if let Ok(mut f) = shared.fed_at.lock() {
                            *f = Some(Instant::now());
                        }
                    }
                    Event::TerminalResync { terminal, .. }
                    | Event::TerminalGap { terminal, .. }
                        if terminal == id =>
                    {
                        stream.resync();
                        continue;
                    }
                    Event::ModelChanged { change }
                        if change.op == "state"
                            && change.pane.as_deref() == Some(pane.as_str())
                            && change.state == Some(TerminalState::Exited) =>
                    {
                        exited.store(true, Ordering::Release);
                    }
                    _ => continue,
                }
                // Wake the view once per batch; it clears `dirty` when it reads the grid.
                if !shared.dirty.swap(true, Ordering::AcqRel) && tx.unbounded_send(()).is_err() {
                    break;
                }
            }
        });
    }

    let (input, rx) = mpsc::channel::<Vec<u8>>();
    {
        let id = id.clone();
        thread::spawn(move || {
            while let Ok(mut data) = rx.recv() {
                while let Ok(more) = rx.try_recv() {
                    data.extend(more);
                }
                if req
                    .call(&SendData {
                        id: id.clone(),
                        data,
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
    }
    Ok(Wired {
        id,
        shared,
        input,
        changed,
        exited,
    })
}

/// Resizes the pty through the shell while core has no resize (aval#410).
pub fn stty_resizer(input: mpsc::Sender<Vec<u8>>) -> Box<dyn Fn(Size)> {
    Box::new(move |s: Size| {
        let _ = input.send(format!(" stty cols {} rows {}\r", s.cols, s.rows).into_bytes());
    })
}

pub fn kill(socket: &Path, id: &str) {
    if let Ok(mut c) = Connection::open(socket) {
        let _ = c.call(&Kill {
            id: id.into(),
            children: false,
        });
    }
}
