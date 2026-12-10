//! `review.watch` against a real `aval ctl serve` (aval#412, G7). Skips, with a
//! message, when no `aval` is found (`AVAL_BIN`, else `PATH`) or when it lacks
//! `review.watch`.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::errors::ErrorCode;
use aval_desktop_protocol::events::Event;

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
    while !core.socket.exists() {
        assert!(Instant::now() < until, "core did not listen in 10 s");
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(core)
}

fn repository(dir: &Path) {
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["config", "user.email", "t@example.com"]);
    git(&["config", "user.name", "t"]);
    std::fs::write(dir.join("a.txt"), "one\n").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "first"]);
}

#[test]
fn a_watch_hears_an_edit_and_stops_on_unwatch() {
    let Some(core) = core() else { return };
    let repo = tempfile::tempdir().unwrap();
    repository(repo.path());
    let cwd = repo.path().to_string_lossy().into_owned();
    let mut watch = match Connection::open(&core.socket).unwrap().watch(&cwd) {
        Ok(watch) => watch,
        Err(ClientError::Core(e)) if e.code == ErrorCode::BadRequest => {
            eprintln!("skipped: this aval has no review.watch (needs aval after #412)");
            return;
        }
        Err(other) => panic!("{other:?}"),
    };
    std::fs::write(repo.path().join("a.txt"), "two\n").unwrap();
    let event = watch
        .events
        .recv_timeout(Duration::from_secs(5))
        .expect("diff.changed within 5 s");
    // The root is the path as Git prints it, which can differ from `cwd`.
    let want = repo
        .path()
        .canonicalize()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(event, Event::DiffChanged { root: want });
    watch.unwatch(&cwd).unwrap();
}
