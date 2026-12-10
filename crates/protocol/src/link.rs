//! The connection lifecycle: start, startup recipe, reconnect
//! (docs/core-contract.md sections 3 and 10).

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::Duration;

use crate::client::{ClientError, Connection};
use crate::errors::ErrorCode;
use crate::events::Event;
use crate::path::desktop_dir;
use crate::spawn::{find_aval, login_env, start_core};
use crate::types::{
    AgentInfo, Agents, Focus, Ls, ModelResult, ModelSnapshot, Subscribe, TaskInfo, TaskLs,
    TerminalInfo,
};

const POLL: Duration = Duration::from_millis(50);
/// 100 polls of 50 ms: 5 s.
const POLLS: usize = 100;
const LOGIN_SHELL_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkState {
    Connecting,
    Ready,
    Reconnecting {
        retry_in: Duration,
    },
    /// Core speaks another protocol version. No retry.
    Mismatch,
    /// The socket belongs to another user. No retry.
    Unresponsive,
}

/// 1, 2, 4, 8 s, doubling up to a cap of 30 s.
#[derive(Debug, Default)]
pub struct Backoff {
    failures: u32,
}

impl Backoff {
    pub fn next_delay(&mut self) -> Duration {
        let secs = 1u64 << self.failures.min(5);
        self.failures += 1;
        Duration::from_secs(secs.min(30))
    }

    pub fn reset(&mut self) {
        self.failures = 0;
    }
}

/// What `establish` drives; tests script it, `SocketCore` is the real one.
pub trait Core {
    type Session;
    fn startup(&mut self) -> Result<Self::Session, ClientError>;
    fn socket_exists(&mut self) -> bool;
    fn start(&mut self) -> io::Result<()>;
    fn sleep(&mut self, d: Duration);
}

/// Runs the startup recipe until it succeeds or core refuses for good. A
/// socket that is absent or refuses starts core once per round, then polls
/// it every 50 ms for up to 5 s.
pub fn establish<C: Core>(
    core: &mut C,
    mut on_state: impl FnMut(&LinkState),
) -> Result<C::Session, LinkState> {
    on_state(&LinkState::Connecting);
    let mut backoff = Backoff::default();
    let mut started = false;
    loop {
        let err = match core.startup() {
            Ok(session) => {
                on_state(&LinkState::Ready);
                return Ok(session);
            }
            Err(err) => err,
        };
        let stop = match &err {
            ClientError::Core(e) if e.code == ErrorCode::Version => Some(LinkState::Mismatch),
            ClientError::Core(e) if e.code == ErrorCode::Peer => Some(LinkState::Unresponsive),
            _ => None,
        };
        if let Some(state) = stop {
            on_state(&state);
            return Err(state);
        }
        if !started && core_is_gone(&err) {
            started = true;
            // A failed spawn shows up as a socket that never appears.
            let _ = core.start();
            for _ in 0..POLLS {
                if core.socket_exists() {
                    break;
                }
                core.sleep(POLL);
            }
            continue;
        }
        started = false;
        let retry_in = backoff.next_delay();
        on_state(&LinkState::Reconnecting { retry_in });
        core.sleep(retry_in);
    }
}

fn core_is_gone(err: &ClientError) -> bool {
    matches!(err, ClientError::Io(e)
        if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused))
}

#[derive(Debug)]
pub struct Snapshot {
    pub terminals: Vec<TerminalInfo>,
    pub agents: Vec<AgentInfo>,
    /// `task.ls` per repository the desktop shows.
    pub tasks: Vec<(String, Vec<TaskInfo>)>,
}

pub struct Session {
    pub requests: Connection,
    pub snapshot: Snapshot,
    /// Core's `model` right after `subscribe`; none from a core before G1.
    pub model: Option<ModelResult>,
    /// Events queued since `subscribe`; apply them after the snapshot, in order.
    pub events: Receiver<Event>,
}

/// Steps 1 to 8 of the recipe; `usage` is sent after Ready (step 10). The subscribed connection opens first, so a
/// terminal made before `ls` answers still reaches the event stream.
pub fn startup(socket: &Path, repos: &[String], focused: bool) -> Result<Session, ClientError> {
    let events = Connection::open(socket)?.subscribe(&Subscribe {
        terminals: Vec::new(),
        replay: true,
    })?;
    let mut requests = Connection::open(socket)?;
    let terminals = requests.call(&Ls {})?;
    // After `subscribe`, so no change falls between the snapshot and the
    // stream. A core before G1 refuses the method: its `ls` tree stays.
    let model = match requests.call(&ModelSnapshot {}) {
        Ok(model) => Some(model),
        Err(ClientError::Core(_)) => None,
        Err(err) => return Err(err),
    };
    let agents = requests.call(&Agents {})?;
    let mut tasks = Vec::new();
    for cwd in repos {
        tasks.push((cwd.clone(), requests.call(&TaskLs { cwd: cwd.clone() })?));
    }
    requests.call(&Focus { focused })?;
    Ok(Session {
        requests,
        model,
        snapshot: Snapshot {
            terminals,
            agents,
            tasks,
        },
        events,
    })
}

/// Core over its real socket, started from the user's login shell.
pub struct SocketCore {
    pub socket: PathBuf,
    /// The `core.aval_path` setting.
    pub aval_path: Option<PathBuf>,
    pub repos: Vec<String>,
    pub focused: bool,
}

impl Core for SocketCore {
    type Session = Session;

    fn startup(&mut self) -> Result<Session, ClientError> {
        startup(&self.socket, &self.repos, self.focused)
    }

    fn socket_exists(&mut self) -> bool {
        self.socket.exists()
    }

    fn start(&mut self) -> io::Result<()> {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into());
        let env: HashMap<String, String> = login_env(Path::new(&shell), LOGIN_SHELL_TIMEOUT)
            .unwrap_or_else(|| std::env::vars().collect());
        let path = env.get("PATH").map_or("", String::as_str);
        let aval = find_aval(self.aval_path.as_deref(), path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no aval on the login PATH"))?;
        let dir = desktop_dir(|k| env.get(k).cloned())
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no HOME"))?;
        start_core(&aval, &env, &dir.join("core.log"))
    }

    fn sleep(&mut self, d: Duration) {
        thread::sleep(d);
    }
}
