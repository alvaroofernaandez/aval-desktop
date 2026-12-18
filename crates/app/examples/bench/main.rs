//! `cargo run --release -p aval-desktop --example bench -- <scenario>` (#33): one
//! scenario per run, its report written to `target/bench/<scenario>.json`.
//! The view keeps the spike's colour literals: it is a harness, not product UI.

mod agent_event;
mod diff;
mod idle;
mod keys;
mod palette;
mod screen;
mod table;
mod terminal;
mod view;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use aval_desktop::bench::stats::{Report, frame_gaps, percentile};
use aval_desktop::bench::{Scenario, parse};
use aval_desktop_protocol::link::{SocketCore, establish};
use aval_desktop_protocol::path::socket_path;
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    App, AppContext, AsyncApp, Bounds, Keystroke, WeakEntity, WindowBounds, WindowHandle,
    WindowOptions, px, size,
};
use serde_json::{Value, json};

use terminal::{Wired, kill, stty_resizer};
use view::TerminalView;

const KEYS: usize = 1000;
const KEY_GAP: Duration = Duration::from_millis(20);
const FLOOD: Duration = Duration::from_secs(10);
const LAUNCHES: usize = 10;
/// The child mode of `launch`: open, report the first frame, quit.
const LAUNCH_ONCE: &str = "launch-once";
const PAINTED: &str = "painted";

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == LAUNCH_ONCE {
        launch_once(connect());
        return;
    }
    let scenario = parse(&arg).unwrap_or_else(|msg| fail(&msg));
    match scenario {
        // The palette is local: no core.
        Scenario::Palette500 => palette::run(),
        // The diff is in memory too: no core, no terminal.
        Scenario::Diff2000 => diff::run(),
        // Nothing animates: no core, no terminal.
        Scenario::Idle => idle::run(),
        // The roster is in memory: no core, no terminal.
        Scenario::AgentEvent => agent_event::run(),
        // The table is in memory: no core, no terminal.
        Scenario::Table10000 => table::run(),
        Scenario::Launch => {
            connect();
            write(launch());
        }
        Scenario::KeyToPaint | Scenario::Flood => in_window(connect(), scenario),
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("bench: {msg}");
    std::process::exit(2);
}

/// Core's socket, after starting core the way the app does (#31).
fn connect() -> PathBuf {
    let socket = socket_path(|k| std::env::var(k).ok()).unwrap_or_else(|| fail("no HOME"));
    let mut core = SocketCore {
        socket: socket.clone(),
        aval_path: None,
        repos: Vec::new(),
        focused: true,
    };
    if let Err(state) = establish(&mut core, |s| eprintln!("bench: core {s:?}")) {
        fail(&format!("core is not usable: {state:?}"));
    }
    socket
}

fn sh(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn machine() -> String {
    if cfg!(target_os = "macos") {
        format!(
            "{}, {}, macOS {}",
            sh("sysctl", &["-n", "hw.model"]),
            sh("sysctl", &["-n", "machdep.cpu.brand_string"]),
            sh("sw_vers", &["-productVersion"])
        )
    } else {
        sh("uname", &["-srm"])
    }
}

fn write(report: Report) {
    let report = report.with_meta(
        &sh("git", &["rev-parse", "--short", "HEAD"]),
        &sh("date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]),
        &machine(),
    );
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bench");
    let path = dir.join(format!("{}.json", report.scenario));
    let text = serde_json::to_string_pretty(&report).unwrap_or_default();
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, &text)) {
        fail(&format!("writing {}: {e}", path.display()));
    }
    println!("{text}");
    eprintln!("bench: wrote {}", path.display());
}

fn summary(xs: &[f64]) -> Value {
    json!({
        "samples": xs.len(),
        "p50": percentile(xs, 50.0),
        "p95": percentile(xs, 95.0),
        "p99": percentile(xs, 99.0),
        "max": percentile(xs, 100.0),
    })
}

fn rss_kib() -> u64 {
    sh("ps", &["-o", "rss=", "-p", &std::process::id().to_string()])
        .parse()
        .unwrap_or(0)
}

/// Each sample: spawning this binary to its first frame with a terminal attached.
fn launch() -> Report {
    let exe = std::env::current_exe().unwrap_or_else(|e| fail(&format!("own path: {e}")));
    let mut samples = Vec::new();
    for _ in 0..LAUNCHES {
        let t0 = Instant::now();
        let Ok(mut child) = Command::new(&exe)
            .arg(LAUNCH_ONCE)
            .stdout(Stdio::piped())
            .spawn()
        else {
            continue;
        };
        let mut line = String::new();
        if let Some(out) = child.stdout.take() {
            let _ = BufReader::new(out).read_line(&mut line);
        }
        if line.trim() == PAINTED {
            samples.push(t0.elapsed().as_secs_f64() * 1000.0);
        }
        let _ = child.wait();
    }
    Report::new(Scenario::Launch.name(), "ms", &samples).with_extra(json!({
        "launches": LAUNCHES,
        "from": "spawning the process",
        "to": "the first frame laid out with a cat terminal attached",
    }))
}

fn window_options() -> impl FnOnce(&mut App) -> WindowOptions {
    |cx| WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(900.0), px(560.0)),
            cx,
        ))),
        // A window started from a background shell may never become key; do not
        // let GPUI's 30 fps inactive cap decide the numbers.
        inactive_frame_interval: None,
        ..Default::default()
    }
}

type OpenedWindow = gpui::Task<gpui::Result<WindowHandle<TerminalView>>>;

/// Opens the bench window over `w`; await the first value for its handle.
fn open_window(w: Wired, cx: &mut App) -> (OpenedWindow, Wired) {
    let Wired {
        id,
        shared,
        input,
        changed,
        exited,
    } = w;
    let (s2, i2) = (shared.clone(), input.clone());
    let options = window_options()(cx);
    let opened = cx.open_window(options, move |window, cx| {
        let resize = stty_resizer(i2.clone());
        let view = cx.new(|cx| TerminalView::new(s2, i2, resize, cx));
        window.focus(&view.read(cx).focus_handle(), cx);
        view
    });
    cx.activate(true);
    (
        opened,
        Wired {
            id,
            shared,
            input,
            changed,
            exited,
        },
    )
}

fn launch_once(socket: PathBuf) {
    let first = terminal::open(&socket, vec!["cat".into()])
        .unwrap_or_else(|e| fail(&format!("run failed: {e:?}")));
    gpui_platform::application().run(move |cx: &mut App| {
        let (opened, cat) = open_window(first, cx);
        cx.spawn(async move |cx| {
            if let Ok(handle) = opened.await {
                let t0 = Instant::now();
                while t0.elapsed() < Duration::from_secs(10) {
                    let painted = handle
                        .update(cx, |v, _, _| !v.stats.frames.is_empty())
                        .unwrap_or(false);
                    if painted {
                        println!("{PAINTED}");
                        break;
                    }
                    sleep(cx, Duration::from_millis(1)).await;
                }
            }
            kill(&socket, &cat.id);
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

fn in_window(socket: PathBuf, scenario: Scenario) {
    let first = terminal::open(&socket, vec!["cat".into()])
        .unwrap_or_else(|e| fail(&format!("run failed: {e:?}")));
    gpui_platform::application().run(move |cx: &mut App| {
        let (opened, mut cat) = open_window(first, cx);
        let changed = std::mem::replace(&mut cat.changed, futures::channel::mpsc::unbounded().1);
        cx.spawn(async move |cx| {
            let report = match opened.await {
                Ok(handle) => {
                    if let Ok(weak) = handle.update(cx, |_, _, cx| cx.entity().downgrade()) {
                        pump(weak, changed, cx);
                    }
                    sleep(cx, Duration::from_secs(2)).await;
                    let report = match scenario {
                        Scenario::Flood => flood(&socket, handle, cx).await,
                        _ => key_to_paint(handle, cx).await,
                    };
                    kill(&socket, &cat.id);
                    Some(report)
                }
                Err(e) => {
                    eprintln!("bench: window failed: {e:#}");
                    None
                }
            };
            cx.update(|cx| cx.quit());
            match report {
                Some(r) => write(r),
                None => std::process::exit(1),
            }
        })
        .detach();
    });
}

fn activate(handle: &WindowHandle<TerminalView>, cx: &mut AsyncApp) {
    cx.update(|cx| cx.activate(true));
    let _ = handle.update(cx, |_, w, _| w.activate_window());
}

fn active(handle: &WindowHandle<TerminalView>, cx: &mut AsyncApp) -> bool {
    handle
        .update(cx, |_, w, _| w.is_window_active())
        .unwrap_or(false)
}

async fn sleep(cx: &mut AsyncApp, d: Duration) {
    cx.background_executor().timer(d).await;
}

fn pump(view: WeakEntity<TerminalView>, mut changed: UnboundedReceiver<()>, cx: &mut AsyncApp) {
    cx.spawn(async move |cx| {
        while changed.next().await.is_some() {
            if view
                .update(cx, |v, cx| {
                    v.stats.notified.push(Instant::now());
                    cx.notify()
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

/// One key every 20 ms into `cat`, Enter every 50 keys (macOS MAX_CANON).
async fn key_to_paint(handle: WindowHandle<TerminalView>, cx: &mut AsyncApp) -> Report {
    activate(&handle, cx);
    let _ = handle.update(cx, |v, _, _| v.stats = Default::default());
    for i in 0..KEYS {
        let _ = cx.update_window(handle.into(), |_, window, cx| {
            window.dispatch_keystroke(Keystroke::parse("x").expect("static key"), cx);
        });
        sleep(cx, KEY_GAP).await;
        if i % 50 == 49 {
            let _ = cx.update_window(handle.into(), |_, window, cx| {
                window.dispatch_keystroke(Keystroke::parse("enter").expect("static key"), cx);
            });
            sleep(cx, KEY_GAP).await;
        }
    }
    sleep(cx, Duration::from_millis(300)).await;
    let window_active = active(&handle, cx);
    let (k2p, k2f, f2n, n2p, unmatched) = handle
        .update(cx, |v, _, _| {
            let s = &v.stats;
            (
                s.key_to_paint_ms.clone(),
                s.key_to_fed_ms.clone(),
                s.fed_to_notify_ms.clone(),
                s.notify_to_paint_ms.clone(),
                s.pending_keys.len(),
            )
        })
        .unwrap_or_default();
    Report::new(Scenario::KeyToPaint.name(), "ms", &k2p).with_extra(json!({
        "key_to_fed": summary(&k2f),
        "fed_to_notify": summary(&f2n),
        "notify_to_paint": summary(&n2p),
        "unmatched_keys": unmatched,
        "window_active": window_active,
        "from": "KeyDownEvent handler (after Window::dispatch_keystroke)",
        "to": "end of the paint of the first frame whose grid was read after the echo was fed; GPU present not included",
    }))
}

/// `yes` for 10 s; samples are the gaps between frames.
async fn flood(socket: &Path, handle: WindowHandle<TerminalView>, cx: &mut AsyncApp) -> Report {
    let Ok(w) = terminal::open(socket, vec!["yes".into()]) else {
        return Report::new(Scenario::Flood.name(), "ms", &[])
            .with_extra(json!({"error": "could not start yes"}));
    };
    let Wired {
        id,
        shared,
        input,
        changed,
        ..
    } = w;
    let attached = handle.update(cx, |view, _, cx| {
        view.attach(shared.clone(), input.clone(), stty_resizer(input));
        cx.notify();
        cx.entity().downgrade()
    });
    if let Ok(weak) = attached {
        pump(weak, changed, cx);
    }
    activate(&handle, cx);
    let t0 = Instant::now();
    let mut peak = 0;
    let mut always_active = true;
    while t0.elapsed() < FLOOD {
        sleep(cx, Duration::from_millis(250)).await;
        peak = peak.max(rss_kib());
        always_active &= active(&handle, cx);
    }
    let secs = t0.elapsed().as_secs_f64();
    let (at, layout): (Vec<Instant>, Vec<f64>) = handle
        .update(cx, |v, _, _| {
            v.stats.frames.iter().map(|f| (f.at, f.layout_ms)).unzip()
        })
        .unwrap_or_default();
    let (gaps, dropped) = frame_gaps(&at);
    let bytes = shared.bytes_in.load(Ordering::Acquire);
    kill(socket, &id);
    Report::new(Scenario::Flood.name(), "ms", &gaps).with_extra(json!({
        "seconds": secs,
        "frames": at.len(),
        "fps": at.len() as f64 / secs,
        "dropped_frames": dropped,
        "layout_ms": summary(&layout),
        "bytes": bytes,
        "mib_per_s": bytes as f64 / secs / 1048576.0,
        "peak_rss_kib": peak,
        "window_active": always_active,
    }))
}
