//! The kanban of agents (#13): GitHub issues and agent tasks in four columns.
//! Pure: the issues come from `gh` as text, agent states from the `Roster`.

use serde_json::Value;

use crate::agents::{Roster, State, age};
use crate::i18n::{t, t_with};
use crate::plan::Tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Todo,
    Doing,
    Review,
    Done,
}

pub const COLUMNS: [Column; 4] = [Column::Todo, Column::Doing, Column::Review, Column::Done];

/// An issue as `gh issue list` reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub number: u32,
    pub title: String,
    pub labels: Vec<String>,
    pub closed: bool,
    /// The first pull request that closes it.
    pub pr: Option<u32>,
}

/// A pull request as `gh pr list` reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pr {
    pub number: u32,
    pub branch: String,
    pub open: bool,
}

/// An agent task: a worktree of core, maybe with an agent in a terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub name: String,
    pub branch: String,
    /// The terminal of its agent, from the run file.
    pub terminal: Option<String>,
    /// The issue it works on, when known.
    pub issue: Option<u32>,
    pub closed: bool,
    /// The tests of its newest run, when core knows them.
    pub tests: Option<Tests>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Issues,
    Tasks,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardView {
    pub number: Option<u32>,
    pub title: String,
    /// "Trabajando · 12 min", "Te espera", "PR #35 abierto" or none.
    pub status: Option<String>,
    pub waiting: bool,
    pub tests: Option<Tests>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColumnView {
    pub column: Column,
    pub title: String,
    pub cards: Vec<CardView>,
}

#[derive(Clone, Debug, Default)]
pub struct Board {
    pub issues: Vec<Issue>,
    pub prs: Vec<Pr>,
    pub tasks: Vec<Task>,
}

impl Column {
    fn key(self) -> &'static str {
        match self {
            Column::Todo => "kanban.column.todo",
            Column::Doing => "kanban.column.doing",
            Column::Review => "kanban.column.review",
            Column::Done => "kanban.column.done",
        }
    }
}

/// Closed is done; `status:in-progress` and `status:review` pick their column;
/// any other open issue waits.
pub fn issue_column(issue: &Issue) -> Column {
    let has = |label: &str| issue.labels.iter().any(|l| l == label);
    if issue.closed {
        Column::Done
    } else if has("status:in-progress") {
        Column::Doing
    } else if has("status:review") {
        Column::Review
    } else {
        Column::Todo
    }
}

/// A task follows its agent: working, blocked or failed is in progress, done
/// with a pull request is in review, a closed issue is done. A task done
/// without a pull request stays in progress (assumption: the issue names
/// only the case with a PR).
pub fn task_column(task: &Task, state: Option<State>, has_pr: bool) -> Column {
    match state {
        _ if task.closed => Column::Done,
        Some(State::Working | State::Blocked | State::Error) => Column::Doing,
        Some(State::Done) if has_pr => Column::Review,
        Some(State::Done) => Column::Doing,
        Some(State::Idle) | None => Column::Todo,
    }
}

fn parse(json: &str) -> Result<Vec<Value>, String> {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Array(items)) => Ok(items),
        Ok(_) => Err("expected a JSON array".into()),
        Err(err) => Err(err.to_string()),
    }
}

fn number(item: &Value) -> Option<u32> {
    u32::try_from(item.get("number")?.as_u64()?).ok()
}

fn text(item: &Value, key: &str) -> Option<String> {
    Some(item.get(key)?.as_str()?.to_string())
}

/// The output of `gh issue list --json number,title,labels,state,closedByPullRequestsReferences`.
/// An entry without a number is skipped.
pub fn parse_issues(json: &str) -> Result<Vec<Issue>, String> {
    Ok(parse(json)?
        .iter()
        .filter_map(|item| {
            let labels = item.get("labels")?.as_array()?;
            Some(Issue {
                number: number(item)?,
                title: text(item, "title")?,
                labels: labels.iter().filter_map(|l| text(l, "name")).collect(),
                closed: text(item, "state")? == "CLOSED",
                pr: item
                    .get("closedByPullRequestsReferences")
                    .and_then(Value::as_array)
                    .and_then(|prs| prs.iter().find_map(number)),
            })
        })
        .collect())
}

/// The output of `gh pr list --json number,headRefName,state,statusCheckRollup`.
pub fn parse_prs(json: &str) -> Result<Vec<Pr>, String> {
    Ok(parse(json)?
        .iter()
        .filter_map(|item| {
            Some(Pr {
                number: number(item)?,
                branch: text(item, "headRefName")?,
                open: text(item, "state")? == "OPEN",
            })
        })
        .collect())
}

fn pr_text(number: u32) -> String {
    t_with("kanban.card.pr", &[("n", &number.to_string())])
}

impl Board {
    pub fn count(&self, tab: Tab) -> usize {
        match tab {
            Tab::Issues => self.issues.len(),
            Tab::Tasks => self.tasks.len(),
        }
    }

    /// The four columns of `tab`; agent tasks read their state from `roster`.
    pub fn columns(&self, tab: Tab, roster: &Roster, now: u64) -> Vec<ColumnView> {
        let mut cards: Vec<(Column, CardView)> = match tab {
            Tab::Issues => self
                .issues
                .iter()
                .map(|i| {
                    let card = CardView {
                        number: Some(i.number),
                        title: i.title.clone(),
                        status: i.pr.map(pr_text),
                        waiting: false,
                        tests: None,
                    };
                    (issue_column(i), card)
                })
                .collect(),
            Tab::Tasks => self
                .tasks
                .iter()
                .map(|t| self.task_card(t, roster, now))
                .collect(),
        };
        COLUMNS
            .iter()
            .map(|&column| ColumnView {
                column,
                title: t(column.key()),
                cards: cards
                    .extract_if(.., |(c, _)| *c == column)
                    .map(|(_, card)| card)
                    .collect(),
            })
            .collect()
    }

    /// The open pull request of a task that works on issue `number`.
    pub fn pr_for(&self, number: u32) -> Option<u32> {
        let task = self.tasks.iter().find(|t| t.issue == Some(number))?;
        let pr = self
            .prs
            .iter()
            .find(|p| p.open && p.branch == task.branch)?;
        Some(pr.number)
    }

    fn task_card(&self, task: &Task, roster: &Roster, now: u64) -> (Column, CardView) {
        let entry = task
            .terminal
            .as_deref()
            .and_then(|id| roster.entries().iter().find(|e| e.terminal == id));
        let pr = self.prs.iter().find(|p| p.open && p.branch == task.branch);
        let column = task_column(task, entry.map(|e| e.state), pr.is_some());
        let status = match entry.map(|e| (e.state, e)) {
            Some((State::Working, e)) => {
                Some(t_with("kanban.card.working", &[("age", &age(e, now))]))
            }
            Some((State::Blocked, _)) => Some(t("kanban.card.waits")),
            Some((State::Error, _)) => Some(t("agents.failed")),
            _ => pr.map(|p| pr_text(p.number)),
        };
        let card = CardView {
            number: task.issue,
            title: task.name.clone(),
            status,
            waiting: matches!(entry, Some(e) if e.state == State::Blocked),
            tests: task.tests,
        };
        (column, card)
    }
}

/// A run file of core (`<state>/aval/runs/<id>.json`): the task branch and
/// the terminal of its agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunRef {
    pub branch: String,
    pub terminal: String,
    /// From `runs.ls`; the run files do not carry it.
    pub tests: Option<Tests>,
    /// When the run started, as core wrote it (ISO 8601 sorts as text).
    pub started: String,
}

pub fn parse_run(json: &str) -> Option<RunRef> {
    let run: Value = serde_json::from_str(json).ok()?;
    Some(RunRef {
        branch: text(&run, "branch")?,
        terminal: text(&run, "terminal")?,
        tests: None,
        started: match run.get("started")? {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        },
    })
}

/// What moving an issue card changes on GitHub.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovePlan {
    pub number: u32,
    pub from: Column,
    pub to: Column,
    pub remove: Vec<String>,
    pub add: Vec<String>,
    /// A pull request to link in the issue, when one is known.
    pub link_pr: Option<u32>,
}

impl Column {
    /// The label an open issue carries in this column.
    fn label(self) -> Option<&'static str> {
        match self {
            Column::Doing => Some("status:in-progress"),
            Column::Review => Some("status:review"),
            Column::Todo | Column::Done => None,
        }
    }
}

/// The plan of moving `issue` to `to`; none when the move is not offered:
/// to or from "Terminado" (merging and closing are not done here), or to
/// the column it is in. `pr` is the pull request known for the issue; it is
/// linked only when the issue goes to "Revisión".
pub fn plan_move(issue: &Issue, to: Column, pr: Option<u32>) -> Option<MovePlan> {
    let from = issue_column(issue);
    if from == to || from == Column::Done || to == Column::Done {
        return None;
    }
    let owned = |label: &&str| issue.labels.iter().any(|l| l == *label);
    Some(MovePlan {
        number: issue.number,
        from,
        to,
        remove: from
            .label()
            .filter(owned)
            .map(str::to_string)
            .into_iter()
            .collect(),
        add: to.label().map(str::to_string).into_iter().collect(),
        link_pr: pr.filter(|_| to == Column::Review),
    })
}

/// The column a step of `delta` (-1 left, 1 right) from `from` reaches, when
/// moving there is offered.
pub fn neighbor(from: Column, delta: i32) -> Option<Column> {
    let at = COLUMNS.iter().position(|c| *c == from)? as i32 + delta;
    let to = *COLUMNS.get(usize::try_from(at).ok()?)?;
    (from != Column::Done && to != Column::Done).then_some(to)
}

impl MovePlan {
    /// "Mover #12 a Revisión".
    pub fn title(&self) -> String {
        t_with(
            "kanban.move.title",
            &[
                ("n", &self.number.to_string()),
                ("column", &t(self.to.key())),
            ],
        )
    }

    /// The change list of the confirm: "- quitar etiqueta ...", "+ añadir ...".
    pub fn lines(&self) -> Vec<String> {
        let label = |key, name: &String| t_with(key, &[("label", name)]);
        let pr = self
            .link_pr
            .map(|n| t_with("kanban.move.link", &[("n", &n.to_string())]));
        self.remove
            .iter()
            .map(|l| label("kanban.move.remove", l))
            .chain(self.add.iter().map(|l| label("kanban.move.add", l)))
            .chain(pr)
            .collect()
    }

    /// The `gh` calls that write it, each the arguments after `gh`.
    pub fn gh_calls(&self) -> Vec<Vec<String>> {
        let mut edit = vec!["issue".to_string(), "edit".into(), self.number.to_string()];
        for (flag, labels) in [("--remove-label", &self.remove), ("--add-label", &self.add)] {
            for label in labels {
                edit.extend([flag.to_string(), label.clone()]);
            }
        }
        let mut calls = Vec::new();
        if edit.len() > 3 {
            calls.push(edit);
        }
        if let Some(pr) = self.link_pr {
            calls.push(
                ["issue", "comment"]
                    .map(String::from)
                    .into_iter()
                    .chain([
                        self.number.to_string(),
                        "--body".into(),
                        format!("Pull request: #{pr}"),
                    ])
                    .collect(),
            );
        }
        calls
    }

    /// "#12 pasó a Revisión. GitHub, actualizado."
    pub fn done_line(&self) -> String {
        t_with(
            "kanban.move.done",
            &[
                ("n", &self.number.to_string()),
                ("column", &t(self.to.key())),
            ],
        )
    }
}

/// The agent command a started task runs. hypothesis: the agent command and
/// the UI-mode key come from #17; until it lands this is the one default,
/// and `start` takes the command as an argument.
pub const AGENT_COMMAND: &[&str] = &["claude"];

/// The task name of the agent that works on issue `number`.
pub fn task_name(number: u32) -> String {
    format!("issue-{number}")
}

impl MovePlan {
    /// Dragging a queued card to "En curso" also starts its agent.
    pub fn starts_agent(&self) -> bool {
        self.from == Column::Todo && self.to == Column::Doing
    }
}
