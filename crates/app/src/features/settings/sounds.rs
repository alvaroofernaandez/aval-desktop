//! The Sonidos switch of Ajustes > Avisos, through core's `notify.get` and
//! `notify.set` (aval#417).

use std::path::Path;

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::notify::{NotifyGet, NotifySet, NotifySettings};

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

/// `notify.get`, when core's `hello` lists both methods.
pub fn read(socket: &Path) -> Read {
    let mut conn = match Connection::open(socket) {
        Ok(conn) => conn,
        Err(err) => {
            tracing::warn!("notify settings: {err}");
            return Read::Unsupported;
        }
    };
    let served = |m: &str| conn.hello().methods.iter().any(|x| x == m);
    if !(served("notify.get") && served("notify.set")) {
        return Read::Unsupported;
    }
    match conn.call(&NotifyGet {}) {
        Ok(settings) => Read::Ready(settings),
        Err(err) => Read::Failed(message(err)),
    }
}

/// `notify.set`: a full replace; the result is what core stored.
pub fn write(socket: &Path, settings: &NotifySettings) -> Result<NotifySettings, String> {
    let mut conn = Connection::open(socket).map_err(message)?;
    conn.call(&NotifySet(settings.clone())).map_err(message)
}
