//! A secret typed into a hub run reaches neither its output nor the log (#46).
//! Alone in its test binary: tracing caches a callsite's interest for the whole
//! process, so a run on another test thread could hide this one's log line.

use std::path::Path;
use std::sync::{Arc, Mutex};

use aval_desktop::features::hub::runner::{Job, tty};
use aval_desktop::logging::filter;

/// Everything the runner logs at the most verbose level while `f` runs.
fn logged(f: impl FnOnce()) -> String {
    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let buf = Buf::default();
    let (filter, _) = filter(Some("trace"));
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer({
            let buf = buf.clone();
            move || buf.clone()
        })
        .finish();
    tracing::subscriber::with_default(subscriber, f);
    let bytes = buf.0.lock().unwrap().clone();
    String::from_utf8(bytes).unwrap()
}

/// A secret is typed once the CLI asks for it, with echo off, as `aval secrets set`
/// reads one. It reaches the program, and neither the output nor the log.
#[test]
fn a_secret_typed_into_a_tty_run_stays_out_of_the_output_and_the_log() {
    const SECRET: &str = "s3cr3t-value-7f";
    let script =
        format!("stty -echo; printf 'Value: '; read -r v; [ \"$v\" = {SECRET} ] && echo stored");
    let mut out = None;
    let log = logged(|| {
        let run = tty(
            Path::new("/bin/sh"),
            &Job::tty(vec!["-c".into(), script.clone()]),
        )
        .unwrap();
        let input = run.input();
        let mut seen = String::new();
        out = Some(run.wait(|bytes| {
            seen.push_str(&String::from_utf8_lossy(bytes));
            if seen.ends_with("Value: ") {
                input.send(format!("{SECRET}\n").as_bytes()).unwrap();
            }
        }));
    });
    let out = out.unwrap();
    assert_eq!(out.code, Some(0), "{out:?}");
    assert!(out.stdout.contains("stored"), "{out:?}");
    // The script's own text names it; what the person typed must not show.
    let typed = out.stdout.replace(&script, "");
    assert!(!typed.contains(SECRET), "{out:?}");
    assert!(log.contains("hub run"), "the run is logged: {log:?}");
    assert!(!log.contains(SECRET), "{log:?}");
}
