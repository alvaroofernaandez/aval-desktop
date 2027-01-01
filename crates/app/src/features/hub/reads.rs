//! What Resumen reads. Core answers the version build (`hello`) and the doctor
//! (`doctor.run`) over the socket, `aval version` is read as onboarding reads it, and
//! the update check is the one CLI read left. Each read is an injected function so tests
//! never touch a socket or spawn anything.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use aval_desktop_core::hub::{Check, HookCounts, Load, Status, serves};
use aval_desktop_core::hub_guard::{Last, Layer, Level, Policy, Row, Verdict};
use aval_desktop_core::hub_relay::{self as model, Relay};
use aval_desktop_core::hub_run::Env;
use aval_desktop_core::hub_secrets::{Entry, Secrets, State, Target};
use aval_desktop_core::onboarding::{Version, parse_semver, version_check};
use aval_desktop_protocol::aval_version;
use aval_desktop_protocol::client::ClientError;
use aval_desktop_protocol::client::Connection;
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::spawn::find_aval;
use aval_desktop_protocol::types::{
    DoctorRun, GuardLevels, GuardWhy, HooksLs, RelayLog, RelayNoteSet, RelayStatus, SecretsLs,
    TaskRm, UpdateCheck, running_terminals,
};

type Read<T> = Arc<dyn Fn() -> Result<T, String> + Send + Sync>;

/// Why `task.rm` refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskRmError {
    /// The copy has changes nobody saved.
    Dirty,
    /// These terminals of the copy are still running; never empty.
    HasChildren(Vec<String>),
    Other(String),
}

/// `task.rm` of a copy by name: whether its branch was kept.
pub type TaskRmRead = Arc<dyn Fn(&str) -> Result<bool, TaskRmError> + Send + Sync>;

/// `guard.why` of a command.
pub type ProbeRead = Arc<dyn Fn(&str) -> Result<Option<Verdict>, String> + Send + Sync>;

/// The reads of Resumen.
///
#[derive(Clone)]
pub struct Reads {
    /// The installed `aval` and the build core says in `hello`.
    pub version: Read<Installed>,
    pub doctor: Read<Vec<Check>>,
    /// Core's `update.check`; a read that fails only hides what it adds to the card.
    pub update: Arc<dyn Fn() -> Update + Send + Sync>,
    /// None when core does not serve `hooks.ls`.
    pub hooks: Read<Option<HookCounts>>,
    /// When core started (RFC 3339); none for a core that does not say.
    pub started: Read<Option<String>>,
    /// Core's `relay.status` and `relay.log`; none when core does not serve `relay.status`.
    pub relay: Read<Option<Relay>>,
    /// Core's `relay.note.set`: switches the handoff note on or off.
    pub relay_note: Arc<dyn Fn(bool) -> Result<(), String> + Send + Sync>,
    /// Core's `guard.levels`; none when core does not serve it.
    pub guard: Read<Option<Policy>>,
    /// Core's `guard.why` for a command, which it never runs; none when core lacks it.
    pub probe: ProbeRead,
    /// Core's `secrets.ls`: names and states, never a value; none when core lacks it.
    pub secrets: Read<Option<Secrets>>,
    /// Core's `task.rm` of a copy by name: whether its branch was kept.
    pub task_rm: TaskRmRead,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Update {
    /// The read failed.
    Hidden,
    /// Core does not serve `update.check`.
    NeedsNewerCore,
    Known {
        /// The newer version, when there is one.
        latest: Option<String>,
        channel: String,
        /// RFC 3339 time of core's last check; none before the first.
        checked: Option<String>,
    },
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
    pub update: Update,
}

/// `aval` from `PATH` and the usual install folders, since an app started from the
/// Dock has a short `PATH`.
pub fn aval_path() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").unwrap_or_default();
    let path = std::env::var("PATH").unwrap_or_default();
    let path = format!("{path}:{home}/.local/bin:/opt/homebrew/bin:/usr/local/bin");
    find_aval(None, &path).ok_or_else(|| "aval not found".to_string())
}

/// The real reads: core at `socket`, `aval` from `PATH` (and the usual install folders,
/// since an app started from the Dock has a short one). `cwd` is the folder of the
/// active workspace, for the project hooks.
pub fn real(socket: Option<PathBuf>, cwd: Option<String>) -> Reads {
    let aval = Arc::new(aval_path);
    let env: HashMap<String, String> = std::env::vars().collect();
    let socket = Arc::new(socket);
    let open = {
        let socket = socket.clone();
        Arc::new(move || {
            let sock = socket.as_deref().ok_or("no-socket")?;
            Connection::open(sock).map_err(|e| e.to_string())
        })
    };
    let (a, e, s) = (aval, env, socket);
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
    let o = open.clone();
    let doctor = Arc::new(move || {
        let checks = o()?.call(&DoctorRun {}).map_err(|e| e.to_string())?;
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
    let o = open.clone();
    let update = Arc::new(move || {
        let mut conn = match o() {
            Ok(conn) => conn,
            Err(err) => {
                tracing::warn!("hub: update not read: {err}");
                return Update::Hidden;
            }
        };
        if !serves(&conn.hello().methods, "update.check") {
            return Update::NeedsNewerCore;
        }
        match conn.call(&UpdateCheck {}) {
            Ok(info) => Update::Known {
                latest: info.latest,
                channel: info.channel,
                checked: info.checked,
            },
            Err(err) => {
                tracing::warn!("hub: update not read: {err}");
                Update::Hidden
            }
        }
    });
    let (o, relay_cwd) = (open.clone(), cwd.clone());
    let relay = Arc::new(move || {
        let mut conn = o()?;
        if !serves(&conn.hello().methods, "relay.status") {
            return Ok(None);
        }
        let st = conn
            .call(&RelayStatus {
                cwd: relay_cwd.clone(),
            })
            .map_err(|e| e.to_string())?;
        // The history is an extra: a core without `relay.log` (or one that fails) hides it.
        let rows = match serves(&conn.hello().methods, "relay.log") {
            true => conn.call(&RelayLog {
                cwd: relay_cwd.clone(),
            }),
            false => Ok(Vec::new()),
        };
        let log = rows.unwrap_or_else(|err| {
            tracing::warn!("hub: relay history not read: {err}");
            Vec::new()
        });
        // The switch needs both halves: a core that reads the note but cannot set it is as old.
        let note = serves(&conn.hello().methods, "relay.note.set")
            .then(|| st.note.as_deref().map(|n| n == "on"))
            .flatten();
        Ok(Some(Relay {
            status: model::Status {
                note,
                enabled: st.enabled,
                window: st.window,
                runtime: st.runtime,
                tier: st.tier,
                source: st.source,
                err_pct: st.err_pct,
                repo: st.repo,
                paused: st.paused,
                relays: st.relays,
                last: st.last.map(|l| model::Last {
                    at: l.at,
                    trigger: l.trigger,
                    action: l.action,
                    tokens_before: l.tokens_before,
                    tokens_after: l.tokens_after,
                }),
            },
            log: log
                .into_iter()
                .map(|r| model::Entry {
                    at: r.at,
                    trigger: r.trigger,
                    action: r.action,
                    tokens_before: r.tokens_before,
                    tokens_after: r.tokens_after,
                    relay_ms: r.relay_ms,
                    quality: r.quality.map(|q| (q.rereads, q.repeats)),
                })
                .collect(),
        }))
    });
    let o = open.clone();
    let relay_note = Arc::new(move |on: bool| {
        o()?.call(&RelayNoteSet { on })
            .map(|_| ())
            .map_err(|e| e.to_string())
    });
    let (o, guard_cwd) = (open.clone(), cwd.clone());
    let guard = Arc::new(move || {
        let mut conn = o()?;
        if !serves(&conn.hello().methods, "guard.levels") {
            return Ok(None);
        }
        let got = conn
            .call(&GuardLevels {
                cwd: guard_cwd.clone(),
            })
            .map_err(|e| e.to_string())?;
        // A rule or level this client does not know is left out, never guessed.
        let rows = got.rules.iter().filter_map(|r| {
            Some(Row {
                id: r.rule.clone(),
                level: Level::parse(&r.level)?,
                layer: Layer::parse(&r.layer)?,
            })
        });
        let mut policy = Policy::new(rows.collect());
        policy.preset = got.preset;
        policy.protected = got.protected.into_iter().map(|p| p.glob).collect();
        policy.allowed = got.allowed;
        policy.last = got.last.map(|l| Last {
            time: l.time,
            command: l.command,
            rule: l.rule,
        });
        Ok(Some(policy))
    });
    let (o, probe_cwd) = (open.clone(), cwd.clone());
    let probe = Arc::new(move |command: &str| {
        let mut conn = o()?;
        if !serves(&conn.hello().methods, "guard.why") {
            return Ok(None);
        }
        let got = conn
            .call(&GuardWhy {
                cwd: probe_cwd.clone(),
                command: command.into(),
            })
            .map_err(|e| e.to_string())?;
        let level = Level::parse(&got.decision)
            .ok_or_else(|| format!("unknown guard decision {}", got.decision))?;
        Ok(Some(Verdict {
            level,
            rule: got.rule,
            allowed: got.allowed,
        }))
    });
    let (o, secrets_cwd) = (open.clone(), cwd.clone());
    let secrets = Arc::new(move || {
        let mut conn = o()?;
        if !serves(&conn.hello().methods, "secrets.ls") {
            return Ok(None);
        }
        let got = conn
            .call(&SecretsLs {
                cwd: secrets_cwd.clone(),
            })
            .map_err(|e| e.to_string())?;
        // A state this client does not know is left out, never guessed.
        let entries = got.entries.into_iter().filter_map(|e| {
            Some(Entry {
                name: e.name,
                state: State::parse(&e.state)?,
                reason: e.reason,
                env: match e.env.as_deref() {
                    Some("dev") => Some(Env::Dev),
                    Some("prod") => Some(Env::Prod),
                    _ => None,
                },
                last_used: e.last_used,
            })
        });
        let mut secrets = Secrets::new(got.names, entries.collect());
        secrets.dokploy = got.dokploy.map(|d| Target {
            url: d.url,
            app: d.app,
            pushed: d.pushed,
        });
        Ok(Some(secrets))
    });
    let (o, rm_cwd) = (open.clone(), cwd.clone());
    let task_rm = Arc::new(move |name: &str| {
        let other = |e: &dyn std::fmt::Display| TaskRmError::Other(e.to_string());
        let mut conn = o().map_err(TaskRmError::Other)?;
        let call = TaskRm {
            cwd: rm_cwd.clone().unwrap_or_default(),
            name: name.to_string(),
        };
        match conn.call(&call) {
            Ok(done) => Ok(done.branch_kept),
            Err(ClientError::Core(e)) if e.code == ErrorCode::Dirty => Err(TaskRmError::Dirty),
            Err(ClientError::Core(e)) if !running_terminals(&e).is_empty() => {
                Err(TaskRmError::HasChildren(running_terminals(&e)))
            }
            Err(e) => Err(other(&e)),
        }
    });
    let o = open.clone();
    let hooks = Arc::new(move || {
        let mut conn = o()?;
        if !serves(&conn.hello().methods, "hooks.ls") {
            return Ok(None);
        }
        let rows = conn
            .call(&HooksLs { cwd: cwd.clone() })
            .map_err(|e| e.to_string())?;
        Ok(Some(HookCounts::from_sources(
            rows.iter().map(|h| h.source.as_str()),
        )))
    });
    let started = Arc::new(move || Ok(open()?.hello().started.clone()));
    Reads {
        version,
        doctor,
        update,
        hooks,
        started,
        relay,
        relay_note,
        guard,
        probe,
        secrets,
        task_rm,
    }
}

/// The Versión card. A failed update check only hides the banner.
pub fn version(reads: &Reads) -> Load<VersionCard> {
    match (reads.version)() {
        Ok(Installed { version, build }) => Load::Ready(VersionCard {
            version,
            build,
            update: (reads.update)(),
        }),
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

/// The Hooks card.
pub fn hooks(reads: &Reads) -> Load<HookCounts> {
    match (reads.hooks)() {
        Ok(Some(counts)) => Load::Ready(counts),
        Ok(None) => Load::Unsupported,
        Err(err) => {
            tracing::warn!("hub: hooks not read: {err}");
            Load::Failed(err)
        }
    }
}

/// The Relay page.
pub fn relay(reads: &Reads) -> Load<Relay> {
    match (reads.relay)() {
        Ok(Some(relay)) => Load::Ready(relay),
        Ok(None) => Load::Unsupported,
        Err(err) => {
            tracing::warn!("hub: relay not read: {err}");
            Load::Failed(err)
        }
    }
}

/// The Guard page.
pub fn guard(reads: &Reads) -> Load<Policy> {
    match (reads.guard)() {
        Ok(Some(policy)) => Load::Ready(policy),
        Ok(None) => Load::Unsupported,
        Err(err) => {
            tracing::warn!("hub: guard not read: {err}");
            Load::Failed(err)
        }
    }
}

/// What guard would do with `command`.
pub fn probe(reads: &Reads, command: &str) -> Load<Verdict> {
    match (reads.probe)(command) {
        Ok(Some(verdict)) => Load::Ready(verdict),
        Ok(None) => Load::Unsupported,
        Err(err) => {
            tracing::warn!("hub: guard not asked about a command: {err}");
            Load::Failed(err)
        }
    }
}

/// The Secretos page.
pub fn secrets(reads: &Reads) -> Load<Secrets> {
    match (reads.secrets)() {
        Ok(Some(list)) => Load::Ready(list),
        Ok(None) => Load::Unsupported,
        Err(err) => {
            tracing::warn!("hub: secrets not read: {err}");
            Load::Failed(err)
        }
    }
}

/// The Conexión card: when core started.
pub fn conn(reads: &Reads) -> Load<Option<String>> {
    match (reads.started)() {
        Ok(started) => Load::Ready(started),
        Err(err) => {
            tracing::warn!("hub: core start not read: {err}");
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
            update: Arc::new(|| Update::Hidden),
            hooks: Arc::new(move || Err(why.into())),
            started: Arc::new(move || Err(why.into())),
            relay: Arc::new(move || Err(why.into())),
            relay_note: Arc::new(move |_| Err(why.into())),
            guard: Arc::new(move || Err(why.into())),
            probe: Arc::new(move |_| Err(why.into())),
            secrets: Arc::new(move || Err(why.into())),
            task_rm: Arc::new(|_| Err(TaskRmError::Dirty)),
        }
    }

    #[test]
    fn a_failed_read_carries_its_message() {
        let reads = failing("no-aval-repo");
        assert_eq!(doctor(&reads), Load::Failed("no-aval-repo".into()));
        assert_eq!(version(&reads), Load::Failed("no-aval-repo".into()));
        assert_eq!(hooks(&reads), Load::Failed("no-aval-repo".into()));
        assert_eq!(conn(&reads), Load::Failed("no-aval-repo".into()));
        assert_eq!(relay(&reads), Load::Failed("no-aval-repo".into()));
        assert_eq!(guard(&reads), Load::Failed("no-aval-repo".into()));
    }
}
