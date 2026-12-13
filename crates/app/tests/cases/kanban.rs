//! Host cases for the kanban board: it opens over the panes, reads GitHub
//! through `gh`, asks before a move and writes only after the confirm. A fake
//! `gh`, never the real binary.

use super::*;
use aval_desktop::features::kanban::gh::{Gh, GhError};
use aval_desktop_core::kanban::Column;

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
        Some((
            true,
            "#21 pasó a En curso. GitHub, actualizado.".to_string()
        ))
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
