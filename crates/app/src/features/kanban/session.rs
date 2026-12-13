//! What the board shows: the load state, the tab and the data. No GPUI.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::kanban::{
    Board, Column, MovePlan, Tab, Task, issue_column, neighbor, plan_move,
};

use super::gh::{Fetched, GhError};

/// Everything one load brings back; `tasks` is none when core was not reached.
pub struct Loaded {
    pub gh: Result<Fetched, GhError>,
    pub tasks: Option<Vec<Task>>,
}

pub struct Session {
    pub board: Board,
    pub tab: Tab,
    loading: bool,
    synced_at: Option<u64>,
    gh_error: Option<GhError>,
    core_down: bool,
    pending: Option<MovePlan>,
    /// The move being written, and the labels to put back if it fails.
    moved: Option<MovePlan>,
    undo: Option<(u32, Vec<String>)>,
    notice: Option<Notice>,
}

impl Session {
    /// A board that is loading for the first time.
    pub fn new() -> Self {
        Session {
            board: Board::default(),
            tab: Tab::Issues,
            loading: true,
            synced_at: None,
            gh_error: None,
            core_down: false,
            pending: None,
            moved: None,
            undo: None,
            notice: None,
        }
    }

    pub fn is_loading(&self) -> bool {
        self.loading
    }

    /// A sync starts: the board on screen stays until it answers.
    pub fn begin(&mut self) {
        self.loading = true;
    }

    /// A load answered at `now` (epoch seconds). A failed `gh` keeps the
    /// issues of the last good load.
    pub fn finish(&mut self, loaded: Loaded, now: u64) {
        self.loading = false;
        match loaded.gh {
            Ok(fetched) => {
                self.board.issues = fetched.issues;
                self.board.prs = fetched.prs;
                self.synced_at = Some(now);
                self.gh_error = None;
            }
            Err(err) => self.gh_error = Some(err),
        }
        self.core_down = loaded.tasks.is_none();
        if let Some(tasks) = loaded.tasks {
            self.board.tasks = tasks;
        }
    }

    /// The line under the header: "Sincronizado con GitHub hace 2 min".
    pub fn synced(&self, now: u64) -> Option<String> {
        let minutes = now.saturating_sub(self.synced_at?) / 60;
        Some(match minutes {
            0 => t("kanban.synced.now"),
            n => t_with("kanban.synced", &[("n", &n.to_string())]),
        })
    }

    /// The error line of the open tab, if any.
    pub fn error(&self) -> Option<String> {
        match (self.tab, &self.gh_error) {
            (Tab::Tasks, _) => self.core_down.then(|| t("core.state.unreachable")),
            (Tab::Issues, Some(GhError::Missing)) => Some(t("kanban.gh.missing")),
            (Tab::Issues, Some(GhError::Failed(line))) => {
                Some(t_with("kanban.read_failed", &[("line", line)]))
            }
            (Tab::Issues, None) => None,
        }
    }
}

/// The line a finished move leaves: the result, or why GitHub was not updated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub ok: bool,
    pub text: String,
    /// The `gh` error line of a failure.
    pub detail: Option<String>,
}

impl Session {
    /// Asks to move issue `number` to `to`: stages the confirm. False when the
    /// move is not offered. Nothing is written.
    pub fn request(&mut self, number: u32, to: Column) -> bool {
        let Some(issue) = self.board.issues.iter().find(|i| i.number == number) else {
            return false;
        };
        let pr = self.board.pr_for(number);
        self.pending = plan_move(issue, to, pr);
        self.notice = None;
        self.pending.is_some()
    }

    /// The same as a drag, from the keyboard: one column left or right.
    pub fn request_step(&mut self, number: u32, delta: i32) -> bool {
        let from = self
            .board
            .issues
            .iter()
            .find(|i| i.number == number)
            .map(issue_column);
        match from.and_then(|from| neighbor(from, delta)) {
            Some(to) => self.request(number, to),
            None => false,
        }
    }

    /// The move waiting for "Mover y actualizar".
    pub fn pending(&self) -> Option<&MovePlan> {
        self.pending.as_ref()
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    /// "Mover y actualizar": the card moves on screen and the plan is handed
    /// out to be written.
    pub fn confirm(&mut self) -> Option<MovePlan> {
        let plan = self.pending.take()?;
        let issue = self
            .board
            .issues
            .iter_mut()
            .find(|i| i.number == plan.number)?;
        self.undo = Some((plan.number, issue.labels.clone()));
        issue.labels.retain(|l| !plan.remove.contains(l));
        issue.labels.extend(plan.add.iter().cloned());
        self.moved = Some(plan.clone());
        Some(plan)
    }

    /// The write answered: a failure puts the card back.
    pub fn written(&mut self, result: Result<(), GhError>) {
        let undo = self.undo.take();
        let Some(plan) = self.moved.take() else {
            return;
        };
        self.notice = Some(match result {
            Ok(()) => Notice {
                ok: true,
                text: plan.done_line(),
                detail: None,
            },
            Err(err) => {
                if let Some((number, labels)) = undo
                    && let Some(issue) = self.board.issues.iter_mut().find(|i| i.number == number)
                {
                    issue.labels = labels;
                }
                Notice {
                    ok: false,
                    text: t("kanban.move.failed"),
                    detail: Some(match err {
                        GhError::Missing => t("kanban.gh.missing"),
                        GhError::Failed(line) => line,
                    }),
                }
            }
        });
    }

    /// The agent of a moved card answered. Only a failure says anything: a
    /// started agent shows as a working card when the board reads again.
    pub fn agent_started(&mut self, result: Result<String, String>) {
        if let Err(line) = result {
            self.notice = Some(Notice {
                ok: false,
                text: t("kanban.start.failed"),
                detail: Some(line),
            });
        }
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
