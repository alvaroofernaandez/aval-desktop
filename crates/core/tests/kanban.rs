use aval_desktop_core::agents::{Entry, Roster, State};
use aval_desktop_core::kanban::*;

const T0: u64 = 1_000_000;

fn issue(number: u32, labels: &[&str], closed: bool) -> Issue {
    Issue {
        number,
        title: format!("issue {number}"),
        labels: labels.iter().map(|l| l.to_string()).collect(),
        closed,
        pr: None,
    }
}

fn task(name: &str, terminal: Option<&str>) -> Task {
    Task {
        name: name.into(),
        branch: format!("task/{name}"),
        terminal: terminal.map(str::to_string),
        issue: None,
        closed: false,
        tests: None,
    }
}

fn agent(terminal: &str, state: State, ago: u64) -> Entry {
    Entry {
        terminal: terminal.into(),
        state,
        since: T0 - ago,
        spend_usd: None,
        prompt: None,
        exit_code: None,
    }
}

fn pr(number: u32, branch: &str) -> Pr {
    Pr {
        number,
        branch: branch.into(),
        open: true,
    }
}

fn column_of(board: &Board, tab: Tab, roster: &Roster, which: Column) -> Vec<String> {
    let columns = board.columns(tab, roster, T0);
    let view = columns.iter().find(|c| c.column == which).unwrap();
    view.cards.iter().map(|c| c.title.clone()).collect()
}

#[test]
fn open_issue_with_review_label_is_in_review() {
    assert_eq!(
        issue_column(&issue(12, &["status:review"], false)),
        Column::Review
    );
}

#[test]
fn the_other_labels_follow_the_rule() {
    assert_eq!(
        issue_column(&issue(1, &["status:in-progress"], false)),
        Column::Doing
    );
    assert_eq!(issue_column(&issue(2, &["bug"], false)), Column::Todo);
    assert_eq!(issue_column(&issue(3, &[], false)), Column::Todo);
}

#[test]
fn closed_issue_is_done() {
    assert_eq!(
        issue_column(&issue(4, &["status:review"], true)),
        Column::Done
    );
}

#[test]
fn agent_state_moves_task_card() {
    let board = Board {
        tasks: vec![task("deck", Some("t1"))],
        prs: vec![pr(35, "task/deck")],
        ..Board::default()
    };
    let mut roster = Roster::from_snapshot(vec![agent("t1", State::Working, 720)]);
    assert_eq!(
        column_of(&board, Tab::Tasks, &roster, Column::Doing),
        ["deck"]
    );
    roster.apply_state("t1", State::Blocked, T0, None, None);
    let doing = board.columns(Tab::Tasks, &roster, T0);
    assert_eq!(doing[1].cards[0].status.as_deref(), Some("Te espera"));
    assert!(doing[1].cards[0].waiting);
    roster.apply_state("t1", State::Done, T0, None, None);
    assert_eq!(
        column_of(&board, Tab::Tasks, &roster, Column::Review),
        ["deck"]
    );
    assert!(column_of(&board, Tab::Tasks, &roster, Column::Doing).is_empty());
}

#[test]
fn a_working_card_shows_state_and_age() {
    let board = Board {
        tasks: vec![task("deck", Some("t1"))],
        ..Board::default()
    };
    let roster = Roster::from_snapshot(vec![agent("t1", State::Working, 720)]);
    let columns = board.columns(Tab::Tasks, &roster, T0);
    assert_eq!(
        columns[1].cards[0].status.as_deref(),
        Some("Trabajando · 12 min")
    );
}

#[test]
fn task_columns_for_the_other_states() {
    let working = Some(State::Error);
    assert_eq!(task_column(&task("a", None), None, false), Column::Todo);
    assert_eq!(task_column(&task("a", None), working, false), Column::Doing);
    assert_eq!(
        task_column(&task("a", None), Some(State::Done), false),
        Column::Doing
    );
    assert_eq!(
        task_column(&task("a", None), Some(State::Idle), false),
        Column::Todo
    );
    let mut closed = task("a", None);
    closed.closed = true;
    assert_eq!(task_column(&closed, Some(State::Done), true), Column::Done);
}

#[test]
fn the_four_columns_come_titled_and_in_order() {
    let board = Board {
        issues: vec![issue(21, &[], false), issue(12, &["status:review"], false)],
        ..Board::default()
    };
    let columns = board.columns(Tab::Issues, &Roster::default(), T0);
    let titles: Vec<_> = columns.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Por hacer", "En curso", "Revisión", "Terminado"]);
    assert_eq!(columns[0].cards[0].number, Some(21));
    assert_eq!(columns[2].cards[0].number, Some(12));
    assert_eq!(board.count(Tab::Issues), 2);
    assert_eq!(board.count(Tab::Tasks), 0);
}

#[test]
fn gh_issue_json_is_read() {
    let json = r##"[
      {"number": 12, "title": "Panel de decks", "state": "CLOSED",
       "labels": [{"name": "status:review"}, {"name": "area:decks"}],
       "closedByPullRequestsReferences": [{"number": 35}]},
      {"number": 21, "title": "Paletas del terminal", "state": "OPEN",
       "labels": [], "closedByPullRequestsReferences": []}
    ]"##;
    let issues = parse_issues(json).unwrap();
    assert_eq!(issues.len(), 2);
    assert_eq!(issues[0].number, 12);
    assert!(issues[0].closed);
    assert_eq!(issues[0].labels, ["status:review", "area:decks"]);
    assert_eq!(issues[0].pr, Some(35));
    assert!(!issues[1].closed);
    assert_eq!(issues[1].pr, None);
    assert!(parse_issues("not json").is_err());
}

#[test]
fn gh_pr_json_is_read() {
    let json =
        r#"[{"number": 35, "headRefName": "task/deck", "state": "OPEN", "statusCheckRollup": []}]"#;
    assert_eq!(parse_prs(json).unwrap(), [pr(35, "task/deck")]);
}

#[test]
fn a_run_file_gives_branch_and_terminal() {
    let json = r#"{"id": "r1", "file": "odd/tasks/x.md", "item": "T1", "path": "/w/x",
        "branch": "task/deck", "terminal": "t1", "state": "running", "started": "2026-12-10T10:00:00Z"}"#;
    assert_eq!(
        parse_run(json),
        Some(RunRef {
            branch: "task/deck".into(),
            terminal: "t1".into(),
            tests: None,
            started: "2026-12-10T10:00:00Z".into()
        })
    );
    assert_eq!(parse_run(r#"{"branch": "b"}"#), None);
    assert_eq!(parse_run("nope"), None);
}

fn doing_issue() -> Issue {
    issue(12, &["status:in-progress", "area:decks"], false)
}

#[test]
fn move_to_review_plans_label_swap() {
    let plan = plan_move(&doing_issue(), Column::Review, Some(35)).unwrap();
    assert_eq!(plan.remove, ["status:in-progress"]);
    assert_eq!(plan.add, ["status:review"]);
    assert_eq!(plan.link_pr, Some(35));
    assert_eq!(plan.title(), "Mover #12 a Revisión");
    assert_eq!(
        plan.lines(),
        [
            "- quitar etiqueta status:in-progress",
            "+ añadir etiqueta status:review",
            "+ enlazar PR #35"
        ]
    );
    assert_eq!(
        plan.done_line(),
        "#12 pasó a Revisión. GitHub, actualizado."
    );
}

#[test]
fn the_write_is_gh_issue_edit_plus_a_pr_link() {
    let plan = plan_move(&doing_issue(), Column::Review, Some(35)).unwrap();
    assert_eq!(
        plan.gh_calls(),
        [
            vec![
                "issue",
                "edit",
                "12",
                "--remove-label",
                "status:in-progress",
                "--add-label",
                "status:review"
            ],
            vec!["issue", "comment", "12", "--body", "Pull request: #35"],
        ]
    );
    let plain = plan_move(&issue(5, &[], false), Column::Doing, None).unwrap();
    assert_eq!(plain.remove, Vec::<String>::new());
    assert_eq!(plain.lines(), ["+ añadir etiqueta status:in-progress"]);
    assert_eq!(plain.gh_calls().len(), 1, "no PR, no comment");
}

#[test]
fn moving_back_to_todo_only_removes_the_label() {
    let plan = plan_move(&issue(7, &["status:review"], false), Column::Todo, None).unwrap();
    assert_eq!(plan.remove, ["status:review"]);
    assert!(plan.add.is_empty());
}

#[test]
fn done_is_never_offered_and_a_closed_issue_does_not_move() {
    assert_eq!(plan_move(&doing_issue(), Column::Done, None), None);
    assert_eq!(plan_move(&issue(1, &[], true), Column::Todo, None), None);
    assert_eq!(plan_move(&doing_issue(), Column::Doing, None), None);
}

#[test]
fn a_step_skips_nothing_and_stops_before_done() {
    assert_eq!(neighbor(Column::Todo, 1), Some(Column::Doing));
    assert_eq!(neighbor(Column::Doing, -1), Some(Column::Todo));
    assert_eq!(neighbor(Column::Todo, -1), None);
    assert_eq!(
        neighbor(Column::Review, 1),
        None,
        "Terminado is not offered"
    );
    assert_eq!(neighbor(Column::Done, -1), None);
}

#[test]
fn dragging_a_queued_card_to_working_starts_its_agent() {
    let queued = issue(13, &[], false);
    let to_doing = plan_move(&queued, Column::Doing, None).unwrap();
    assert!(to_doing.starts_agent());
    let to_review = plan_move(&doing_issue(), Column::Review, None).unwrap();
    assert!(
        !to_review.starts_agent(),
        "only Por hacer to En curso starts one"
    );
    let back = plan_move(&doing_issue(), Column::Todo, None).unwrap();
    assert!(!back.starts_agent());
    let review_to_doing =
        plan_move(&issue(2, &["status:review"], false), Column::Doing, None).unwrap();
    assert!(!review_to_doing.starts_agent());
    assert_eq!(task_name(13), "issue-13");
}

#[test]
fn a_task_card_carries_the_tests_of_its_run() {
    use aval_desktop_core::plan::Tests;
    let mut t = task("deck", Some("t1"));
    t.tests = Some(Tests {
        passed: 6,
        total: 9,
    });
    let board = Board {
        tasks: vec![t],
        ..Board::default()
    };
    let columns = board.columns(Tab::Tasks, &Roster::default(), T0);
    let card = columns.iter().flat_map(|c| &c.cards).next().unwrap();
    assert_eq!(card.tests.map(|t| t.to_string()), Some("6/9".to_string()));
}
