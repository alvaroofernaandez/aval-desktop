//! `spike bench`: the measurements of issue #3, printed as one JSON object on stdout.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
    App, AppContext, AsyncApp, Bounds, Keystroke, WeakEntity, WindowBounds, WindowHandle,
    WindowOptions, px, size,
};
use serde_json::{Value, json};

use crate::view::TerminalView;
use crate::{Wired, kill, open_terminal, stty_resizer};

const KEYS: usize = 1000;
const KEY_GAP: Duration = Duration::from_millis(20);
const FLOOD: Duration = Duration::from_secs(10);
const CAT_BYTES: usize = 100 * 1024 * 1024;
/// A frame gap above two 60 Hz frames counts as a dropped frame.
const DROP_MS: f64 = 2.0 * 1000.0 / 60.0;

/// Nearest-rank percentile of `xs`, `p` in 0..=100. `None` when empty.
pub fn percentile(xs: &[f64], p: f64) -> Option<f64> {
    if xs.is_empty() {
        return None;
    }
    let mut v = xs.to_vec();
    v.sort_by(f64::total_cmp);
    let rank = ((p / 100.0) * v.len() as f64).ceil().max(1.0) as usize;
    Some(v[rank.min(v.len()) - 1])
}

/// Gaps between consecutive frames, in ms, and how many exceed `DROP_MS`.
pub fn frame_gaps(at: &[Instant]) -> (Vec<f64>, usize) {
    let gaps: Vec<f64> = at
        .windows(2)
        .map(|w| (w[1] - w[0]).as_secs_f64() * 1000.0)
        .collect();
    let dropped = gaps.iter().filter(|g| **g > DROP_MS).count();
    (gaps, dropped)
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
    let out = Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output();
    out.ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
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
    format!(
        "{}, {}, macOS {}",
        sh("sysctl", &["-n", "hw.model"]),
        sh("sysctl", &["-n", "machdep.cpu.brand_string"]),
        sh("sw_vers", &["-productVersion"])
    )
}

fn cat_file() -> std::io::Result<PathBuf> {
    let path = std::env::temp_dir().join("aval-spike-cat-100mb.txt");
    if std::fs::metadata(&path).map(|m| m.len() as usize).ok() != Some(CAT_BYTES) {
        let line = b"the quick brown fox jumps over the lazy dog 0123456789 aval desktop spike\n";
        let mut buf = Vec::with_capacity(CAT_BYTES);
        while buf.len() + line.len() <= CAT_BYTES {
            buf.extend_from_slice(line);
        }
        buf.resize(CAT_BYTES, b'\n');
        std::fs::write(&path, buf)?;
    }
    Ok(path)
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

/// Shows `w` in the view and returns it for later checks.
fn show(handle: &WindowHandle<TerminalView>, w: Wired, cx: &mut AsyncApp) -> Option<Wired> {
    let Wired {
        id,
        shared,
        input,
        changed,
        exited,
    } = w;
    let (s2, i2) = (shared.clone(), input.clone());
    let weak = handle
        .update(cx, |view, _, cx| {
            view.attach(s2, i2.clone(), stty_resizer(i2));
            cx.notify();
            cx.entity().downgrade()
        })
        .ok()?;
    pump(weak, changed, cx);
    let (_, never) = futures::channel::mpsc::unbounded::<()>();
    Some(Wired {
        id,
        shared,
        input,
        changed: never,
        exited,
    })
}

pub fn run(socket: PathBuf) {
    let first = match open_terminal(&socket, vec!["cat".into()]) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("spike bench: run failed: {e:?}");
            std::process::exit(1);
        }
    };
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(900.0), px(560.0)), cx);
        let Wired {
            id,
            shared,
            input,
            changed,
            exited,
        } = first;
        let (s2, i2) = (shared.clone(), input.clone());
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                // A window started from a background shell may never become key; do not
                // let GPUI's 30 fps inactive cap decide the numbers.
                inactive_frame_interval: None,
                ..Default::default()
            },
            move |window, cx| {
                let resize = stty_resizer(i2.clone());
                let view = cx.new(|cx| TerminalView::new(s2, i2, resize, cx));
                window.focus(&view.read(cx).focus_handle(), cx);
                view
            },
        );
        cx.activate(true);
        let cat = Wired {
            id,
            shared,
            input,
            changed: futures::channel::mpsc::unbounded().1,
            exited,
        };
        cx.spawn(async move |cx| {
            let report = match opened.await {
                Ok(handle) => script(&socket, handle, cat, changed, cx).await,
                Err(e) => json!({"error": format!("{e:#}")}),
            };
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

async fn script(
    socket: &Path,
    handle: WindowHandle<TerminalView>,
    cat: Wired,
    changed: UnboundedReceiver<()>,
    cx: &mut AsyncApp,
) -> Value {
    let started = Instant::now();
    if let Ok(weak) = handle.update(cx, |_, _, cx| cx.entity().downgrade()) {
        pump(weak, changed, cx);
    }
    let mut ids = vec![cat.id.clone()];
    sleep(cx, Duration::from_secs(2)).await;
    let idle_1 = rss_kib();

    // key-to-paint: one key every 20 ms into `cat`, Enter every 50 keys (macOS MAX_CANON).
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
    let keys_active = active(&handle, cx);
    let (k2p, k2f, unmatched) = handle
        .update(cx, |v, _, _| {
            (
                v.stats.key_to_paint_ms.clone(),
                v.stats.key_to_fed_ms.clone(),
                v.stats.pending_keys.len(),
            )
        })
        .unwrap_or_default();
    let (f2n, n2p) = handle
        .update(cx, |v, _, _| {
            (
                v.stats.fed_to_notify_ms.clone(),
                v.stats.notify_to_paint_ms.clone(),
            )
        })
        .unwrap_or_default();

    // flood: `yes` for 10 s.
    let mut flood = json!({"error": "could not start yes"});
    if let Ok(w) = open_terminal(socket, vec!["yes".into()]) {
        ids.push(w.id.clone());
        let yes = show(&handle, w, cx);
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
        let bytes = yes
            .as_ref()
            .map_or(0, |y| y.shared.bytes_in.load(Ordering::Acquire));
        flood = json!({
            "seconds": secs,
            "frames": at.len(),
            "fps": at.len() as f64 / secs,
            "frame_gap_ms": summary(&gaps),
            "dropped_frames": dropped,
            "drop_threshold_ms": DROP_MS,
            "layout_ms": summary(&layout),
            "bytes": bytes,
            "mib_per_s": bytes as f64 / secs / 1048576.0,
            "peak_rss_kib": peak,
            "window_active": always_active,
        });
        if let Some(y) = yes {
            kill(socket, &y.id);
        }
    }

    // cat of a 100 MB file, until core reports the terminal exited.
    let mut cat100 = json!({"error": "could not start cat"});
    if let Ok(path) = cat_file()
        && let Ok(w) = open_terminal(socket, vec!["cat".into(), path.display().to_string()])
    {
        ids.push(w.id.clone());
        let t0 = Instant::now();
        let c = show(&handle, w, cx);
        while c
            .as_ref()
            .is_some_and(|c| !c.exited.load(Ordering::Acquire))
            && t0.elapsed() < Duration::from_secs(180)
        {
            sleep(cx, Duration::from_millis(50)).await;
        }
        let secs = t0.elapsed().as_secs_f64();
        let bytes = c
            .as_ref()
            .map_or(0, |c| c.shared.bytes_in.load(Ordering::Acquire));
        cat100 = json!({
            "file_bytes": CAT_BYTES,
            "bytes_received": bytes,
            "seconds": secs,
            "mib_per_s": bytes as f64 / secs / 1048576.0,
            "finished": c.is_some_and(|c| c.exited.load(Ordering::Acquire)),
        });
    }

    // idle memory with 8 terminals: the shown one plus 7 shells fed in the background.
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let mut extra = Vec::new();
    for _ in 0..7 {
        if let Ok(w) = open_terminal(socket, vec![shell.clone(), "-l".into()]) {
            ids.push(w.id.clone());
            extra.push(w);
        }
    }
    sleep(cx, Duration::from_secs(3)).await;
    let idle_8 = rss_kib();

    for id in &ids {
        kill(socket, id);
    }
    let binary = std::env::current_exe()
        .and_then(std::fs::metadata)
        .map(|m| m.len())
        .unwrap_or(0);
    json!({
        "app": "aval-desktop-spike",
        "commit": sh("git", &["rev-parse", "--short", "HEAD"]),
        "machine": machine(),
        "build": if cfg!(debug_assertions) { "debug" } else { "release" },
        "key_to_paint_ms": {
            "summary": summary(&k2p),
            "key_to_fed": summary(&k2f),
            "fed_to_notify": summary(&f2n),
            "notify_to_paint": summary(&n2p),
            "unmatched_keys": unmatched,
            "window_active": keys_active,
            "from": "KeyDownEvent handler (after Window::dispatch_keystroke)",
            "to": "end of the canvas paint closure of the first frame whose grid was read after the echo was fed; GPU present not included",
        },
        "flood_yes_10s": flood,
        "cat_100mb": cat100,
        "idle_rss_kib": {"terminals_1": idle_1, "terminals_8": idle_8, "terminals_8_shown": 1},
        "binary_bytes": binary,
        "total_seconds": started.elapsed().as_secs_f64(),
        "inactive_frame_interval": "none",
        "herdr": "not run: needs the screen-recording method of #3, recorded in ADR 0003",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentile_is_nearest_rank() {
        let xs: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(percentile(&xs, 50.0), Some(50.0));
        assert_eq!(percentile(&xs, 95.0), Some(95.0));
        assert_eq!(percentile(&xs, 100.0), Some(100.0));
        assert_eq!(percentile(&[3.0, 1.0, 2.0], 50.0), Some(2.0));
    }

    #[test]
    fn percentile_of_nothing_is_none() {
        assert_eq!(percentile(&[], 50.0), None);
    }

    #[test]
    fn dropped_frames_counts_gaps_over_two_frames() {
        let t = Instant::now();
        let at = [0, 16, 33, 80, 96].map(|ms| t + Duration::from_millis(ms));
        let (gaps, dropped) = frame_gaps(&at);
        assert_eq!(gaps.len(), 4);
        assert_eq!(dropped, 1);
    }
}
