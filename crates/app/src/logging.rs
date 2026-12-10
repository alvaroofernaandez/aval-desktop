//! The app's log (docs/build.md, Logs): `desktop.log` beside `core.log`, the
//! previous run kept as `desktop.log.1`. Never log PTY bytes, form answers or
//! secrets.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use aval_desktop_protocol::path::desktop_dir;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::LevelFilter;

pub fn log_path(var: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    Some(desktop_dir(var)?.join("desktop.log"))
}

/// Renames the previous log to `desktop.log.1`, replacing an older one.
pub fn rotate(log: &Path) -> io::Result<()> {
    match fs::rename(log, log.with_extension("log.1")) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// `AVAL_DESKTOP_LOG` in EnvFilter syntax, default `info`. A bad value falls
/// back to `info` and returns the warning to log once logging is up.
pub fn filter(value: Option<&str>) -> (EnvFilter, Option<String>) {
    let info = || {
        EnvFilter::builder()
            .with_default_directive(LevelFilter::INFO.into())
            .parse_lossy("")
    };
    match value {
        None => (info(), None),
        Some(v) => match EnvFilter::builder().parse(v) {
            Ok(f) => (f, None),
            Err(e) => (
                info(),
                Some(format!(
                    "AVAL_DESKTOP_LOG={v:?} is not valid ({e}); using info"
                )),
            ),
        },
    }
}

/// Starts logging to `desktop.log`. Without a writable log the app runs
/// without one rather than failing to open.
pub fn init() {
    let var = |k: &str| std::env::var(k).ok();
    let Some(path) = log_path(var) else { return };
    let file = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| rotate(&path))
        .and_then(|()| File::create(&path));
    let Ok(file) = file else { return };
    let (filter, warning) = filter(var("AVAL_DESKTOP_LOG").as_deref());
    let started = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer(Mutex::new(file))
        .try_init();
    if let (Ok(()), Some(warning)) = (started, warning) {
        tracing::warn!("{warning}");
    }
}
