//! What the board shows: the load state, the tab and the data. No GPUI.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::kanban::{Board, Tab, Task};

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

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}
