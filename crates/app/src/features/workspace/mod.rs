//! Core's workspace in the app: the link that keeps the tree (#4).

pub mod commands;

pub mod convert;

pub mod frame;

pub mod link;

pub mod panes;

pub mod sidebar;

pub mod titlebar;

pub mod window;

use std::path::PathBuf;

use aval_desktop_core::settings::{Notifications, Settings, Theme};
use aval_desktop_protocol::link::SocketCore;
use aval_desktop_protocol::path::socket_path;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};

use crate::features::settings::store::{Store, config_path, state_path};

/// What the window needs from the settings and the link.
pub struct Started {
    pub updates: UnboundedReceiver<link::Update>,
    pub theme: Theme,
    /// The `motion.*` settings.
    pub motion: aval_desktop_core::settings::Motion,
    /// Core's socket and the terminal font size; none without a socket path.
    pub core: Option<(PathBuf, u8)>,
    /// Where the inbox is kept, and the notification settings.
    pub state: Option<PathBuf>,
    pub notifications: Notifications,
    /// The `water.*` settings (#26).
    pub water: aval_desktop_core::settings::Water,
    /// The first-run welcome, when `onboarding.seen` is false (#24).
    pub welcome: Option<frame::onboarding::Config>,
}

/// Starts the link on its own thread and returns what it tells the window, and
/// the theme the settings pin. Without a socket path the window stays connecting.
pub fn start() -> Started {
    let (tx, rx) = unbounded();
    let var = |k: &str| std::env::var(k).ok();
    let settings = config_path(var)
        .and_then(|path| Store::open(&path).ok())
        .map(|store| store.settings().clone());
    if let Some(s) = &settings {
        crate::theme::palettes::set_active(s.appearance.colors);
        crate::i18n::apply(s, crate::i18n::os_locale().as_deref());
    }
    let theme = settings
        .as_ref()
        .map_or_else(Theme::default, |s| s.appearance.theme);
    let motion = settings
        .as_ref()
        .map_or_else(Default::default, |s| s.motion.clone());
    let state = state_path(var);
    let notifications = settings.as_ref().map_or_else(
        || Settings::default().notifications,
        |s| s.notifications.clone(),
    );
    let water = settings
        .as_ref()
        .map_or_else(Default::default, |s| s.water.clone());
    let welcome_for = |socket: &std::path::Path| {
        let settings = settings.as_ref()?;
        let home = var("HOME").map(PathBuf::from)?;
        let file = config_path(var)?;
        aval_desktop_core::onboarding::first_run(settings).then(|| frame::onboarding::Config {
            settings: file,
            socket: socket.to_path_buf(),
            home,
            aval_path: Some(settings.core.aval_path.clone())
                .filter(|p| !p.is_empty())
                .map(PathBuf::from),
            keys: settings.keys.style,
            env: None,
        })
    };
    let Some(socket) = socket_path(var) else {
        tracing::warn!("no socket path: no XDG_RUNTIME_DIR, XDG_STATE_HOME or HOME");
        return Started {
            updates: rx,
            theme,
            motion,
            core: None,
            state,
            notifications,
            water,
            welcome: None,
        };
    };
    let welcome = welcome_for(&socket);
    let font_size = settings
        .as_ref()
        .map_or_else(
            || Settings::default().terminal.font_size,
            |s| s.terminal.font_size,
        )
        .get();
    let aval_path = settings
        .map(|s| s.core.aval_path)
        .filter(|path| !path.is_empty())
        .map(PathBuf::from);
    let core = SocketCore {
        socket: socket.clone(),
        aval_path,
        repos: Vec::new(),
        focused: true,
    };
    std::thread::spawn(move || {
        link::run(core, |update| {
            link::log(&update);
            // The window closed: nobody listens, the thread ends with the app.
            let _ = tx.unbounded_send(update);
        })
    });
    Started {
        updates: rx,
        theme,
        motion,
        core: Some((socket, font_size)),
        state,
        notifications,
        water,
        welcome,
    }
}
