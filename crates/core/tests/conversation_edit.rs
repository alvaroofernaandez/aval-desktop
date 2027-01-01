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
            prompt: None,
            result: None,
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

fn edit_call(diff: Option<Diff>) -> ToolCall {
    ToolCall {
        id: "e1".into(),
        title: "e1".into(),
        kind: StepKind::Edit,
        state: StepState::Working,
        diff,
        parent: None,
        prompt: None,
        result: None,
    }
}

fn diff_of(old: &str, new: &str) -> Diff {
    Diff {
        path: "a.rs".into(),
        old: old.into(),
        new: new.into(),
    }
}

fn stored(t: &Transcript) -> Option<(usize, usize)> {
    t.items().iter().find_map(|i| match i {
        Item::Step(s) => s.edit.as_ref().map(|c| (c.added(), c.removed())),
        _ => None,
    })
}

#[test]
fn the_card_is_built_when_the_diff_arrives_and_only_a_new_diff_rebuilds_it() {
    let mut t = Transcript::default();
    t.apply(Update::Call(edit_call(None)), 0);
    assert_eq!(stored(&t), None);
    t.apply(
        Update::Patch(ToolPatch {
            id: "e1".into(),
            title: None,
            state: None,
            diff: Some(diff_of("a", "b\nc")),
            prompt: None,
            result: None,
        }),
        1,
    );
    assert_eq!(stored(&t), Some((2, 1)));
    // A patch without a diff leaves the card as it is.
    t.apply(
        Update::Patch(ToolPatch {
            id: "e1".into(),
            title: None,
            state: Some(StepState::Done),
            diff: None,
            prompt: None,
            result: None,
        }),
        2,
    );
    assert_eq!(stored(&t), Some((2, 1)));
    t.apply(
        Update::Patch(ToolPatch {
            id: "e1".into(),
            title: None,
            state: None,
            diff: Some(diff_of("a", "a\nb")),
            prompt: None,
            result: None,
        }),
        3,
    );
    assert_eq!(stored(&t), Some((1, 0)));
}

#[test]
fn a_call_that_arrives_with_its_diff_has_its_card() {
    let mut t = Transcript::default();
    t.apply(Update::Call(edit_call(Some(diff_of("", "x")))), 0);
    assert_eq!(stored(&t), Some((1, 0)));
}

#[test]
fn a_huge_replacement_is_not_compared_line_by_line() {
    let side = |p: &str| {
        (0..1100)
            .map(|n| format!("{p}{n}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let c = card(&side("a"), &side("b"));
    assert_eq!((c.added(), c.removed()), (1100, 1100));
    // Past the limit the middle counts as replaced even where lines are shared.
    let shared: Vec<String> = (0..1100).map(|n| format!("l{n}")).collect();
    let mut new = shared.clone();
    new[0] = "first".into();
    new[1099] = "last".into();
    let c = card(&shared.join("\n"), &new.join("\n"));
    assert_eq!((c.added(), c.removed()), (1100, 1100));
}
