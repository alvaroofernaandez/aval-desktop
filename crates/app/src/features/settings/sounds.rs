//! The Sonidos switch of Ajustes > Avisos, through core's `notify.get` and
//! `notify.set` (aval#417).

use std::path::Path;
use std::thread;

use futures::channel::mpsc::UnboundedReceiver;

use aval_desktop_protocol::client::{ClientError, Closer, Connection, NO_TERMINAL};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::notify::{NotifyGet, NotifySet, NotifySettings};
use aval_desktop_protocol::types::Subscribe;

/// What the Sonidos row shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sounds {
    pub on: bool,
    /// The switch takes clicks only with a core that serves both methods.
    pub enabled: bool,
    /// Core's message, shown as the row's hint.
    pub note: Option<String>,
}

/// What `notify.get` gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// No core, or one without both methods: the switch shows the file, disabled.
    Unsupported,
    Ready(NotifySettings),
    Failed(String),
}

/// Core's own message for a refusal, the error text for anything else.
fn message(err: ClientError) -> String {
    match err {
        ClientError::Core(e) => e.message,
        other => other.to_string(),
    }
}

/// `notify.get`, when core's `hello` lists both methods, and, when it lists
/// `notify.changed`, the changes that follow. The subscribe goes first, so
/// none falls between the get and the stream.
pub fn read(socket: &Path) -> (Read, Option<Changes>) {
    let mut conn = match Connection::open(socket) {
        Ok(conn) => conn,
        Err(err) => {
            tracing::warn!("notify settings: {err}");
            return (Read::Unsupported, None);
        }
    };
    let served = |m: &str| conn.hello().methods.iter().any(|x| x == m);
    if !(served("notify.get") && served("notify.set")) {
        return (Read::Unsupported, None);
    }
    let follow = conn.hello().events.iter().any(|e| e == "notify.changed");
    if follow {
        let sub = Subscribe {
            terminals: vec![NO_TERMINAL.to_string()],
            replay: false,
        };
        if let Err(err) = conn.call(&sub) {
            return (Read::Failed(message(err)), None);
        }
    }
    let read = match conn.call(&NotifyGet {}) {
        Ok(settings) => Read::Ready(settings),
        Err(err) => return (Read::Failed(message(err)), None),
    };
    let changes = follow.then(|| {
        conn.closer()
            .ok()
            .map(|hangup| changes(conn, Hangup(hangup)))
    });
    (read, changes.flatten())
}

/// The event connection: closing it ends its reader at once, not at the next event.
pub struct Hangup(Closer);

impl Drop for Hangup {
    fn drop(&mut self) {
        self.0.close();
    }
}

/// The `notify.changed` stream of the read connection, and the way to end it.
pub type Changes = (UnboundedReceiver<NotifySettings>, Hangup);

/// Each `notify.changed` of the connection; ends with it, or when the receiver drops.
fn changes(conn: Connection, hangup: Hangup) -> Changes {
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let raw = conn.events();
    thread::spawn(move || {
        for value in raw {
            if let Ok(Event::NotifyChanged { notify }) = serde_json::from_value(value)
                && tx.unbounded_send(notify).is_err()
            {
                return;
            }
        }
    });
    (rx, hangup)
}

/// `notify.set`: a full replace; the result is what core stored.
pub fn write(socket: &Path, settings: &NotifySettings) -> Result<NotifySettings, String> {
    let mut conn = Connection::open(socket).map_err(message)?;
    conn.call(&NotifySet(settings.clone())).map_err(message)
}
