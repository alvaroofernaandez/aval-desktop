use std::fs;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use aval_desktop_core::i18n::{error_text, has_key, t, t_with};

const CODES: [&str; 14] = [
    "version",
    "handshake",
    "peer",
    "bad_request",
    "not_found",
    "agent_busy",
    "ambiguous",
    "dirty",
    "has_children",
    "not_running",
    "timeout",
    "stale",
    "spawn",
    "internal",
];

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_known_key_gives_its_text() {
    assert_eq!(t("settings.title"), "Ajustes");
}

#[test]
fn a_missing_key_returns_the_key_and_logs_a_warning() {
    let out = Captured::default();
    let writer = out.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .with_ansi(false)
        .finish();
    let got = tracing::subscriber::with_default(subscriber, || t("missing.key"));
    assert_eq!(got, "missing.key");
    let log = String::from_utf8(out.0.lock().unwrap().clone()).unwrap();
    assert!(log.contains("WARN") && log.contains("missing.key"), "{log}");
}

#[test]
fn t_with_fills_the_named_values() {
    assert_eq!(
        t_with("core.state.reconnecting", &[("seconds", "4")]),
        "Reconectando en 4 s"
    );
}

#[test]
fn every_core_error_code_and_an_unknown_one_have_text() {
    for code in CODES {
        assert!(has_key(&format!("core.error.{code}")), "core.error.{code}");
    }
    assert_eq!(error_text("from_the_future"), t("core.error.internal"));
    assert_ne!(error_text("not_found"), t("core.error.internal"));
}

/// Keys are string literals in calls to `t(` and `t_with(` (docs/build.md).
fn keys_in(dir: &Path, keys: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            keys_in(&path, keys);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            for call in ["t(\"", "t_with(\""] {
                for (at, _) in text.match_indices(call) {
                    let before = text[..at].chars().last();
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &text[at + call.len()..];
                    keys.push(rest[..rest.find('"').unwrap()].to_string());
                }
            }
        }
    }
}

#[test]
fn every_key_used_in_the_source_exists() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut keys = Vec::new();
    for krate in ["core", "protocol", "app"] {
        keys_in(&root.join(krate).join("src"), &mut keys);
    }
    let missing: Vec<_> = keys.iter().filter(|k| !has_key(k)).collect();
    assert!(missing.is_empty(), "missing in es.toml: {missing:?}");
}
