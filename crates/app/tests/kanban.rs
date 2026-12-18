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
            tests: None,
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

mod moves {
    use super::*;
    use aval_desktop::features::kanban::gh::write;
    use aval_desktop_core::kanban::Pr;

    /// Records every call; fails the ones that edit when told to.
    struct Writer {
        calls: Mutex<Vec<String>>,
        fail: Option<GhError>,
    }

    impl Gh for Writer {
        fn run(&self, _: &str, args: &[&str]) -> Result<String, GhError> {
            self.calls.lock().unwrap().push(args.join(" "));
            match &self.fail {
                Some(err) => Err(err.clone()),
                None => Ok(String::new()),
            }
        }
    }

    fn writer(fail: Option<GhError>) -> Writer {
        Writer {
            calls: Mutex::new(Vec::new()),
            fail,
        }
    }

    /// Issue #13 in "En curso", loaded.
    fn board() -> Session {
        let mut s = Session::new();
        s.finish(loaded(read(&Fake::ok(), "/r")), 1_000);
        s
    }

    #[test]
    fn confirm_modal_blocks_write_until_confirmed() {
        let gh = writer(None);
        let mut s = board();
        assert!(s.request(13, Column::Review));
        assert_eq!(s.pending().unwrap().title(), "Mover #13 a Revisión");
        assert_eq!(s.pending().unwrap().to, Column::Review);
        assert!(
            gh.calls.lock().unwrap().is_empty(),
            "nothing is written yet"
        );
        // The card has not moved either.
        let columns = s.board.columns(Tab::Issues, &Default::default(), 1_000);
        assert_eq!(columns[1].cards[0].number, Some(13));
        s.cancel();
        assert!(s.pending().is_none());
        assert!(
            s.confirm().is_none(),
            "a cancelled move cannot be confirmed"
        );
        assert!(gh.calls.lock().unwrap().is_empty());

        s.request(13, Column::Review);
        let plan = s.confirm().unwrap();
        write(&gh, "/r", &plan).unwrap();
        s.written(Ok(()));
        assert_eq!(
            *gh.calls.lock().unwrap(),
            ["issue edit 13 --remove-label status:in-progress --add-label status:review"]
        );
        let columns = s.board.columns(Tab::Issues, &Default::default(), 1_000);
        assert_eq!(columns[2].cards[0].number, Some(13), "the card moved");
        assert_eq!(
            s.notice().map(|n| (n.ok, n.text.as_str())),
            Some((true, "#13 pasó a Revisión. GitHub, actualizado."))
        );
    }

    #[test]
    fn failed_gh_restores_card() {
        let gh = writer(Some(GhError::Failed("HTTP 403".into())));
        let mut s = board();
        s.request(13, Column::Review);
        let plan = s.confirm().unwrap();
        let columns = s.board.columns(Tab::Issues, &Default::default(), 1_000);
        assert_eq!(
            columns[2].cards[0].number,
            Some(13),
            "it moves while it writes"
        );
        let result = write(&gh, "/r", &plan);
        assert_eq!(result, Err(GhError::Failed("HTTP 403".into())));
        s.written(result);
        let columns = s.board.columns(Tab::Issues, &Default::default(), 1_000);
        assert_eq!(columns[1].cards[0].number, Some(13), "the card goes back");
        let notice = s.notice().unwrap();
        assert!(!notice.ok);
        assert_eq!(notice.text, "No se pudo actualizar GitHub");
        assert_eq!(notice.detail.as_deref(), Some("HTTP 403"));
    }

    #[test]
    fn keyboard_move_matches_drag() {
        let mut dragged = board();
        let mut keyed = board();
        assert!(dragged.request(13, Column::Review));
        assert!(keyed.request_step(13, 1));
        assert_eq!(dragged.pending(), keyed.pending());
        let mut back = board();
        assert!(back.request_step(13, -1));
        assert_eq!(back.pending().unwrap().to, Column::Todo);
        assert!(
            !board().request_step(21, -1),
            "left of Por hacer is nothing"
        );
        assert!(
            !board().request(13, Column::Done),
            "Terminado is not offered"
        );
    }

    #[test]
    fn a_known_pr_is_linked_when_the_issue_goes_to_review() {
        let mut s = board();
        s.board.tasks[0].issue = Some(13);
        s.board.prs = vec![Pr {
            number: 35,
            branch: "task/deck".into(),
            open: true,
        }];
        s.request(13, Column::Review);
        assert_eq!(s.pending().unwrap().link_pr, Some(35));
    }

    #[test]
    fn write_stops_at_the_first_failing_call() {
        let gh = writer(Some(GhError::Missing));
        let mut s = board();
        s.board.tasks[0].issue = Some(13);
        s.board.prs = vec![Pr {
            number: 35,
            branch: "task/deck".into(),
            open: true,
        }];
        s.request(13, Column::Review);
        let plan = s.confirm().unwrap();
        assert_eq!(write(&gh, "/r", &plan), Err(GhError::Missing));
        assert_eq!(
            gh.calls.lock().unwrap().len(),
            1,
            "no comment after a failed edit"
        );
    }
}

mod started {
    use super::*;

    /// A card whose agent could not start says why, and is not ok.
    #[test]
    fn a_failed_start_shows_its_error() {
        let mut s = Session::new();
        s.agent_started(Err("not a repository".into()));
        let n = s.notice().unwrap();
        assert!(!n.ok);
        assert_eq!(n.text, "No se pudo iniciar el agente");
        assert_eq!(n.detail.as_deref(), Some("not a repository"));
    }

    #[test]
    fn a_started_agent_leaves_the_notice_alone() {
        let mut s = Session::new();
        s.agent_started(Ok("t9".into()));
        assert!(s.notice().is_none());
    }
}
