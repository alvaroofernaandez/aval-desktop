//! How the open view learns of changes (#6): `review.watch` when core has it.
//! `hello` lists no methods, so the call itself is the test: a refusal means an
//! older core, and the caller polls.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::thread;
use std::time::Duration;

use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::events::Event;

/// How often the reader looks at its stop flag.
const LOOK: Duration = Duration::from_millis(100);

/// What the watch tells the view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// `diff.changed`: the repository at this root changed.
    Diff(String),
    /// Core hung up: the view goes back to polling.
    Ended,
}

/// A live `review.watch`; dropping it sends `review.unwatch` and ends the reader.
pub struct Feed {
    stop: Arc<AtomicBool>,
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// Watches the repository of `cwd`, calling `on` from a reader thread. `None`
/// when core refuses (an older core, or a folder that is no repository): the
/// caller polls.
pub fn watch(socket: &Path, cwd: &str, on: impl Fn(Change) + Send + 'static) -> Option<Feed> {
    let opened = Connection::open(socket).and_then(|conn| conn.watch(cwd));
    let mut watch = match opened {
        Ok(watch) => watch,
        Err(err) => {
            tracing::info!("review.watch refused, polling instead: {err}");
            return None;
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    let (flag, cwd) = (stop.clone(), cwd.to_string());
    thread::spawn(move || {
        while !flag.load(Ordering::Acquire) {
            match watch.events.recv_timeout(LOOK) {
                Ok(Event::DiffChanged { root }) => on(Change::Diff(root)),
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return on(Change::Ended),
            }
        }
        if let Err(err) = watch.unwatch(&cwd) {
            tracing::warn!("review.unwatch not sent: {err}");
        }
    });
    Some(Feed { stop })
}
