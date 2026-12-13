//! Host cases for the kanban board: it opens over the panes, reads GitHub
//! through `gh` and closes on Esc. A fake `gh`, never the real binary.

use super::*;
use aval_desktop::features::kanban::gh::{Gh, GhError};

/// A `gh` that answers one issue and no pull request, and counts its calls.
struct Fake(Arc<Mutex<usize>>);

impl Gh for Fake {
    fn run(&self, _: &str, args: &[&str]) -> Result<String, GhError> {
        *self.0.lock().unwrap() += 1;
        Ok(match args[0] {
            "issue" => {
                r#"[{"number": 21, "title": "Paletas del terminal", "state": "OPEN",
                "labels": [], "closedByPullRequestsReferences": []}]"#
            }
            _ => "[]",
        }
        .to_string())
    }
}

/// `kanban.open` shows the board with the issues `gh` lists; Esc closes it.
pub fn the_board_opens_with_the_issues_of_gh_and_esc_closes_it() {
    let (mut cx, window, frame) = open();
    let calls = Arc::new(Mutex::new(0));
    frame.update(&mut cx, |v, _| {
        v.set_kanban_gh(Arc::new(Fake(calls.clone())))
    });
    assert_eq!(frame.read_with(&cx, |v, cx| v.kanban_state(cx)), None);
    act(&mut cx, window, "kanban.open");
    cx.run_until_parked();
    assert_eq!(
        frame.read_with(&cx, |v, cx| v.kanban_state(cx)),
        Some((false, 1))
    );
    assert_eq!(*calls.lock().unwrap(), 2, "one `issue list`, one `pr list`");
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(frame.read_with(&cx, |v, cx| v.kanban_state(cx)), None);
}
