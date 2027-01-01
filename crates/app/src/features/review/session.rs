//! The review session: what the view shows and what it asks core (#6).

use std::path::Path;

use aval_desktop_core::i18n::error_text;
use aval_desktop_core::review::{
    Agent, Block, Comment, Editor, File, Gate, Groups, Marks, Picker, Row, Save, Target, block_at,
    blocks, group, sort_comments, target,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub code: String,
}

pub type Reply<T> = Result<T, Failure>;

#[derive(Clone, Debug)]
pub struct Diff {
    pub root: String,
    pub branch: String,
    pub files: Vec<File>,
}

/// What the session asks of core, one method per call.
pub trait ReviewCore {
    fn diff(&mut self, cwd: &str) -> Reply<Diff>;
    fn rows(&mut self, cwd: &str, path: &str) -> Reply<Vec<Row>>;
    fn comments(&mut self, cwd: &str) -> Reply<Vec<Comment>>;
    fn add(&mut self, cwd: &str, target: &Target, text: &str) -> Reply<Comment>;
    fn edit(&mut self, cwd: &str, id: &str, text: &str) -> Reply<Comment>;
    fn remove(&mut self, cwd: &str, id: &str) -> Reply<()>;
    fn send(&mut self, cwd: &str, terminal: &str) -> Reply<u32>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Loading,
    Ready,
    Empty,
    NotRepo,
    Failed,
}

/// What a load starts from: the folder, the file and the line to come back to.
#[derive(Clone, Debug)]
pub struct Plan {
    pub cwd: String,
    keep: Option<String>,
    /// A refresh: the user's file and line are kept.
    restore: bool,
    comments: bool,
}

impl Plan {
    /// The first load: the diff, the comments core kept and the first file.
    pub fn open(cwd: &str) -> Self {
        Plan {
            cwd: cwd.into(),
            keep: None,
            restore: false,
            comments: true,
        }
    }

    /// The first load of the repository that holds `file`, on that file.
    pub fn at(file: &Path) -> Self {
        let dir = file.parent().unwrap_or(file);
        // git says the root with its symlinks resolved.
        let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        let file = dir.join(file.file_name().unwrap_or_default());
        Plan {
            keep: Some(file.to_string_lossy().into_owned()),
            ..Plan::open(&dir.to_string_lossy())
        }
    }
}

/// The answers of a load, ready to put in a session. Fetching them needs only
/// a core, so it can run on any thread; `Session::apply` takes them.
#[derive(Debug)]
pub struct Loaded {
    diff: Reply<Diff>,
    comments: Option<Vec<Comment>>,
    index: usize,
    rows: Vec<Row>,
    keep: Option<String>,
    restore: bool,
}

/// The reads of `Session::open` and `Session::refresh`, with no session.
pub fn load<C: ReviewCore>(core: &mut C, plan: Plan) -> Loaded {
    let mut out = Loaded {
        diff: core.diff(&plan.cwd),
        comments: None,
        index: 0,
        rows: Vec::new(),
        keep: plan.keep.clone(),
        restore: plan.restore,
    };
    let Ok(diff) = &out.diff else { return out };
    if diff.files.is_empty() {
        return out;
    }
    if plan.comments {
        out.comments = Some(
            core.comments(&plan.cwd)
                .map(sort_comments)
                .unwrap_or_default(),
        );
    }
    // Core's paths start at the root; `Plan::at` has the whole one.
    let keep = plan.keep.as_deref().map(Path::new);
    let keep = keep.map(|p| p.strip_prefix(&diff.root).unwrap_or(p));
    let kept = |f: &File| Some(Path::new(&f.path)) == keep;
    out.index = diff.files.iter().position(kept).unwrap_or(0);
    let path = diff.files[out.index].path.clone();
    out.rows = core.rows(&plan.cwd, &path).unwrap_or_default();
    out
}

pub struct Session<C: ReviewCore> {
    core: C,
    cwd: String,
    state: State,
    root: String,
    files: Vec<File>,
    selected: Option<usize>,
    rows: Vec<Row>,
    blocks: Vec<Block>,
    cursor: usize,
    comments: Vec<Comment>,
    marks: Marks,
    editor: Option<Editor>,
    picker: Picker,
    error: Option<String>,
    watching: bool,
}

impl<C: ReviewCore> Session<C> {
    pub fn new(core: C, cwd: String) -> Self {
        Session {
            core,
            cwd,
            state: State::Loading,
            root: String::new(),
            files: Vec::new(),
            selected: None,
            rows: Vec::new(),
            blocks: Vec::new(),
            cursor: 0,
            comments: Vec::new(),
            marks: Marks::default(),
            editor: None,
            picker: Picker::default(),
            error: None,
            watching: false,
        }
    }

    pub fn core(&self) -> &C {
        &self.core
    }

    pub fn core_mut(&mut self) -> &mut C {
        &mut self.core
    }

    /// Loads the files, the comments core kept and the first file.
    pub fn open(&mut self) {
        let plan = Plan::open(&self.cwd);
        let loaded = load(&mut self.core, plan);
        self.apply(loaded);
    }

    /// What a refresh would load: this folder, this file and this line.
    pub fn refresh_plan(&self) -> Plan {
        Plan {
            cwd: self.cwd.clone(),
            keep: self.selected().map(|f| f.path.clone()),
            restore: true,
            comments: false,
        }
    }

    /// Puts a load's answers in the session. A refresh keeps the user's file
    /// and line as they are now, not as they were when it was asked for; if
    /// the user went to another file meanwhile the rows are not theirs and
    /// only the list is updated.
    pub fn apply(&mut self, loaded: Loaded) {
        let now = self.selected().map(|f| f.path.clone());
        let at = self.cursor;
        if !self.apply_diff(loaded.diff) {
            return;
        }
        if loaded.restore && now != loaded.keep {
            self.selected = Some(
                now.and_then(|p| self.files.iter().position(|f| f.path == p))
                    .unwrap_or(0),
            );
            return;
        }
        if let Some(comments) = loaded.comments {
            self.comments = comments;
        }
        self.apply_rows(loaded.index, loaded.rows);
        if loaded.restore {
            self.set_cursor(at);
        }
    }

    /// Whether `diff.changed` for `root` is about the repository shown.
    pub fn is_ours(&self, root: &str) -> bool {
        self.root.is_empty() || root.trim_end_matches('/') == self.root.trim_end_matches('/')
    }

    /// Whether the 2 s timer has work: only when there is no watch.
    pub fn polls(&self) -> bool {
        !self.watching
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn files(&self) -> &[File] {
        &self.files
    }

    pub fn groups(&self) -> Groups {
        group(&self.files)
    }

    pub fn selected(&self) -> Option<&File> {
        self.selected.and_then(|i| self.files.get(i))
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set_cursor(&mut self, row: usize) {
        self.cursor = row.min(self.rows.len().saturating_sub(1));
    }

    pub fn marks(&self) -> &Marks {
        &self.marks
    }

    pub fn editor(&self) -> Option<&Editor> {
        self.editor.as_ref()
    }

    pub fn comments(&self) -> &[Comment] {
        &self.comments
    }

    pub fn picker(&self) -> &Picker {
        &self.picker
    }

    /// The comment on `row`, if it has one.
    pub fn comment_at(&self, row: usize) -> Option<&Comment> {
        let t = self.target_at(row)?;
        self.comments
            .iter()
            .find(|c| c.path == t.path && c.side == t.side && c.line == t.line)
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn path(&self) -> &str {
        self.selected().map_or("", |f| f.path.as_str())
    }

    fn target_at(&self, row: usize) -> Option<Target> {
        target(self.path(), self.rows.get(row)?)
    }

    fn is_code(&self, row: usize) -> bool {
        self.target_at(row).is_some()
    }

    fn first_code(&self, from: usize, to: usize) -> Option<usize> {
        (from..to.min(self.rows.len())).find(|&i| self.is_code(i))
    }

    pub fn down(&mut self) {
        if let Some(i) = self.first_code(self.cursor + 1, self.rows.len()) {
            self.cursor = i;
        }
    }

    pub fn up(&mut self) {
        if let Some(i) = (0..self.cursor).rev().find(|&i| self.is_code(i)) {
            self.cursor = i;
        }
    }

    pub fn next_block(&mut self) {
        let at = block_at(&self.blocks, self.cursor).map_or(0, |i| i + 1);
        self.go_block(at);
    }

    pub fn prev_block(&mut self) {
        if let Some(at) = block_at(&self.blocks, self.cursor).and_then(|i| i.checked_sub(1)) {
            self.go_block(at);
        }
    }

    fn go_block(&mut self, at: usize) {
        if let Some(b) = self.blocks.get(at)
            && let Some(i) = self.first_code(b.head, b.end)
        {
            self.cursor = i;
        }
    }

    fn current_block(&self) -> Option<Block> {
        block_at(&self.blocks, self.cursor).map(|i| self.blocks[i].clone())
    }

    /// Marks are the desktop's: nothing goes to core.
    pub fn accept(&mut self) {
        if let Some(b) = self.current_block() {
            let path = self.path().to_string();
            self.marks.accept(&path, &b);
        }
    }

    pub fn reject(&mut self) {
        if let Some(b) = self.current_block() {
            let path = self.path().to_string();
            self.marks.reject(&path, &b);
        }
    }

    pub fn select(&mut self, path: &str) {
        if let Some(i) = self.files.iter().position(|f| f.path == path) {
            self.editor = None;
            self.load_rows(i);
        }
    }

    /// Opens the box on the line's comment, or on a new one. Headers have none.
    pub fn comment(&mut self) {
        self.editor = match (self.comment_at(self.cursor), self.target_at(self.cursor)) {
            (Some(c), _) => Some(Editor::edit(c)),
            (None, Some(t)) => Some(Editor::add(t)),
            (None, None) => None,
        };
    }

    pub fn type_text(&mut self, s: &str) {
        if let Some(e) = self.editor.as_mut() {
            e.insert(s);
        }
    }

    /// Saves the box. A blank or unchanged text makes no call and the box stays.
    pub fn save(&mut self) {
        let Some(save) = self.editor.as_ref().and_then(Editor::save) else {
            return;
        };
        let done = match save {
            Save::Add { target, text } => self.core.add(&self.cwd, &target, &text).map(|c| {
                self.comments.push(c);
            }),
            Save::Edit { id, text } => self.core.edit(&self.cwd, &id, &text).map(|c| {
                if let Some(old) = self.comments.iter_mut().find(|o| o.id == c.id) {
                    *old = c;
                }
            }),
        };
        match done {
            Ok(()) => {
                self.comments = sort_comments(std::mem::take(&mut self.comments));
                self.editor = None;
                self.error = None;
            }
            Err(f) => self.error = Some(error_text(&f.code)),
        }
    }

    pub fn backspace(&mut self) {
        if let Some(e) = self.editor.as_mut() {
            e.backspace();
        }
    }

    pub fn cancel(&mut self) {
        self.editor = None;
    }

    pub fn delete(&mut self, id: &str) {
        match self.core.remove(&self.cwd, id) {
            Ok(()) => self.comments.retain(|c| c.id != id),
            Err(f) => self.error = Some(error_text(&f.code)),
        }
    }

    pub fn set_agents(&mut self, agents: Vec<Agent>) {
        self.picker.set_agents(agents);
    }

    /// The agent a review goes to; a `blocked` one is refused.
    pub fn select_agent(&mut self, terminal: &str) -> bool {
        self.picker.select(terminal)
    }

    /// One `review.send`. A refusal keeps the comments and says why.
    pub fn send(&mut self) {
        let Gate::Ready(terminal) = self.picker.gate(self.comments.len()) else {
            return;
        };
        match self.core.send(&self.cwd, &terminal) {
            Ok(_) => {
                self.comments.clear();
                self.error = None;
            }
            Err(f) => self.error = Some(error_text(&f.code)),
        }
    }

    /// With a live watch the view needs no polling.
    pub fn set_watching(&mut self, on: bool) {
        self.watching = on;
    }

    /// The 2 s timer: it refreshes only while there is no watch.
    pub fn tick(&mut self) {
        if !self.watching {
            self.refresh();
        }
    }

    /// `diff.changed`: ours when `root` is the repository shown, as core prints it.
    pub fn changed(&mut self, root: &str) {
        if self.is_ours(root) {
            self.refresh();
        }
    }

    /// Reloads the files and the open file, keeping the file, the line and the box.
    pub fn refresh(&mut self) {
        let plan = self.refresh_plan();
        let loaded = load(&mut self.core, plan);
        self.apply(loaded);
    }

    fn apply_diff(&mut self, diff: Reply<Diff>) -> bool {
        match diff {
            Ok(d) => {
                self.root = d.root;
                self.files = d.files;
                self.state = if self.files.is_empty() {
                    State::Empty
                } else {
                    State::Ready
                };
                self.error = None;
                if self.files.is_empty() {
                    self.selected = None;
                    self.rows.clear();
                    self.blocks.clear();
                    self.cursor = 0;
                }
                !self.files.is_empty()
            }
            Err(f) => {
                self.state = if f.code == "bad_request" {
                    State::NotRepo
                } else {
                    State::Failed
                };
                self.error = Some(error_text(&f.code));
                false
            }
        }
    }

    fn load_rows(&mut self, index: usize) {
        self.selected = Some(index);
        let path = self.path().to_string();
        let rows = self.core.rows(&self.cwd, &path).unwrap_or_default();
        self.apply_rows(index, rows);
    }

    fn apply_rows(&mut self, index: usize, rows: Vec<Row>) {
        self.selected = Some(index);
        self.rows = rows;
        self.blocks = blocks(&self.rows);
        self.cursor = self.first_code(0, self.rows.len()).unwrap_or(0);
    }
}
