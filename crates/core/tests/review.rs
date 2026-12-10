use aval_desktop_core::app_life::AgentState;
use aval_desktop_core::review::*;

fn file(path: &str, add: u32, del: u32, untracked: bool) -> File {
    File {
        path: path.into(),
        old_path: None,
        status: if untracked {
            Status::Added
        } else {
            Status::Modified
        },
        binary: false,
        untracked,
        add,
        del,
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

/// The board's file: three hunks.
fn rows() -> Vec<Row> {
    vec![
        row(
            Kind::Hunk,
            0,
            0,
            "@@ -13,2 +13,3 @@ use std::time::Duration;",
        ),
        row(Kind::Context, 13, 13, "use crate::rpc;"),
        row(Kind::Add, 0, 14, "use crate::backoff::Backoff;"),
        row(Kind::Context, 14, 15, ""),
        row(Kind::Hunk, 0, 0, "@@ -40,3 +42,3 @@ impl Link"),
        row(Kind::Context, 40, 42, "loop {"),
        row(Kind::Del, 41, 0, "Err(_) => reconnect,"),
        row(Kind::Add, 0, 43, "Err(e) => retry,"),
        row(Kind::Hunk, 0, 0, "@@ -88,1 +104,1 @@ fn handshake"),
        row(Kind::Context, 88, 104, "fn handshake() {"),
    ]
}

#[test]
fn blocks_from_rows() {
    let bs = blocks(&rows());
    assert_eq!(bs.len(), 3);
    assert_eq!((bs[0].head, bs[0].end), (0, 4));
    assert_eq!((bs[1].head, bs[1].end), (4, 8));
    assert_eq!((bs[2].head, bs[2].end), (8, 10));
    assert_eq!((bs[1].old, bs[1].new), (40, 42));
    assert_eq!((bs[1].add, bs[1].del), (1, 1));
    assert_eq!(bs[1].header, "@@ -40,3 +42,3 @@ impl Link");
}

#[test]
fn rows_without_a_header_make_no_block() {
    assert!(blocks(&[row(Kind::Context, 1, 1, "x")]).is_empty());
    assert!(blocks(&[]).is_empty());
}

#[test]
fn the_block_of_a_row_is_found() {
    let bs = blocks(&rows());
    assert_eq!(block_at(&bs, 0), Some(0));
    assert_eq!(block_at(&bs, 3), Some(0));
    assert_eq!(block_at(&bs, 6), Some(1));
    assert_eq!(block_at(&bs, 9), Some(2));
    assert_eq!(block_at(&bs, 10), None);
}

#[test]
fn files_group_into_changes_and_untracked_with_totals() {
    let files = [
        file("b.rs", 6, 2, false),
        file("notes/x.md", 3, 0, true),
        file("a.rs", 18, 4, false),
    ];
    let groups = group(&files);
    assert_eq!(groups.changes, [0, 2]);
    assert_eq!(groups.untracked, [1]);
    assert_eq!(totals(&files), (27, 6));
}

#[test]
fn comment_keys_follow_the_line_numbers_core_uses() {
    let rows = rows();
    assert_eq!(
        comment_key("a.rs", &rows[2]).as_deref(),
        Some("a.rs:new:14")
    );
    assert_eq!(
        comment_key("a.rs", &rows[6]).as_deref(),
        Some("a.rs:old:41")
    );
    assert_eq!(
        comment_key("a.rs", &rows[1]).as_deref(),
        Some("a.rs:new:13")
    );
    assert_eq!(comment_key("a.rs", &rows[0]), None);
    assert_eq!(
        comment_key("a.rs", &row(Kind::NoNewline, 0, 0, "\\ No newline")),
        None
    );
}

#[test]
fn a_target_carries_side_line_and_code() {
    let t = target("a.rs", &rows()[6]).unwrap();
    assert_eq!(
        (t.side, t.line, t.code.as_str()),
        (Side::Old, 41, "Err(_) => reconnect,")
    );
    let t = target("a.rs", &rows()[2]).unwrap();
    assert_eq!((t.side, t.line), (Side::New, 14));
    assert!(target("a.rs", &rows()[0]).is_none());
}

fn target_at(i: usize) -> Target {
    target("a.rs", &rows()[i]).unwrap()
}

#[test]
fn adding_saves_trimmed_text_and_blank_saves_nothing() {
    let mut ed = Editor::add(target_at(2));
    assert_eq!(ed.save(), None);
    ed.insert("  Registra la espera.  ");
    assert_eq!(
        ed.save(),
        Some(Save::Add {
            target: target_at(2),
            text: "Registra la espera.".into()
        })
    );
    ed.insert("\n");
    assert!(ed.text().ends_with('\n'), "a newline stays in the draft");
}

fn existing() -> Comment {
    Comment {
        id: "c1".into(),
        key: "a.rs:new:14".into(),
        path: "a.rs".into(),
        side: Side::New,
        line: 14,
        code: "x".into(),
        text: "Antes".into(),
    }
}

#[test]
fn editing_starts_from_the_comment_and_saves_an_edit() {
    let mut ed = Editor::edit(&existing());
    assert_eq!(ed.text(), "Antes");
    ed.backspace();
    ed.insert("o!");
    assert_eq!(
        ed.save(),
        Some(Save::Edit {
            id: "c1".into(),
            text: "Anteo!".into()
        })
    );
}

#[test]
fn an_unchanged_or_emptied_edit_saves_nothing() {
    assert_eq!(Editor::edit(&existing()).save(), None);
    let mut empty = Editor::edit(&existing());
    for _ in 0..5 {
        empty.backspace();
    }
    assert_eq!(empty.text(), "");
    assert_eq!(empty.save(), None);
}

#[test]
fn comments_list_in_file_and_line_order_with_their_place() {
    let c = |path: &str, line| Comment {
        path: path.into(),
        line,
        ..existing()
    };
    let sorted = sort_comments(vec![
        c("b.rs", 3),
        c("crates/x/a.rs", 50),
        c("crates/x/a.rs", 47),
    ]);
    let places: Vec<_> = sorted.iter().map(|c| c.place()).collect();
    assert_eq!(places, ["b.rs:3", "a.rs:47", "a.rs:50"]);
}

#[test]
fn marks_toggle_per_file_and_block_and_survive_a_refresh() {
    let bs = blocks(&rows());
    let mut marks = Marks::default();
    assert_eq!(marks.get("a.rs", &bs[0]), Mark::Pending);
    marks.accept("a.rs", &bs[0]);
    marks.reject("a.rs", &bs[2]);
    assert_eq!(marks.get("a.rs", &bs[0]), Mark::Accepted);
    assert_eq!(marks.get("b.rs", &bs[0]), Mark::Pending);
    assert_eq!(marks.get("a.rs", &bs[2]), Mark::Rejected);
    // The same key again goes back to pending; the other key replaces it.
    marks.accept("a.rs", &bs[0]);
    assert_eq!(marks.get("a.rs", &bs[0]), Mark::Pending);
    marks.accept("a.rs", &bs[2]);
    assert_eq!(marks.get("a.rs", &bs[2]), Mark::Accepted);
    // A block is known by its header, so one that moved keeps its mark.
    let mut moved = rows();
    moved.insert(0, row(Kind::Hunk, 0, 0, "@@ -1,1 +1,1 @@"));
    let moved = blocks(&moved);
    assert_eq!(marks.get("a.rs", &moved[3]), Mark::Accepted);
}

fn agent(id: &str, state: AgentState) -> Agent {
    Agent {
        terminal: id.into(),
        label: id.into(),
        state,
    }
}

#[test]
fn one_agent_is_preselected_and_many_are_not() {
    let one = Picker::new(vec![agent("t1", AgentState::Idle)]);
    assert_eq!(one.selected(), Some("t1"));
    let two = Picker::new(vec![
        agent("t1", AgentState::Idle),
        agent("t2", AgentState::Done),
    ]);
    assert_eq!(two.selected(), None);
    assert_eq!(two.gate(2), Gate::NoAgent);
}

#[test]
fn a_blocked_agent_cannot_be_picked_and_a_working_one_warns() {
    let mut p = Picker::new(vec![
        agent("t1", AgentState::Working),
        agent("t2", AgentState::Blocked),
        agent("t3", AgentState::Idle),
    ]);
    assert!(!p.select("t2"), "typing would answer its prompt");
    assert_eq!(p.selected(), None);
    assert!(p.select("t1"));
    assert_eq!(p.gate(2), Gate::Working("t1".into()));
    assert!(p.select("t3"));
    assert_eq!(p.gate(2), Gate::Ready("t3".into()));
    assert_eq!(p.gate(0), Gate::NoComments);
    assert!(!p.select("gone"));
}

#[test]
fn a_selected_agent_that_left_the_list_is_forgotten() {
    let mut p = Picker::new(vec![
        agent("t1", AgentState::Idle),
        agent("t2", AgentState::Idle),
    ]);
    p.select("t1");
    p.set_agents(vec![agent("t2", AgentState::Idle)]);
    assert_eq!(
        p.selected(),
        Some("t2"),
        "the only agent left is preselected"
    );
    p.set_agents(vec![
        agent("t2", AgentState::Idle),
        agent("t3", AgentState::Idle),
    ]);
    assert_eq!(p.selected(), Some("t2"), "a pick that is still there stays");
    p.set_agents(vec![
        agent("t3", AgentState::Idle),
        agent("t4", AgentState::Idle),
    ]);
    assert_eq!(p.selected(), None);
}

#[test]
fn copy_counts_in_spanish() {
    assert_eq!(count_label(0), "Sin comentarios");
    assert_eq!(count_label(1), "1 comentario");
    assert_eq!(count_label(2), "2 comentarios");
    assert_eq!(send_label(1), "Enviar 1 comentario");
    assert_eq!(send_label(2), "Enviar 2 comentarios");
    assert_eq!(delta_label(18, 4), "+18 −4");
    assert_eq!(block_of(2, 3), "Bloque 2 de 3");
}
