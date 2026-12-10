use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use aval_desktop::features::workspace::link::{self, Update};
use aval_desktop::logging::{filter, log_path, rotate};
use aval_desktop_core::workspace::{Listed, State, Tree};
use aval_desktop_protocol::link::LinkState;
use tracing::level_filters::LevelFilter;

#[test]
fn the_log_sits_in_the_desktop_state_dir() {
    let home = |k: &str| (k == "HOME").then(|| "/h".to_string());
    assert_eq!(
        log_path(home),
        Some(PathBuf::from("/h/.local/state/aval/desktop/desktop.log"))
    );
}

#[test]
fn the_previous_log_becomes_desktop_log_1() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("desktop.log");
    rotate(&log).unwrap();
    fs::write(dir.path().join("desktop.log.1"), "oldest").unwrap();
    fs::write(&log, "previous run").unwrap();
    rotate(&log).unwrap();
    assert!(!log.exists());
    assert_eq!(
        fs::read_to_string(dir.path().join("desktop.log.1")).unwrap(),
        "previous run"
    );
}

#[test]
fn the_level_defaults_to_info() {
    let (f, warning) = filter(None);
    assert_eq!(f.max_level_hint(), Some(LevelFilter::INFO));
    assert_eq!(warning, None);
}

#[test]
fn a_valid_value_sets_the_level() {
    let (f, warning) = filter(Some("debug"));
    assert_eq!(f.max_level_hint(), Some(LevelFilter::DEBUG));
    assert_eq!(warning, None);
}

#[test]
fn an_invalid_value_falls_back_to_info_with_a_warning() {
    let (f, warning) = filter(Some("bogus["));
    assert_eq!(f.max_level_hint(), Some(LevelFilter::INFO));
    assert!(warning.unwrap().contains("bogus["));
}

/// What `desktop.log` would hold for `update` at the default level.
fn logged(update: &Update) -> String {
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
    let (filter, _) = filter(None);
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_writer({
            let buf = buf.clone();
            move || buf.clone()
        })
        .finish();
    tracing::subscriber::with_default(subscriber, || link::log(update));
    let bytes = buf.0.lock().unwrap().clone();
    String::from_utf8(bytes).unwrap()
}

#[test]
fn each_link_state_reaches_the_log_at_the_default_level() {
    let line = logged(&Update::Link(LinkState::Ready));
    assert!(line.contains("core link"), "{line:?}");
    assert!(line.contains("Ready"), "{line:?}");
}

#[test]
fn each_tree_reaches_the_log_as_counts_only() {
    let ls = [Listed {
        id: "t1".into(),
        command: vec!["secret-command".into()],
        cwd: "/".into(),
        state: State::Alive,
        exit_code: 0,
        parent: None,
        workspace: None,
    }];
    let line = logged(&Update::Tree(Tree::from_ls(&ls)));
    assert!(line.contains("core tree"), "{line:?}");
    assert!(line.contains("terminals=1"), "{line:?}");
    assert!(!line.contains("secret-command"), "{line:?}");
}
