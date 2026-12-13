//! The board over a fake `gh`: what it reads, and what the session shows.

use std::sync::Mutex;

use aval_desktop::features::kanban::gh::{Gh, GhError, read};
use aval_desktop::features::kanban::session::{Loaded, Session};
use aval_desktop_core::kanban::{Column, Tab, Task};

const ISSUES: &str = r#"[
  {"number": 21, "title": "Paletas del terminal", "state": "OPEN", "labels": [],
   "closedByPullRequestsReferences": []},
  {"number": 13, "title": "Tablero kanban", "state": "OPEN",
   "labels": [{"name": "status:in-progress"}], "closedByPullRequestsReferences": []}
]"#;
const PRS: &str =
    r#"[{"number": 35, "headRefName": "task/deck", "state": "OPEN", "statusCheckRollup": []}]"#;

/// Answers `issue list` and `pr list`; records every call.
struct Fake {
    out: Result<(), GhError>,
    calls: Mutex<Vec<String>>,
}

impl Fake {
    fn ok() -> Self {
        Fake {
            out: Ok(()),
            calls: Mutex::new(Vec::new()),
        }
    }
    fn failing(err: GhError) -> Self {
        Fake {
            out: Err(err),
            calls: Mutex::new(Vec::new()),
        }
    }
}

impl Gh for Fake {
    fn run(&self, cwd: &str, args: &[&str]) -> Result<String, GhError> {
        self.calls
            .lock()
            .unwrap()
            .push(format!("{cwd}: {}", args.join(" ")));
        self.out.clone()?;
        Ok(match args[0] {
            "issue" => ISSUES,
            _ => PRS,
        }
        .to_string())
    }
}

fn loaded(gh: Result<aval_desktop::features::kanban::gh::Fetched, GhError>) -> Loaded {
    Loaded {
        gh,
        tasks: Some(vec![Task {
            name: "deck".into(),
            branch: "task/deck".into(),
            terminal: None,
            issue: None,
            closed: false,
        }]),
    }
}

#[test]
fn read_asks_gh_for_issues_and_prs_in_the_repo_root() {
    let gh = Fake::ok();
    let fetched = read(&gh, "/repo").unwrap();
    assert_eq!(fetched.issues.len(), 2);
    assert_eq!(fetched.prs[0].number, 35);
    let calls = gh.calls.lock().unwrap();
    assert!(calls[0].starts_with("/repo: issue list"), "{calls:?}");
    assert!(calls[0].contains("--json number,title,labels,state,closedByPullRequestsReferences"));
    assert!(calls[1].starts_with("/repo: pr list"), "{calls:?}");
}

#[test]
fn a_missing_gh_is_reported_as_missing() {
    let err = read(&Fake::failing(GhError::Missing), "/repo").unwrap_err();
    assert_eq!(err, GhError::Missing);
}

#[test]
fn a_session_starts_loading_and_shows_the_board_after_a_load() {
    let mut s = Session::new();
    assert!(s.is_loading());
    s.finish(loaded(read(&Fake::ok(), "/r")), 1_000);
    assert!(!s.is_loading());
    assert_eq!(s.board.count(Tab::Issues), 2);
    assert_eq!(s.board.count(Tab::Tasks), 1);
    assert_eq!(s.error(), None);
    let columns = s.board.columns(Tab::Issues, &Default::default(), 1_000);
    assert_eq!(columns[1].column, Column::Doing);
    assert_eq!(columns[1].cards[0].number, Some(13));
}

#[test]
fn the_sync_line_counts_minutes_since_the_last_load() {
    let mut s = Session::new();
    assert_eq!(s.synced(1_000), None);
    s.finish(loaded(read(&Fake::ok(), "/r")), 1_000);
    assert_eq!(
        s.synced(1_120).as_deref(),
        Some("Sincronizado con GitHub hace 2 min")
    );
}

#[test]
fn a_failed_load_names_the_cause_and_a_sync_keeps_the_old_board() {
    let mut s = Session::new();
    s.finish(loaded(read(&Fake::ok(), "/r")), 1_000);
    s.begin();
    assert!(s.is_loading());
    assert_eq!(
        s.board.count(Tab::Issues),
        2,
        "the board stays while it syncs"
    );
    s.finish(loaded(read(&Fake::failing(GhError::Missing), "/r")), 1_060);
    assert_eq!(s.error().as_deref(), Some("gh no está instalado"));
    assert_eq!(s.board.count(Tab::Issues), 2);
    s.finish(
        loaded(read(
            &Fake::failing(GhError::Failed("HTTP 502".into())),
            "/r",
        )),
        1_060,
    );
    assert_eq!(
        s.error().as_deref(),
        Some("No se pudo leer GitHub: HTTP 502")
    );
}

#[test]
fn the_tasks_tab_says_when_core_is_not_reached() {
    let mut s = Session::new();
    s.finish(
        Loaded {
            gh: read(&Fake::ok(), "/r"),
            tasks: None,
        },
        1_000,
    );
    s.tab = Tab::Tasks;
    assert_eq!(s.error().as_deref(), Some("No se puede conectar con aval"));
    s.tab = Tab::Issues;
    assert_eq!(s.error(), None);
}
