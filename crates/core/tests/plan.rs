use aval_desktop_core::plan::*;

const SAMPLE: &str = "\
# Enviar la revision

Intro text that is not an item.

- [x] **T1** Add review state
  crates/core · 4 tests
  second detail line
- [X] T2 Map hunks to rows
- [ ] **T3**   Keys j, k and c
- [ ] not an item, no id
- [ ] **T12** Docs
";

fn items() -> Vec<Item> {
    parse(SAMPLE)
}

#[test]
fn parses_items_with_bold_ids_and_detail_lines() {
    let got = items();
    let ids: Vec<&str> = got.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["T1", "T2", "T3", "T12"]);
    assert!(got[0].done && got[1].done && !got[2].done);
    assert_eq!(got[0].title, "Add review state");
    assert_eq!(got[2].title, "Keys j, k and c");
    assert_eq!(
        got[0].detail,
        ["crates/core · 4 tests", "second detail line"]
    );
    assert!(got[1].detail.is_empty());
}

#[test]
fn id_must_end_at_a_word_boundary() {
    assert!(parse("- [ ] T5x nope\n- [ ] T\n").is_empty());
}

#[test]
fn progress_counts_done_of_total() {
    assert_eq!(progress(&items()), (2, 4));
    assert_eq!(progress(&[]), (0, 0));
}

fn run(file: &str, item: &str, state: RunState) -> Run {
    Run {
        file: file.into(),
        item: item.into(),
        state,
        branch: "review-send".into(),
        tests: None,
    }
}

fn file(path: &str, modified: u64, unchecked: bool) -> PlanFile {
    PlanFile {
        path: path.into(),
        modified,
        unchecked,
    }
}

#[test]
fn picks_file_with_active_run() {
    let files = [
        file("/r/odd/tasks/a.md", 10, true),
        file("/r/odd/tasks/b.md", 5, true),
    ];
    let runs = [
        run("odd/tasks/b.md", "T1", RunState::Done),
        run("/r/odd/tasks/b.md", "T2", RunState::Running),
    ];
    assert_eq!(pick_file(&files, &runs), Some(1));
    let finished = [run("/r/odd/tasks/b.md", "T2", RunState::Stopped)];
    assert_eq!(pick_file(&files, &finished), Some(0));
}

#[test]
fn falls_back_to_latest_with_unchecked() {
    let files = [
        file("/r/odd/tasks/a.md", 10, false),
        file("/r/odd/tasks/b.md", 5, true),
        file("/r/odd/tasks/c.md", 7, true),
    ];
    assert_eq!(pick_file(&files, &[]), Some(2));
    assert_eq!(pick_file(&files[..1], &[]), None);
    assert_eq!(pick_file(&[], &[]), None);
}

#[test]
fn merge_shows_done_running_and_todo() {
    let runs = [run("x.md", "T3", RunState::Running)];
    let rows = merge(&items(), &runs);
    assert_eq!(rows[0].status, Status::Done);
    assert_eq!(rows[2].status, Status::Run(RunState::Running));
    assert_eq!(rows[3].status, Status::Todo);
    assert_eq!(running(&rows), Some(2));
    // A done box wins over a stale run.
    let stale = [run("x.md", "T1", RunState::Running)];
    assert_eq!(merge(&items(), &stale)[0].status, Status::Done);
}

#[test]
fn commit_is_matched_by_task_id_newest_first() {
    let log = [
        Commit {
            hash: "bbb".into(),
            subject: "feat(core): T2 map rows".into(),
        },
        Commit {
            hash: "aaa".into(),
            subject: "feat(core): T1 state".into(),
        },
        Commit {
            hash: "old".into(),
            subject: "fix: T1 again".into(),
        },
    ];
    assert_eq!(commit_for("T1", &log).map(|c| c.hash.as_str()), Some("aaa"));
    assert_eq!(commit_for("T3", &log), None);
    // T1 must not match T12.
    assert_eq!(
        commit_for(
            "T1",
            &[Commit {
                hash: "x".into(),
                subject: "T12 docs".into()
            }]
        ),
        None
    );
}

fn model(runs: &[Run]) -> Model {
    let log = [Commit {
        hash: "aaa".into(),
        subject: "feat: T1 state".into(),
    }];
    Model::new(
        "review-send.md",
        &format!("# Enviar\n{SAMPLE}"),
        runs,
        &log,
        "review-send",
    )
}

#[test]
fn the_title_is_the_first_heading() {
    assert_eq!(model(&[]).title, "Enviar");
    assert_eq!(
        Model::new("x.md", "- [ ] **T1** a\n", &[], &[], "b").title,
        "x"
    );
}

#[test]
fn summary_names_done_of_total_and_the_running_task() {
    let running = [run("x.md", "T3", RunState::Running)];
    assert_eq!(
        model(&running).summary(),
        "2 de 4 tareas terminadas · la tarea 3 está en marcha"
    );
    assert_eq!(model(&[]).summary(), "2 de 4 tareas terminadas");
    let done = Model::new("x.md", "- [x] **T1** a\n- [x] **T2** b\n", &[], &[], "b");
    assert_eq!(done.summary(), "Las 2 tareas, terminadas");
    assert_eq!(model(&[]).chip(), "Tareas 2/4");
}

#[test]
fn a_done_row_shows_the_hash_of_its_commit() {
    let m = model(&[]);
    assert_eq!(m.hash(&m.rows[0]), Some("aaa"));
    assert_eq!(m.hash(&m.rows[1]), None);
    assert_eq!(m.hash(&m.rows[2]), None);
}

#[test]
fn a_row_carries_the_tests_of_the_newest_run_on_its_item() {
    let tests = |passed, total| Some(Tests { passed, total });
    let mut old = run("odd/tasks/a.md", "T3", RunState::Stopped);
    old.tests = tests(1, 2);
    let mut new = run("odd/tasks/a.md", "T3", RunState::Running);
    new.tests = tests(6, 9);
    let rows = merge(
        &items(),
        &[old, new, run("odd/tasks/a.md", "T12", RunState::Done)],
    );
    let got: Vec<_> = rows.iter().map(|r| r.tests).collect();
    assert_eq!(got, [None, None, tests(6, 9), None]);
    assert_eq!(
        Tests {
            passed: 6,
            total: 9
        }
        .to_string(),
        "6/9"
    );
}
