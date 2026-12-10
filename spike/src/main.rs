mod bench;
mod client;
mod keys;
mod screen;
mod view;

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use futures::StreamExt;
use futures::channel::mpsc as fmpsc;
use gpui::{App, AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use serde_json::json;

use client::{Conn, Error};
use screen::{Screen, Size};
use view::{Shared, TerminalView};

fn main() {
    let socket = client::default_socket_path();
    if let Err(e) = ensure_core(&socket) {
        eprintln!(
            "spike: aval core is not reachable at {}: {e:?}",
            socket.display()
        );
        std::process::exit(1);
    }
    if std::env::args().nth(1).as_deref() == Some("bench") {
        bench::run(socket);
        return;
    }
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let term = match open_terminal(&socket, vec![shell, "-l".into()]) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("spike: run failed: {e:?}");
            std::process::exit(1);
        }
    };
    run_window(socket, term);
}

/// Connect, or start core as docs/core-contract.md section 3 says, then poll for 5 s.
fn ensure_core(socket: &Path) -> Result<(), Error> {
    if Conn::connect(socket).is_ok() {
        return Ok(());
    }
    let home = std::env::var("HOME").unwrap_or_default();
    let log_dir = PathBuf::from(&home).join(".local/state/aval/desktop");
    fs::create_dir_all(&log_dir)?;
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_dir.join("core.log"))?;
    let mut cmd = Command::new("aval");
    cmd.args(["ctl", "serve"])
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    if std::env::var_os("TERM").is_none() {
        cmd.env("TERM", "xterm-256color");
    }
    // A new process group keeps core alive when the spike quits; setsid needs libc.
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    cmd.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match Conn::connect(socket) {
            Ok(_) => return Ok(()),
            Err(e) if Instant::now() >= deadline => return Err(e),
            Err(_) => thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// A core terminal wired to an emulator: the reader feeds it, the writer sends input.
pub struct Wired {
    pub id: String,
    pub shared: Arc<Shared>,
    pub input: mpsc::Sender<Vec<u8>>,
    pub changed: fmpsc::UnboundedReceiver<()>,
    pub exited: Arc<AtomicBool>,
}

fn open_terminal(socket: &Path, command: Vec<String>) -> Result<Wired, Error> {
    let mut req = Conn::connect(socket)?;
    let cwd = std::env::var("HOME").unwrap_or_else(|_| "/".into());
    let res = req.call("run", json!({"command": command, "cwd": cwd}))?;
    let id = res["id"].as_str().unwrap_or_default().to_owned();
    wire(socket, id, req)
}

fn wire(socket: &Path, id: String, mut req: Conn) -> Result<Wired, Error> {
    let shared = Arc::new(Shared {
        screen: Mutex::new(Screen::new(Size { cols: 80, rows: 24 })),
        dirty: AtomicBool::new(false),
        bytes_in: AtomicU64::new(0),
        fed_at: Mutex::new(None),
    });
    let exited = Arc::new(AtomicBool::new(false));

    let mut sub = Conn::connect(socket)?;
    sub.call("subscribe", json!({"terminals": [id], "replay": true}))?;
    let (tx, changed) = fmpsc::unbounded();
    {
        let (shared, exited, id) = (shared.clone(), exited.clone(), id.clone());
        let pane = format!("{id}.pane");
        thread::spawn(move || {
            let mut started = false;
            while let Ok(ev) = sub.next_event() {
                match ev["event"].as_str() {
                    Some("terminal.output") if ev["terminal"] == id.as_str() => {
                        let Ok(data) = B64.decode(ev["data"].as_str().unwrap_or("")) else {
                            continue;
                        };
                        let Ok(mut s) = shared.screen.lock() else {
                            break;
                        };
                        if !started {
                            s.reset(ev["seq"].as_u64().unwrap_or(0));
                            started = true;
                        }
                        s.feed(&data);
                        drop(s);
                        shared
                            .bytes_in
                            .fetch_add(data.len() as u64, Ordering::AcqRel);
                        if let Ok(mut f) = shared.fed_at.lock() {
                            *f = Some(Instant::now());
                        }
                    }
                    Some("terminal.resync" | "terminal.gap") if ev["terminal"] == id.as_str() => {
                        if let Ok(mut s) = shared.screen.lock() {
                            s.reset(ev["seq"].as_u64().unwrap_or(1));
                        }
                    }
                    Some("model.changed") => {
                        let c = &ev["change"];
                        if c["op"] == "state"
                            && c["pane"] == pane.as_str()
                            && c["state"] == "exited"
                        {
                            exited.store(true, Ordering::Release);
                        } else {
                            continue;
                        }
                    }
                    _ => continue,
                }
                // Wake the view once per batch; it clears `dirty` when it reads the grid.
                if !shared.dirty.swap(true, Ordering::AcqRel) && tx.unbounded_send(()).is_err() {
                    break;
                }
            }
        });
    }

    let (input, rx) = mpsc::channel::<Vec<u8>>();
    {
        let id = id.clone();
        thread::spawn(move || {
            while let Ok(mut bytes) = rx.recv() {
                while let Ok(more) = rx.try_recv() {
                    bytes.extend(more);
                }
                let data = B64.encode(&bytes);
                if req.call("send", json!({"id": id, "data": data})).is_err() {
                    break;
                }
            }
        });
    }
    Ok(Wired {
        id,
        shared,
        input,
        changed,
        exited,
    })
}

/// Resizes the pty through the shell, the hypothesis of #3 while core has no resize (aval#410).
fn stty_resizer(input: mpsc::Sender<Vec<u8>>) -> Box<dyn Fn(Size)> {
    Box::new(move |s: Size| {
        let _ = input.send(format!(" stty cols {} rows {}\r", s.cols, s.rows).into_bytes());
    })
}

fn kill(socket: &Path, id: &str) {
    if let Ok(mut c) = Conn::connect(socket) {
        let _ = c.call("kill", json!({"id": id}));
    }
}

fn run_window(socket: PathBuf, term: Wired) {
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(900.0), px(560.0)), cx);
        let Wired {
            id,
            shared,
            input,
            mut changed,
            ..
        } = term;
        let resize = stty_resizer(input.clone());
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                let view = cx.new(|cx| TerminalView::new(shared, input, resize, cx));
                window.focus(&view.read(cx).focus_handle(), cx);
                let weak = view.downgrade();
                cx.spawn(async move |cx| {
                    while changed.next().await.is_some() {
                        if weak.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                })
                .detach();
                view
            },
        )
        .detach();
        let id2 = id.clone();
        cx.on_window_closed(move |cx, _| {
            kill(&socket, &id2);
            cx.quit();
        })
        .detach();
        cx.activate(true);
    });
}
