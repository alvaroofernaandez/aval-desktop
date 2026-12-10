//! One core terminal wired to a `Pane`: a reader thread applies its events, a
//! writer thread sends the input (docs/core-contract.md sections 6 and 9).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::{CellSize, Ls, Resize, SendData, Subscribe};

use super::pane::Pane;
use super::screen::Size;

pub struct Wired {
    pub pane: Arc<Mutex<Pane>>,
    input: Sender<Vec<u8>>,
    /// The size to tell core; a newer one replaces an unsent one.
    size: Arc<Mutex<Option<CellSize>>>,
    /// Wakes the writer for a size: an empty chunk. None without a writer.
    kick: Option<Sender<Vec<u8>>>,
    dirty: Arc<AtomicBool>,
    reader: Option<JoinHandle<()>>,
}

/// Connects for `id`: one connection subscribed with replay, one for `send`.
/// `notify` runs when the pane changes after the view last took the flag.
pub fn open(
    socket: &Path,
    id: &str,
    size: Size,
    notify: impl Fn() + Send + 'static,
) -> Result<Wired, ClientError> {
    // Subscribe first: events queue from this point, and replay covers the past.
    let events = Connection::open(socket)?.subscribe(&Subscribe {
        terminals: vec![id.to_owned()],
        replay: true,
    })?;
    let mut requests = Connection::open(socket)?;
    let mut pane = Pane::new(id, size);
    // The state before the first event: a `restoring` terminal then going `alive`
    // is a new stream. Events queue meanwhile; a failed `ls` leaves it unknown.
    if let Some(info) = requests
        .call(&Ls {})
        .ok()
        .and_then(|all| all.into_iter().find(|t| t.id == id))
    {
        pane.set_state(info.state);
    }
    let pane = Arc::new(Mutex::new(pane));
    let dirty = Arc::new(AtomicBool::new(false));

    let reader = {
        let (pane, dirty) = (pane.clone(), dirty.clone());
        thread::spawn(move || {
            for event in events {
                if !apply(&pane, &dirty, &event, &notify) {
                    return;
                }
            }
        })
    };

    let size: Arc<Mutex<Option<CellSize>>> = Arc::default();
    let (input, queue) = mpsc::channel::<Vec<u8>>();
    let terminal = id.to_owned();
    let pending = size.clone();
    thread::spawn(move || {
        while let Ok(first) = queue.recv() {
            let data = coalesce(first, &queue);
            // Before the bytes: a program that starts drawing wants its size first.
            if let Some(size) = take_size(&pending) {
                match requests.call(&Resize {
                    id: terminal.clone(),
                    size,
                }) {
                    // `not_running`: the terminal exited and the pane says so.
                    Ok(_) | Err(ClientError::Core(_)) => {}
                    Err(_) => break,
                }
            }
            if data.is_empty() {
                continue;
            }
            let send = SendData {
                id: terminal.clone(),
                data,
            };
            if requests.call(&send).is_err() {
                break;
            }
        }
    });
    Ok(Wired {
        pane,
        kick: Some(input.clone()),
        size,
        input,
        dirty,
        reader: Some(reader),
    })
}

/// Applies one event; false when the pane lock is poisoned. Wakes the view on
/// the clean to dirty edge only: one repaint per frame.
fn apply(pane: &Mutex<Pane>, dirty: &AtomicBool, event: &Event, notify: &dyn Fn()) -> bool {
    let Ok(mut pane) = pane.lock() else {
        return false;
    };
    let changed = pane.on(event);
    drop(pane);
    if changed && !dirty.swap(true, Ordering::AcqRel) {
        notify();
    }
    true
}

fn take_size(size: &Mutex<Option<CellSize>>) -> Option<CellSize> {
    size.lock().ok()?.take()
}

/// The first chunk plus everything already queued, as one `send`.
pub fn coalesce(mut first: Vec<u8>, queue: &Receiver<Vec<u8>>) -> Vec<u8> {
    while let Ok(more) = queue.try_recv() {
        first.extend(more);
    }
    first
}

impl Wired {
    /// A wire with no threads: typed bytes go to the returned receiver and
    /// events come through `apply`. For tests of the view.
    pub fn local(pane: Pane) -> (Wired, Receiver<Vec<u8>>) {
        let (input, queue) = mpsc::channel();
        let wired = Wired {
            pane: Arc::new(Mutex::new(pane)),
            input,
            size: Arc::default(),
            kick: None,
            dirty: Arc::new(AtomicBool::new(false)),
            reader: None,
        };
        (wired, queue)
    }

    /// Applies an event as the reader thread does.
    pub fn apply(&self, event: &Event, notify: &dyn Fn()) {
        apply(&self.pane, &self.dirty, event, notify);
    }

    /// Tells core the pane's size at the next writer wake; sizes queued before
    /// that collapse into the last one.
    pub fn resize(&self, size: CellSize) {
        if let Ok(mut pending) = self.size.lock() {
            *pending = Some(size);
        }
        if let Some(kick) = &self.kick {
            let _ = kick.send(Vec::new());
        }
    }

    /// The size not yet sent, if any.
    pub fn take_size(&self) -> Option<CellSize> {
        take_size(&self.size)
    }

    /// Queues typed bytes for the writer thread.
    pub fn send(&self, bytes: Vec<u8>) {
        let _ = self.input.send(bytes);
    }

    /// True once after the pane changed; the view calls it when it paints.
    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }

    /// Waits for the reader to end, which it does when core closes the stream.
    pub fn join(&mut self) {
        let _ = self.reader.take().map(JoinHandle::join);
    }
}
