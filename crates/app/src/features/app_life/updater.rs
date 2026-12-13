//! The update flow off the UI thread: check, download, remember (#37).
//! Each call starts a thread and hands back the events it will send, which
//! the view feeds to the update machine. The default `Updater` is off: no
//! thread, no request, so tests and `cargo run` never reach the network.

use std::path::{Path, PathBuf};
use std::thread;

use aval_desktop_core::update::{Event, Failure, bundle_root, check_due};
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use super::download::{self, Target};
use super::feed::{self, Feed};
use crate::features::settings::store::{load_state, save_state};

#[derive(Default)]
pub struct Updater {
    live: Option<Live>,
}

struct Live {
    feed: Feed,
    state: Option<PathBuf>,
    exe: Option<PathBuf>,
    check_signature: bool,
}

impl Updater {
    pub fn off() -> Self {
        Updater::default()
    }

    /// The real feed: this repository's GitHub releases, state in `state`,
    /// the running binary found at install time, the signature checked.
    pub fn live(state: Option<PathBuf>) -> Self {
        Updater::new(Feed::github(), state, None, true)
    }

    /// `exe` is the binary to replace; `None` means the running one.
    pub fn new(
        feed: Feed,
        state: Option<PathBuf>,
        exe: Option<PathBuf>,
        check_signature: bool,
    ) -> Self {
        Updater {
            live: Some(Live {
                feed,
                state,
                exe,
                check_signature,
            }),
        }
    }

    /// The version the user chose to skip, from `state.json`.
    pub fn skipped(&self) -> Option<String> {
        let live = self.live.as_ref()?;
        load_state(live.state.as_deref()?).skipped_version
    }

    /// Writes the skipped version, keeping the rest of `state.json`.
    pub fn remember_skip(&self, version: &str) {
        self.edit_state(|state| state.skipped_version = Some(version.to_string()));
    }

    fn edit_state(&self, change: impl FnOnce(&mut aval_desktop_core::settings::State)) {
        let Some(path) = self.live.as_ref().and_then(|l| l.state.as_deref()) else {
            return;
        };
        edit_state(path, change);
    }

    /// Looks for a newer version. A check inside the cache window, unless
    /// `force`, answers from the last result without a request.
    pub fn check(&self, force: bool, now: u64) -> Option<UnboundedReceiver<Event>> {
        let live = self.live.as_ref()?;
        let (tx, rx) = unbounded();
        let cached = live.state.as_deref().map(load_state).filter(|state| {
            !force && state.latest_version.is_some() && !check_due(now, state.last_check)
        });
        if let Some(state) = cached {
            let latest = state.latest_version.unwrap_or_default();
            let _ = tx.unbounded_send(Event::Checked(Ok(latest)));
            return Some(rx);
        }
        let (feed, state) = (live.feed.clone(), live.state.clone());
        thread::spawn(move || {
            let found = feed::fetch(&feed);
            match &found {
                Ok(latest) => {
                    if let Some(path) = &state {
                        edit_state(path, |s| {
                            s.last_check = Some(now);
                            s.latest_version = Some(latest.version.clone());
                        });
                    }
                }
                Err(why) => tracing::info!(?why, "update check failed"),
            }
            let _ = tx.unbounded_send(Event::Checked(found.map(|l| l.version)));
        });
        Some(rx)
    }

    /// Downloads `version`, checks it and replaces the running bundle.
    pub fn download(&self, version: &str) -> Option<UnboundedReceiver<Event>> {
        let live = self.live.as_ref()?;
        let (tx, rx) = unbounded();
        let (feed, check_signature) = (live.feed.clone(), live.check_signature);
        let exe = live.exe.clone().or_else(|| std::env::current_exe().ok());
        let version = version.to_string();
        thread::spawn(move || install(&feed, &version, exe.as_deref(), check_signature, &tx));
        Some(rx)
    }
}

fn edit_state(path: &Path, change: impl FnOnce(&mut aval_desktop_core::settings::State)) {
    let mut state = load_state(path);
    change(&mut state);
    if let Err(error) = save_state(path, &state) {
        tracing::warn!(%error, "could not save state.json");
    }
}

fn install(
    feed: &Feed,
    version: &str,
    exe: Option<&Path>,
    check_signature: bool,
    tx: &UnboundedSender<Event>,
) {
    let fail = |why: Failure| {
        tracing::info!(?why, "update failed");
        let _ = tx.unbounded_send(Event::Failed(why));
    };
    let Some(exe) = exe else {
        return fail(Failure::CannotReplace);
    };
    let bundle = match bundle_root(&exe.to_string_lossy()) {
        Ok(root) => PathBuf::from(root),
        Err(why) => return fail(why),
    };
    // The size only paces the progress; the check says how big the archive is.
    let latest = match feed::fetch(feed) {
        Ok(latest) if latest.version == version => latest,
        Ok(_) => return fail(Failure::Check("version changed".into())),
        Err(why) => return fail(why),
    };
    let target = Target {
        bundle,
        check_signature,
    };
    download::run(feed, &latest, &target, |event| {
        let _ = tx.unbounded_send(event);
    });
}

/// Seconds since the Unix epoch; 0 when the clock is before it.
pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
