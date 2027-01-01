//! The review session over a fake core (#6): what it asks core and what it
//! shows. No window: the view only draws this state.

use std::path::Path;

use aval_desktop::features::review::session::{
    Diff, Failure, Plan, Reply, ReviewCore, Session, State, load,
};
use aval_desktop_core::app_life::AgentState;
use aval_desktop_core::review::{
    Agent, Comment, File, Kind, Mark, Row, Side, Status, Target, block_at,
};

#[derive(Default)]
struct Fake {
    root: String,
    files: Vec<File>,
    rows: Vec<Row>,
    comments: Vec<Comment>,
    calls: Vec<String>,
    fail_send: Option<&'static str>,
    fail_diff: Option<&'static str>,
    next: u32,
}

fn failure(code: &str) -> Failure {
    Failure { code: code.into() }
}

impl ReviewCore for Fake {
    fn diff(&mut self, _cwd: &str) -> Reply<Diff> {
        self.calls.push("diff".into());
        if let Some(code) = self.fail_diff {
            return Err(failure(code));
        }
        Ok(Diff {
            root: self.root.clone(),
            branch: "main".into(),
            files: self.files.clone(),
        })
    }

    fn rows(&mut self, _cwd: &str, path: &str) -> Reply<Vec<Row>> {
        self.calls.push(format!("rows {path}"));
        Ok(self.rows.clone())
    }

    fn comments(&mut self, _cwd: &str) -> Reply<Vec<Comment>> {
        self.calls.push("ls".into());
        Ok(self.comments.clone())
    }

    fn add(&mut self, _cwd: &str, target: &Target, text: &str) -> Reply<Comment> {
        self.calls.push(format!("add {}:{}", target.line, text));
        self.next += 1;
        let c = Comment {
            id: format!("c{}", self.next),
            key: String::new(),
            path: target.path.clone(),
            side: target.side,
            line: target.line,
            code: target.code.clone(),
            text: text.into(),
        };
        self.comments.push(c.clone());
        Ok(c)
    }

    fn edit(&mut self, _cwd: &str, id: &str, text: &str) -> Reply<Comment> {
        self.calls.push(format!("edit {id}:{text}"));
        let c = self.comments.iter_mut().find(|c| c.id == id).unwrap();
        c.text = text.into();
        Ok(c.clone())
    }

    fn remove(&mut self, _cwd: &str, id: &str) -> Reply<()> {
        self.calls.push(format!("rm {id}"));
        self.comments.retain(|c| c.id != id);
        Ok(())
    }

    fn send(&mut self, _cwd: &str, terminal: &str) -> Reply<u32> {
        self.calls.push(format!("send {terminal}"));
        if let Some(code) = self.fail_send {
            return Err(failure(code));
        }
        let sent = self.comments.len() as u32;
        self.comments.clear();
        Ok(sent)
    }
}

fn row(kind: Kind, old: u32, new: u32, text: &str) -> Row {
    Row {
        kind,
        old,
        new,
        text: text.into(),
    }
}

fn fake() -> Fake {
    let file = |path: &str, untracked| File {
        path: path.into(),
        old_path: None,
        status: Status::Modified,
        binary: false,
        untracked,
        add: 2,
        del: 1,
    };
    Fake {
        root: "/private/w".into(),
        files: vec![
            file("src/link.rs", false),
            file("src/core.rs", false),
            file("notes.md", true),
        ],
        rows: vec![
            row(Kind::Hunk, 0, 0, "@@ -13,2 +13,3 @@ use"),
            row(Kind::Context, 13, 13, "use a;"),
            row(Kind::Add, 0, 14, "use b;"),
            row(Kind::Hunk, 0, 0, "@@ -40,2 +42,2 @@ impl"),
            row(Kind::Del, 40, 0, "old();"),
            row(Kind::Add, 0, 42, "new();"),
        ],
        ..Fake::default()
    }
}

fn opened() -> Session<Fake> {
    let mut s = Session::new(fake(), "/w".into());
    s.open();
    s
}

fn count(s: &Session<Fake>, call: &str) -> usize {
    s.core().calls.iter().filter(|c| *c == call).count()
}

fn agent(id: &str, state: AgentState) -> Agent {
    Agent {
        terminal: id.into(),
        label: id.into(),
        state,
    }
}

#[test]
fn opening_lists_the_files_in_the_single_group_and_loads_the_first_one() {
    let s = opened();
    assert_eq!(s.state(), State::Ready);
    assert_eq!(s.files().len(), 3);
    assert_eq!(s.groups().changes, [0, 1]);
    assert_eq!(s.groups().untracked, [2]);
    assert_eq!(s.selected().unwrap().path, "src/link.rs");
    assert_eq!(s.rows().len(), 6);
    assert_eq!(s.blocks().len(), 2);
    assert_eq!(s.cursor(), 1, "the first line of code, not the header");
    assert_eq!(s.core().calls, ["diff", "ls", "rows src/link.rs"]);
}

#[test]
fn j_and_k_move_over_code_and_skip_headers() {
    let mut s = opened();
    s.down();
    assert_eq!(s.cursor(), 2);
    s.down();
    assert_eq!(s.cursor(), 4, "the second block's header is skipped");
    s.up();
    assert_eq!(s.cursor(), 2);
    s.up();
    s.up();
    assert_eq!(s.cursor(), 1, "it stops at the first line");
    for _ in 0..9 {
        s.down();
    }
    assert_eq!(s.cursor(), 5, "and at the last");
}

#[test]
fn blocks_move_and_take_a_mark_that_is_not_sent() {
    let mut s = opened();
    s.next_block();
    assert_eq!(s.cursor(), 4);
    assert_eq!(block_at(s.blocks(), s.cursor()), Some(1));
    s.accept();
    let b = &s.blocks()[1];
    assert_eq!(s.marks().get("src/link.rs", b), Mark::Accepted);
    s.prev_block();
    assert_eq!(s.cursor(), 1);
    s.reject();
    assert_eq!(s.marks().get("src/link.rs", &s.blocks()[0]), Mark::Rejected);
    assert_eq!(s.core().calls.len(), 3, "marks make no call");
}

#[test]
fn a_comment_is_added_edited_cancelled_and_deleted_with_one_call_each() {
    let mut s = opened();
    s.down();
    s.comment();
    s.type_text("Registra la espera.");
    s.save();
    assert_eq!(s.core().calls.last().unwrap(), "add 14:Registra la espera.");
    assert!(s.editor().is_none());
    assert_eq!(s.comments().len(), 1);
    assert_eq!(
        s.comment_at(s.cursor()).unwrap().text,
        "Registra la espera."
    );

    // On the same line the editor opens on the comment and saves an edit.
    s.comment();
    assert_eq!(s.editor().unwrap().text(), "Registra la espera.");
    s.type_text(" Ya.");
    s.save();
    assert_eq!(
        s.core().calls.last().unwrap(),
        "edit c1:Registra la espera. Ya."
    );

    // Cancelling makes no call.
    let calls = s.core().calls.len();
    s.comment();
    s.type_text("x");
    s.cancel();
    assert!(s.editor().is_none());
    assert_eq!(s.core().calls.len(), calls);

    // A blank text makes no call and the editor stays.
    s.down();
    s.comment();
    s.save();
    assert!(s.editor().is_some());
    assert_eq!(s.core().calls.len(), calls);
    s.cancel();

    s.delete("c1");
    assert_eq!(s.core().calls.last().unwrap(), "rm c1");
    assert!(s.comments().is_empty());
}

#[test]
fn backspace_edits_the_box_and_a_blocked_agent_cannot_be_picked() {
    let mut s = opened();
    s.down();
    s.comment();
    s.type_text("abc");
    s.backspace();
    assert_eq!(s.editor().unwrap().text(), "ab");
    s.set_agents(vec![
        agent("t1", AgentState::Idle),
        agent("t2", AgentState::Blocked),
    ]);
    assert!(!s.select_agent("t2"));
    assert!(s.select_agent("t1"));
}

#[test]
fn a_header_row_takes_no_comment() {
    let mut s = opened();
    s.set_cursor(0);
    s.comment();
    assert!(s.editor().is_none());
}

#[test]
fn reopening_lists_the_comments_core_kept() {
    let mut first = opened();
    first.down();
    first.comment();
    first.type_text("Vuelve.");
    first.save();
    let kept = first.core().comments.clone();
    drop(first);
    let mut again = Session::new(
        Fake {
            comments: kept,
            ..fake()
        },
        "/w".into(),
    );
    again.open();
    assert_eq!(again.comments().len(), 1);
    assert_eq!(again.comments()[0].text, "Vuelve.");
    assert_eq!(again.comments()[0].side, Side::New);
}

fn with_comment() -> Session<Fake> {
    let mut s = opened();
    s.down();
    s.comment();
    s.type_text("Mira esto.");
    s.save();
    s
}

#[test]
fn sending_makes_one_call_and_leaves_no_comments() {
    let mut s = with_comment();
    s.set_agents(vec![agent("t1", AgentState::Idle)]);
    s.send();
    assert_eq!(count(&s, "send t1"), 1);
    assert!(s.comments().is_empty());
    assert_eq!(s.error(), None);
}

#[test]
fn a_rejected_send_keeps_the_comments_and_says_why() {
    let mut s = with_comment();
    s.set_agents(vec![agent("t1", AgentState::Idle)]);
    s.core_mut().fail_send = Some("agent_busy");
    s.send();
    assert_eq!(count(&s, "send t1"), 1);
    assert_eq!(s.comments().len(), 1);
    assert_eq!(
        s.error(),
        Some("El agente está ocupado. Tus comentarios se guardan.")
    );
    // The next attempt that works clears the message.
    s.core_mut().fail_send = None;
    s.send();
    assert_eq!(s.error(), None);
    assert!(s.comments().is_empty());
}

#[test]
fn send_waits_for_comments_an_agent_and_one_that_is_not_working() {
    let mut s = opened();
    s.set_agents(vec![agent("t1", AgentState::Idle)]);
    s.send();
    assert_eq!(count(&s, "send t1"), 0, "no comments");
    let mut s = with_comment();
    s.send();
    assert_eq!(count(&s, "send t1"), 0, "no agent");
    s.set_agents(vec![agent("t1", AgentState::Working)]);
    s.send();
    assert_eq!(count(&s, "send t1"), 0, "the agent is working");
    assert_eq!(s.comments().len(), 1);
}

#[test]
fn before_watch_the_view_polls_and_after_it_does_not() {
    let mut s = opened();
    let start = count(&s, "diff");
    s.tick();
    s.tick();
    assert_eq!(
        count(&s, "diff"),
        start + 2,
        "polling while there is no watch"
    );
    s.set_watching(true);
    s.tick();
    s.tick();
    s.tick();
    assert_eq!(count(&s, "diff"), start + 2, "a watch needs no polling");
    s.changed("/private/w");
    assert_eq!(count(&s, "diff"), start + 3, "diff.changed refreshes once");
    s.changed("/private/other");
    assert_eq!(
        count(&s, "diff"),
        start + 3,
        "another repository is not ours"
    );
}

#[test]
fn a_refresh_keeps_the_file_the_line_and_the_open_editor() {
    let mut s = opened();
    s.select("src/core.rs");
    s.down();
    s.comment();
    s.type_text("a medias");
    s.refresh();
    assert_eq!(s.selected().unwrap().path, "src/core.rs");
    assert_eq!(s.cursor(), 2);
    assert_eq!(s.editor().unwrap().text(), "a medias");
}

/// The Cambios card opens it on a file: its folder finds the repository, whose root
/// makes the path one of core's. A file that changed no more leaves the first one.
#[test]
fn a_load_at_a_file_opens_that_file() {
    for (file, want) in [
        ("src/core.rs", "src/core.rs"),
        ("src/gone.rs", &fake().files[0].path),
    ] {
        let mut s = Session::new(fake(), "/w".into());
        let plan = Plan::at(&Path::new(&fake().root).join(file));
        assert!(plan.cwd.ends_with("/src"), "{}", plan.cwd);
        s.apply(load(&mut fake(), plan));
        assert_eq!(s.selected().unwrap().path, want);
    }
}

/// git says the root with its symlinks resolved; the agent, as the folder was opened.
#[cfg(unix)]
#[test]
fn a_load_at_a_file_follows_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let (real, link) = (dir.path().join("real"), dir.path().join("link"));
    std::fs::create_dir_all(real.join("src")).unwrap();
    std::fs::write(real.join("src/core.rs"), "").unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let mut core = fake();
    core.root = real.canonicalize().unwrap().to_string_lossy().into();
    let mut s = Session::new(fake(), "/w".into());
    s.apply(load(&mut core, Plan::at(&link.join("src/core.rs"))));
    assert_eq!(s.selected().unwrap().path, "src/core.rs");
}

/// The reads of a refresh need no session: they run on another core (another
/// thread) and the session only takes the answers.
#[test]
fn a_load_made_apart_is_applied_where_the_user_is_now() {
    let mut s = opened();
    s.select("src/core.rs");
    let plan = s.refresh_plan();
    let mut apart = fake();
    let loaded = load(&mut apart, plan);
    assert_eq!(
        count(&s, "diff"),
        1,
        "the session itself asked nothing more"
    );
    // The user moves on while the answers are on their way.
    s.down();
    let at = s.cursor();
    s.apply(loaded);
    assert_eq!(s.selected().unwrap().path, "src/core.rs");
    assert_eq!(s.cursor(), at, "the line is where the user is");
    let first = s.files()[0].path.clone();
    let plan = s.refresh_plan();
    let loaded = load(&mut fake(), plan);
    s.select(&first);
    s.apply(loaded);
    assert_eq!(s.selected().unwrap().path, first, "the file is theirs too");
}

#[test]
fn no_changes_and_no_repository_are_states_of_their_own() {
    let mut s = Session::new(
        Fake {
            files: vec![],
            ..fake()
        },
        "/w".into(),
    );
    s.open();
    assert_eq!(s.state(), State::Empty);
    assert!(s.rows().is_empty());
}

#[test]
fn a_folder_that_is_not_a_repository_is_a_state_with_the_core_text() {
    let mut s = Session::new(
        Fake {
            fail_diff: Some("bad_request"),
            ..fake()
        },
        "/w".into(),
    );
    s.open();
    assert_eq!(s.state(), State::NotRepo);
    assert_eq!(
        s.error(),
        Some("aval no entendió la petición. Inténtalo de nuevo.")
    );
    assert!(s.files().is_empty());
}
