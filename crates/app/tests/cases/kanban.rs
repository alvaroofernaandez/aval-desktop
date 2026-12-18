//! Host cases for the kanban board: it opens over the panes, reads GitHub
//! through `gh`, asks before a move and writes only after the confirm. A fake
//! `gh`, never the real binary.

use super::*;
use aval_desktop::features::kanban::gh::{Gh, GhError};
use aval_desktop::features::kanban::tasks;
use aval_desktop_core::agents::Roster;
use aval_desktop_core::kanban::{Board, Column, Tab, Task};

/// A `gh` with one issue, #21; an `issue edit` that adds `status:in-progress`
/// changes what the next `issue list` says, as GitHub would. Records every call.
struct Fake {
    calls: Arc<Mutex<Vec<String>>>,
    in_progress: Mutex<bool>,
    fail_edit: bool,
}

fn fake(fail_edit: bool) -> (Arc<Fake>, Arc<Mutex<Vec<String>>>) {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let gh = Fake {
        calls: calls.clone(),
        in_progress: Mutex::new(false),
        fail_edit,
    };
    (Arc::new(gh), calls)
}

impl Gh for Fake {
    fn run(&self, _: &str, args: &[&str]) -> Result<String, GhError> {
        self.calls.lock().unwrap().push(args.join(" "));
        match args[..2] {
            ["issue", "list"] => {
                let label = if *self.in_progress.lock().unwrap() {
                    r#"{"name": "status:in-progress"}"#
                } else {
                    ""
                };
                Ok(format!(
                    r#"[{{"number": 21, "title": "Paletas del terminal", "state": "OPEN",
                    "labels": [{label}], "closedByPullRequestsReferences": []}}]"#
                ))
            }
            ["issue", "edit"] if self.fail_edit => Err(GhError::Failed("HTTP 403".into())),
            ["issue", "edit"] => {
                *self.in_progress.lock().unwrap() = true;
                Ok(String::new())
            }
            _ => Ok("[]".to_string()),
        }
    }
}

fn open_board(
    gh: Arc<Fake>,
) -> (
    VisualTestAppContext,
    WindowHandle<FrameView>,
    Entity<FrameView>,
) {
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_kanban_gh(gh));
    act(&mut cx, window, "kanban.open");
    cx.run_until_parked();
    (cx, window, frame)
}

fn keys(cx: &mut VisualTestAppContext, window: WindowHandle<FrameView>, text: &str) {
    cx.simulate_keystrokes(window.into(), text);
    cx.run_until_parked();
}

fn column(frame: &Entity<FrameView>, cx: &VisualTestAppContext) -> Option<Column> {
    frame.read_with(cx, |v, cx| v.kanban_column(21, cx))
}

fn edits(calls: &Arc<Mutex<Vec<String>>>) -> usize {
    let calls = calls.lock().unwrap();
    calls.iter().filter(|c| c.starts_with("issue edit")).count()
}

/// `kanban.open` shows the board with the issues `gh` lists; Esc closes it.
pub fn the_board_opens_with_the_issues_of_gh_and_esc_closes_it() {
    let (gh, calls) = fake(false);
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| v.set_kanban_gh(gh));
    assert_eq!(frame.read_with(&cx, |v, cx| v.kanban_state(cx)), None);
    act(&mut cx, window, "kanban.open");
    cx.run_until_parked();
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.kanban_state(cx)),
        Some((false, 1))
    );
    assert_eq!(
        calls.lock().unwrap().len(),
        2,
        "one `issue list`, one `pr list`"
    );
    keys(&mut cx, window, "escape");
    assert_eq!(frame.read_with(&cx, |v, cx| v.kanban_state(cx)), None);
}

/// ← then Enter asks first; Esc cancels and nothing is written; Enter on the
/// confirm writes, and the board reads GitHub again.
pub fn a_keyboard_move_asks_first_and_writes_only_after_the_confirm() {
    let (gh, calls) = fake(false);
    let (mut cx, window, frame) = open_board(gh);
    assert_eq!(column(&frame, &cx), Some(Column::Todo));
    keys(&mut cx, window, "down right enter");
    assert_eq!(
        frame
            .read_with(&cx, |v, cx| v.kanban_pending(cx))
            .as_deref(),
        Some("Mover #21 a En curso")
    );
    assert_eq!(edits(&calls), 0, "nothing is written before the confirm");
    keys(&mut cx, window, "escape");
    assert_eq!(frame.read_with(&cx, |v, cx| v.kanban_pending(cx)), None);
    assert!(
        frame.read_with(&cx, |v, cx| v.kanban_state(cx)).is_some(),
        "Esc only cancelled"
    );
    assert_eq!(edits(&calls), 0);

    keys(&mut cx, window, "right enter enter");
    assert_eq!(edits(&calls), 1);
    assert!(
        calls
            .lock()
            .unwrap()
            .contains(&"issue edit 21 --add-label status:in-progress".to_string())
    );
    assert_eq!(column(&frame, &cx), Some(Column::Doing));
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.kanban_notice(cx)),
        // GitHub was written; this window has no core, so the agent did not start.
        Some((false, "No se pudo iniciar el agente".to_string()))
    );
}

/// A drop asks the same question as the keys do.
pub fn a_drop_on_a_column_asks_the_same_question() {
    let (gh, calls) = fake(false);
    let (mut cx, _, frame) = open_board(gh);
    frame.update(&mut cx, |v, cx| v.kanban_drop(21, Column::Doing, cx));
    assert_eq!(
        frame
            .read_with(&cx, |v, cx| v.kanban_pending(cx))
            .as_deref(),
        Some("Mover #21 a En curso")
    );
    assert_eq!(edits(&calls), 0);
}

/// A failed `gh issue edit` leaves the card where it was and shows the error.
pub fn a_failed_write_puts_the_card_back_and_says_why() {
    let (gh, calls) = fake(true);
    let (mut cx, window, frame) = open_board(gh);
    keys(&mut cx, window, "down right enter enter");
    assert_eq!(edits(&calls), 1, "the write was tried");
    assert_eq!(column(&frame, &cx), Some(Column::Todo));
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.kanban_notice(cx)),
        Some((false, "No se pudo actualizar GitHub".to_string()))
    );
}

const HELLO: &str = r#"
{"recv": {"id": "@hello", "method": "hello", "params": {"version": 1}}}
{"send": {"id": "@hello", "result": {"version": 1}}}
"#;
const TASK_LS: &str = r#"
{"recv": {"id": "@ls", "method": "task.ls"}}
{"send": {"id": "@ls", "result": []}}
"#;
const START: &str = r#"
{"recv": {"id": "@new", "method": "task.new", "params": {"name": "issue-21"}}}
{"send": {"id": "@new", "result": {"name": "issue-21", "path": "/wt/issue-21", "branch": "issue-21", "port": 3100, "workspace": "w1"}}}
{"recv": {"id": "@run", "method": "run", "params": {"command": ["claude"], "cwd": "/wt/issue-21", "workspace": "w1"}}}
{"send": {"id": "@run", "result": {"id": "t9"}}}
"#;

/// Dragging a queued card to "En curso" and confirming writes the label and
/// then starts the agent through core: `task.new`, then `run`.
pub fn confirming_a_queued_card_in_working_starts_its_agent_through_core() {
    use aval_desktop_protocol::fake::{FakeCore, Script};
    let script = |name: &str, body: &str| Script::parse(name, &format!("{HELLO}{body}")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(
        dir.path(),
        vec![
            script("open", TASK_LS),
            script("start", START),
            script("again", TASK_LS),
        ],
    )
    .unwrap();
    let (gh, calls) = fake(false);
    let (mut cx, window, frame) = open();
    frame.update(&mut cx, |v, _| {
        v.set_kanban_gh(gh);
        v.set_review_socket(core.socket().to_path_buf());
    });
    act(&mut cx, window, "kanban.open");
    cx.run_until_parked();
    keys(&mut cx, window, "down right enter enter");
    cx.run_until_parked();
    assert_eq!(edits(&calls), 1);
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(core.finish(), Ok(()), "core saw task.new and run, in order");
}

/// A click on the confirm's scrim must not take the keys from it: Esc still cancels (#220).
pub fn esc_cancels_the_confirm_after_a_click_on_its_scrim() {
    let (gh, _) = fake(false);
    let (mut cx, window, frame) = open_board(gh);
    keys(&mut cx, window, "down right enter");
    assert!(frame.read_with(&cx, |v, cx| v.kanban_pending(cx)).is_some());
    super::overlays::click_scrim_then_esc(&mut cx, window, (700., 120.));
    assert_eq!(frame.read_with(&cx, |v, cx| v.kanban_pending(cx)), None);
}

const TASK: &str = r#"[{"name": "issue-21", "path": "/wt/issue-21", "branch": "issue-21", "port": 3100, "workspace": "w1"}]"#;
const RUN: &str = r#"{"id": "r1", "file": "odd/tasks/a.md", "item": "T1", "path": "/wt/issue-21", "branch": "issue-21", "terminal": "t7", "state": "running", "started": "2026-12-18T10:00:00Z", "tests": {"passed": 6, "total": 9}}"#;

/// The first card of the task tab after `load` against a core that follows `script`.
fn loaded_card(script: String, runs_dir: Option<&std::path::Path>) -> (Task, FakeCoreEnd) {
    use aval_desktop_protocol::fake::{FakeCore, Script};
    let dir = tempfile::tempdir().unwrap();
    let core = FakeCore::serve(dir.path(), vec![Script::parse("tasks", &script).unwrap()]).unwrap();
    let mut tasks = tasks::load(core.socket(), "/repo", runs_dir).expect("core answers");
    (tasks.remove(0), FakeCoreEnd(core.finish()))
}

struct FakeCoreEnd(Result<(), String>);

fn task_ls(methods: &str, runs: &str) -> String {
    format!(
        r#"{{"recv": {{"id": "@h", "method": "hello"}}}}
{{"send": {{"id": "@h", "result": {{"version": 1, "methods": {methods}}}}}}}
{{"recv": {{"id": "@ls", "method": "task.ls"}}}}
{{"send": {{"id": "@ls", "result": {TASK}}}}}
{runs}"#
    )
}

/// A core that lists `runs.ls` gives the card its terminal and `6/9`.
pub fn a_task_card_takes_terminal_and_tests_from_core_runs() {
    let runs = format!(
        r#"{{"recv": {{"id": "@r", "method": "runs.ls", "params": {{}}}}}}
{{"send": {{"id": "@r", "result": [{RUN}]}}}}"#
    );
    let (task, end) = loaded_card(task_ls(r#"["hello", "task.ls", "runs.ls"]"#, &runs), None);
    assert_eq!(end.0, Ok(()), "core saw task.ls, then runs.ls");
    assert_eq!(task.terminal.as_deref(), Some("t7"));
    let board = Board {
        tasks: vec![task],
        ..Board::default()
    };
    let columns = board.columns(Tab::Tasks, &Roster::default(), 0);
    let card = columns.iter().flat_map(|c| &c.cards).next().unwrap();
    assert_eq!(card.tests.map(|t| t.to_string()), Some("6/9".to_string()));
}

/// A core without `runs.ls` in hello is not asked; the run files give the terminal.
pub fn a_core_without_runs_ls_leaves_the_terminal_to_the_run_files() {
    let files = tempfile::tempdir().unwrap();
    std::fs::write(files.path().join("r1.json"), RUN).unwrap();
    let (task, end) = loaded_card(task_ls(r#"["hello", "task.ls"]"#, ""), Some(files.path()));
    assert_eq!(end.0, Ok(()), "no runs.ls step in the script");
    assert_eq!(task.terminal.as_deref(), Some("t7"));
    assert_eq!(task.tests, None);
}

/// The run files come oldest first whatever order the folder lists them in:
/// the last run of each branch is its newest. Names run against the times so
/// that a listing sorted by name, either way, gets one branch wrong.
pub fn the_run_files_are_read_oldest_first_whatever_the_folder_order() {
    let dir = tempfile::tempdir().unwrap();
    let write = |name: &str, branch: &str, terminal: &str, started: &str| {
        let json = format!(
            r#"{{"id": "{name}", "file": "f.md", "item": "T1", "path": "/p", "branch": "{branch}", "terminal": "{terminal}", "state": "done", "started": "{started}"}}"#
        );
        std::fs::write(dir.path().join(format!("{name}.json")), json).unwrap();
    };
    write("1", "a", "a-old", "2026-12-18T09:00:00Z");
    write("2", "a", "a-new", "2026-12-18T10:00:00Z");
    write("3", "b", "b-new", "2026-12-18T10:00:00Z");
    write("4", "b", "b-old", "2026-12-18T09:00:00Z");
    let runs = tasks::runs(dir.path());
    let last = |branch: &str| {
        runs.iter()
            .rfind(|r| r.branch == branch)
            .map(|r| r.terminal.clone())
    };
    assert_eq!(last("a").as_deref(), Some("a-new"));
    assert_eq!(last("b").as_deref(), Some("b-new"));
}
