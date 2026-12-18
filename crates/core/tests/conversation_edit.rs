use aval_desktop_core::conversation::edit::{EditCard, MAX_ROWS, Mark};
use aval_desktop_core::conversation::*;

fn card(old: &str, new: &str) -> EditCard {
    EditCard::new(&Diff {
        path: "crates/protocol/src/link.rs".into(),
        old: old.into(),
        new: new.into(),
    })
}

fn rows(c: &EditCard) -> Vec<(usize, Mark, &str)> {
    c.visible()
        .iter()
        .map(|r| (r.number, r.mark, r.text.as_str()))
        .collect()
}

#[test]
fn removed_lines_come_before_added_ones_and_the_rest_is_context() {
    let c = card("a\nb\nc", "a\nX\nY\nc");
    assert_eq!(
        rows(&c),
        [
            (1, Mark::Context, "a"),
            (2, Mark::Removed, "b"),
            (2, Mark::Added, "X"),
            (3, Mark::Added, "Y"),
            (4, Mark::Context, "c"),
        ]
    );
    assert_eq!((c.added(), c.removed()), (2, 1));
}

#[test]
fn context_is_two_lines_around_the_change() {
    let old: Vec<String> = (1..=10).map(|n| format!("l{n}")).collect();
    let mut new = old.clone();
    new[4] = "changed".into();
    let c = card(&old.join("\n"), &new.join("\n"));
    let marks: Vec<Mark> = c.visible().iter().map(|r| r.mark).collect();
    assert_eq!(
        marks,
        [
            Mark::Context,
            Mark::Context,
            Mark::Removed,
            Mark::Added,
            Mark::Context,
            Mark::Context
        ]
    );
    assert_eq!(c.visible()[0].number, 3);
}

#[test]
fn a_new_file_is_all_added_and_a_deleted_one_all_removed() {
    let c = card("", "one\ntwo");
    assert_eq!((c.added(), c.removed()), (2, 0));
    let c = card("one\ntwo", "");
    assert_eq!((c.added(), c.removed()), (0, 2));
}

#[test]
fn only_twelve_rows_show_and_the_rest_is_counted() {
    let new: Vec<String> = (1..=22).map(|n| format!("n{n}")).collect();
    let c = card("", &new.join("\n"));
    assert_eq!(c.visible().len(), MAX_ROWS);
    assert_eq!(c.more(), 10);
    assert_eq!(c.more_label().as_deref(), Some("10 líneas más"));
    let c = card("", "x");
    assert_eq!((c.more(), c.more_label()), (0, None));
}

#[test]
fn identical_text_has_no_changes() {
    let c = card("a\nb", "a\nb");
    assert_eq!((c.added(), c.removed()), (0, 0));
}

#[test]
fn an_edit_step_with_a_diff_is_drawn_as_a_card_and_leaves_the_group() {
    let call = |id: &str, kind, diff| {
        Update::Call(ToolCall {
            id: id.into(),
            title: id.into(),
            kind,
            state: StepState::Done,
            diff,
            parent: None,
        })
    };
    let diff = Some(Diff {
        path: "a.rs".into(),
        old: "x".into(),
        new: "y".into(),
    });
    let mut t = Transcript::default();
    t.apply(call("r1", StepKind::Read, None), 0);
    t.apply(call("e1", StepKind::Edit, diff), 1);
    t.apply(call("r2", StepKind::Read, None), 2);
    let kinds: Vec<&str> = t
        .lines()
        .iter()
        .map(|l| match l {
            Line::Edit(_) => "edit",
            Line::Item(_) => "item",
            Line::Group(_) => "group",
        })
        .collect();
    assert_eq!(kinds, ["item", "edit", "item"]);
}
