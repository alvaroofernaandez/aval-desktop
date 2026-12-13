//! The plan of an `odd/tasks` file: its items, progress, which file to show,
//! how runs and commits attach to items. Pure: the caller reads files and git.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub done: bool,
    pub title: String,
    pub detail: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunState {
    Preparing,
    Running,
    Waiting,
    Blocked,
    Done,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub file: String,
    pub item: String,
    pub state: RunState,
    pub branch: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanFile {
    pub path: String,
    pub modified: u64,
    pub unchecked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Done,
    Run(RunState),
    Todo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub subject: String,
}

impl RunState {
    /// A run that still holds its item: not finished, not stopped.
    pub fn is_active(self) -> bool {
        !matches!(self, RunState::Done | RunState::Stopped)
    }
}

/// One item line, `- [ ] **T5** title` (the bold is optional): the done flag,
/// the id and the title.
fn item_line(line: &str) -> Option<(bool, &str, &str)> {
    let rest = line.strip_prefix("- [")?;
    let done = match rest.chars().next()? {
        ' ' => false,
        'x' | 'X' => true,
        _ => return None,
    };
    let rest = rest[1..].strip_prefix("] ")?;
    let rest = rest.strip_prefix("**").unwrap_or(rest);
    let digits = rest
        .strip_prefix('T')?
        .bytes()
        .take_while(u8::is_ascii_digit)
        .count();
    if digits == 0 {
        return None;
    }
    let (id, tail) = rest.split_at(1 + digits);
    if tail.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let title = tail.strip_prefix("**").unwrap_or(tail).trim();
    Some((done, id, title))
}

/// The items of a plan file; indented lines under an item are its detail.
pub fn parse(text: &str) -> Vec<Item> {
    let mut items: Vec<Item> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        if let Some((done, id, title)) = item_line(line) {
            items.push(Item {
                id: id.to_string(),
                done,
                title: title.to_string(),
                detail: Vec::new(),
            });
            open = true;
        } else if line.trim().is_empty() {
            continue;
        } else if line.starts_with(char::is_whitespace) {
            if let (true, Some(item)) = (open, items.last_mut()) {
                item.detail.push(line.trim().to_string());
            }
        } else {
            open = false;
        }
    }
    items
}

/// Done items over all items.
pub fn progress(items: &[Item]) -> (usize, usize) {
    (items.iter().filter(|i| i.done).count(), items.len())
}

fn names(run_file: &str, path: &str) -> bool {
    run_file == path
        || path
            .strip_suffix(run_file)
            .is_some_and(|p| p.ends_with('/'))
}

/// The file to show: the newest one with an active run, else the newest with
/// an unchecked item. `None` when no file qualifies.
pub fn pick_file(files: &[PlanFile], runs: &[Run]) -> Option<usize> {
    let newest = |keep: &dyn Fn(&PlanFile) -> bool| {
        files
            .iter()
            .enumerate()
            .filter(|(_, f)| keep(f))
            .max_by_key(|(i, f)| (f.modified, std::cmp::Reverse(*i)))
            .map(|(i, _)| i)
    };
    newest(&|f| {
        runs.iter()
            .any(|r| r.state.is_active() && names(&r.file, &f.path))
    })
    .or_else(|| newest(&|f| f.unchecked))
}

/// Each item with its status: a ticked box is done whatever a run says; else
/// the state of the newest active run on it; else to do.
pub fn merge(items: &[Item], runs: &[Run]) -> Vec<Row> {
    items
        .iter()
        .map(|item| {
            let status = if item.done {
                Status::Done
            } else {
                runs.iter()
                    .rev()
                    .find(|r| r.item == item.id && r.state.is_active())
                    .map_or(Status::Todo, |r| Status::Run(r.state))
            };
            Row {
                item: item.clone(),
                status,
            }
        })
        .collect()
}

/// The first row a run is working on.
pub fn running(rows: &[Row]) -> Option<usize> {
    rows.iter()
        .position(|r| r.status == Status::Run(RunState::Running))
}

/// The newest commit whose subject names the task id as a whole word; `log`
/// is newest first.
pub fn commit_for<'a>(id: &str, log: &'a [Commit]) -> Option<&'a Commit> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    log.iter().find(|c| {
        c.subject.match_indices(id).any(|(at, _)| {
            let before = c.subject[..at].chars().next_back();
            let after = c.subject[at + id.len()..].chars().next();
            !before.is_some_and(word) && !after.is_some_and(word)
        })
    })
}
