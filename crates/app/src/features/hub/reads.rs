//! What Resumen reads. Core answers the version build (`hello`) and the doctor
//! (`doctor.run`) over the socket, `aval version` is read as onboarding reads it, and
//! the update check is the one CLI read left. Each read is an injected function so tests
//! never touch a socket or spawn anything.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use aval_desktop_core::hub::{Check, Load, Status, parse_update};
use aval_desktop_core::onboarding::{Version, parse_semver, version_check};
use aval_desktop_protocol::aval_version;
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::spawn::find_aval;
use aval_desktop_protocol::types::DoctorRun;

type Read<T> = Arc<dyn Fn() -> Result<T, String> + Send + Sync>;

/// The three reads of Resumen.
#[derive(Clone)]
pub struct Reads {
    /// The installed `aval` and the build core says in `hello`.
    pub version: Read<Installed>,
    pub doctor: Read<Vec<Check>>,
    /// The newer version `aval update --check` finds, if any.
    pub update: Arc<dyn Fn() -> Option<String> + Send + Sync>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// `0.4.2`, or `dev` for a build from source.
    pub version: String,
    pub build: Option<String>,
}

/// The data of the Versión card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VersionCard {
    pub version: String,
    pub build: Option<String>,
    pub update: Option<String>,
    /// Local `HH:MM` of this read.
    pub checked: String,
}

/// The real reads: core at `socket`, `aval` from `PATH` (and the usual install folders,
/// since an app started from the Dock has a short one).
pub fn real(socket: Option<PathBuf>) -> Reads {
    let aval = Arc::new(|| -> Result<PathBuf, String> {
        let home = std::env::var("HOME").unwrap_or_default();
        let path = std::env::var("PATH").unwrap_or_default();
        let path = format!("{path}:{home}/.local/bin:/opt/homebrew/bin:/usr/local/bin");
        find_aval(None, &path).ok_or_else(|| "aval not found".to_string())
    });
    let env: HashMap<String, String> = std::env::vars().collect();
    let socket = Arc::new(socket);
    let (a, e, s) = (aval.clone(), env.clone(), socket.clone());
    let version = Arc::new(move || {
        let read = aval_version::read(&a()?, &e).map_err(|err| err.to_string())?;
        let version = match version_check(&read.text) {
            Version::Dev => "dev".to_string(),
            _ => {
                let v = parse_semver(&read.text).ok_or("unreadable")?;
                format!("{}.{}.{}", v.major, v.minor, v.patch)
            }
        };
        // An older core says no build; one that is down only costs the build line.
        let build = s
            .as_deref()
            .and_then(|sock| Connection::open(sock).ok())
            .and_then(|conn| conn.hello().build.clone());
        Ok(Installed { version, build })
    });
    let doctor = Arc::new(move || {
        let sock = socket.as_deref().ok_or("no-socket")?;
        let mut conn = Connection::open(sock).map_err(|e| e.to_string())?;
        let checks = conn.call(&DoctorRun {}).map_err(|e| e.to_string())?;
        Ok(checks
            .into_iter()
            .map(|c| Check {
                id: c.id,
                status: Status::parse(&c.status),
                message: c.message,
                fixable: c.fixable,
            })
            .collect())
    });
    let update = Arc::new(move || {
        let text = aval_version::update_check(&aval().ok()?, &env).ok()?;
        parse_update(&text)
    });
    Reads {
        version,
        doctor,
        update,
    }
}

/// The Versión card. A failed update check only hides the banner.
pub fn version(reads: &Reads) -> Load<VersionCard> {
    match (reads.version)() {
        Ok(Installed { version, build }) => {
            let minutes = crate::features::water::local_minutes();
            Load::Ready(VersionCard {
                version,
                build,
                update: (reads.update)(),
                checked: format!("{:02}:{:02}", minutes / 60, minutes % 60),
            })
        }
        Err(err) => {
            tracing::warn!("hub: version not read: {err}");
            Load::Failed(err)
        }
    }
}

/// The Doctor card.
pub fn doctor(reads: &Reads) -> Load<Vec<Check>> {
    match (reads.doctor)() {
        Ok(checks) => Load::Ready(checks),
        Err(err) => {
            tracing::warn!("hub: doctor not read: {err}");
            Load::Failed(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failing(why: &'static str) -> Reads {
        Reads {
            version: Arc::new(move || Err(why.into())),
            doctor: Arc::new(move || Err(why.into())),
            update: Arc::new(|| None),
        }
    }

    #[test]
    fn a_failed_read_carries_its_message() {
        let reads = failing("no-aval-repo");
        assert_eq!(doctor(&reads), Load::Failed("no-aval-repo".into()));
        assert_eq!(version(&reads), Load::Failed("no-aval-repo".into()));
    }
}
