//! `resize` and `run` with a size against a real `aval ctl serve` (aval#410).
//! Core's conformance suite has no method cases, so these live here. They
//! skip, with a message, when no `aval` is found (`AVAL_BIN`, else `PATH`) or
//! when it lacks `resize`: CI installs aval v0.6.0, which does.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::types::{CellSize, Resize, Run, Wait};

struct Core {
    child: Child,
    socket: PathBuf,
    _dir: tempfile::TempDir,
}

impl Drop for Core {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn aval() -> Option<PathBuf> {
    if let Some(bin) = std::env::var_os("AVAL_BIN").filter(|b| !b.is_empty()) {
        return Some(bin.into());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join("aval"))
        .find(|p| p.is_file())
}

/// An isolated core, or `None` (with the reason printed) when the test cannot run.
fn core() -> Option<Core> {
    let Some(bin) = aval() else {
        eprintln!("skipped: no aval binary (set AVAL_BIN or put aval on PATH)");
        return None;
    };
    let dir = tempfile::tempdir().unwrap();
    let socket = dir.path().join("core.sock");
    let child = Command::new(bin)
        .args(["ctl", "--socket"])
        .arg(&socket)
        .arg("serve")
        .env("HOME", dir.path())
        .env("XDG_STATE_HOME", dir.path())
        .env_remove("XDG_RUNTIME_DIR")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let core = Core {
        child,
        socket,
        _dir: dir,
    };
    let until = Instant::now() + Duration::from_secs(10);
    // The socket file can exist before core listens on it: wait for a connection.
    let mut conn = loop {
        if let Ok(conn) = Connection::open(&core.socket) {
            break conn;
        }
        assert!(Instant::now() < until, "core did not listen in 10 s");
        std::thread::sleep(Duration::from_millis(20));
    };
    let probe = Resize {
        id: "none".into(),
        size: CellSize::new(80, 24).unwrap(),
    };
    // A core without `resize` says `bad_request`; one with it, `not_found`.
    match conn.call(&probe) {
        Err(ClientError::Core(e)) if e.code == ErrorCode::BadRequest => {
            eprintln!("skipped: this aval has no resize (needs aval after #410)");
            None
        }
        _ => Some(core),
    }
}

fn connect(socket: &Path) -> Connection {
    Connection::open(socket).unwrap()
}

fn code(err: ClientError) -> ErrorCode {
    match err {
        ClientError::Core(e) => e.code,
        other => panic!("not a core error: {other:?}"),
    }
}

fn run(conn: &mut Connection, script: &str, size: Option<CellSize>) -> String {
    let run = Run {
        command: vec!["sh".into(), "-c".into(), script.into()],
        cwd: "/".into(),
        size,
        ..Run::default()
    };
    conn.call(&run).unwrap().id
}

fn printed(socket: &Path, id: &str) -> String {
    // `wait` holds its connection, so it gets its own.
    let done = connect(socket)
        .call(&Wait {
            id: id.into(),
            timeout_ms: Some(10_000),
        })
        .unwrap();
    String::from_utf8_lossy(&done.tail).replace("\r\n", "\n")
}

#[test]
fn a_terminal_starts_at_the_size_run_asked() {
    let Some(core) = core() else { return };
    let mut conn = connect(&core.socket);
    let id = run(&mut conn, "stty size", CellSize::new(100, 30));
    assert_eq!(printed(&core.socket, &id).trim(), "30 100");
}

#[test]
fn resize_reaches_the_program() {
    let Some(core) = core() else { return };
    let mut conn = connect(&core.socket);
    let id = run(&mut conn, "sleep 1; stty size", CellSize::new(100, 30));
    conn.call(&Resize {
        id: id.clone(),
        size: CellSize::new(90, 25).unwrap(),
    })
    .unwrap();
    assert_eq!(printed(&core.socket, &id).trim(), "25 90");
}

#[test]
fn resize_errors_are_not_found_and_not_running() {
    let Some(core) = core() else { return };
    let mut conn = connect(&core.socket);
    let size = CellSize::new(80, 24).unwrap();
    let unknown = Resize {
        id: "t99".into(),
        size,
    };
    assert_eq!(code(conn.call(&unknown).unwrap_err()), ErrorCode::NotFound);
    let id = run(&mut conn, "true", None);
    printed(&core.socket, &id);
    let exited = Resize { id, size };
    assert_eq!(code(conn.call(&exited).unwrap_err()), ErrorCode::NotRunning);
}

#[test]
fn ui_ls_lists_a_panel_shown_before_the_client_asked() {
    use aval_desktop_protocol::types::{UiLs, UiShow};
    let Some(core) = core() else { return };
    let mut conn = connect(&core.socket);
    let show = UiShow {
        id: None,
        kind: "confirm".into(),
        payload: serde_json::json!({"q": "ok?"}),
    };
    let shown = conn.call(&show).unwrap();
    let panels = match conn.call(&UiLs {}) {
        Err(ClientError::Core(e)) if e.code == ErrorCode::BadRequest => {
            eprintln!("skipped: this aval has no ui.ls (needs aval after #427)");
            return;
        }
        other => other.unwrap(),
    };
    assert_eq!(panels.len(), 1);
    assert_eq!(panels[0].id, shown.id);
    assert_eq!(panels[0].rev, shown.rev);
    assert_eq!(panels[0].kind, "confirm");
    assert!(!panels[0].answered);
}
