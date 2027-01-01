use aval_desktop_core::conversation::turn::{duration, group_summary, stop_reason};
use aval_desktop_core::conversation::*;
use serde_json::json;

fn edit(id: &str, path: &str, old: &str, new: &str) -> Update {
    Update::Call(ToolCall {
        id: id.into(),
        title: id.into(),
        kind: StepKind::Edit,
        state: StepState::Done,
        diff: Some(Diff {
            path: path.into(),
            old: old.into(),
            new: new.into(),
        }),
        parent: None,
        prompt: None,
        result: None,
    })
}

fn footer(t: &Transcript) -> Option<&Footer> {
    t.items().iter().find_map(|i| match i {
        Item::Footer(f) => Some(f),
        _ => None,
    })
}

#[test]
fn the_footer_exists_only_after_end_turn_and_counts_changed_files() {
    let mut t = Transcript::default();
    t.submit("haz".into(), 0);
    t.apply(edit("a", "a.rs", "x\ny", "x\nz\nw"), 10);
    t.apply(edit("b", "a.rs", "w", "v"), 20);
    t.apply(edit("c", "b.rs", "", "n"), 30);
    assert!(footer(&t).is_none());
    t.finish(StopReason::EndTurn, 108_000);
    let f = footer(&t).unwrap();
    assert_eq!((f.files, f.elapsed_ms), (2, 108_000));
    assert_eq!(f.title(), "Cambió 2 archivos");
    assert_eq!((f.added, f.removed), (4, 2));
}

#[test]
fn no_edit_step_says_no_file_changed() {
    let mut t = Transcript::default();
    t.submit("hola".into(), 0);
    t.finish(StopReason::EndTurn, 1000);
    assert_eq!(footer(&t).unwrap().title(), "No cambió ningún archivo");
}

#[test]
fn a_new_turn_counts_only_its_own_edits() {
    let mut t = Transcript::default();
    t.submit("1".into(), 0);
    t.apply(edit("a", "a.rs", "", "x"), 1);
    t.finish(StopReason::EndTurn, 2);
    t.submit("2".into(), 3);
    t.finish(StopReason::EndTurn, 4);
    let last = t.items().iter().rev().find_map(|i| match i {
        Item::Footer(f) => Some(f.files),
        _ => None,
    });
    assert_eq!(last, Some(0));
}

#[test]
fn stop_reasons_other_than_end_turn_leave_a_notice_and_no_footer() {
    let run = |reason| {
        let mut t = Transcript::default();
        t.submit("x".into(), 1000);
        t.finish(reason, 43_000);
        t
    };
    let t = run(StopReason::Cancelled);
    assert_eq!(
        t.items().last(),
        Some(&Item::Notice(Notice::Stopped { secs: 42 }))
    );
    assert!(footer(&t).is_none());
    assert_eq!(
        run(StopReason::MaxTokens).items().last(),
        Some(&Item::Notice(Notice::MaxTokens))
    );
    assert_eq!(
        run(StopReason::Refusal).items().last(),
        Some(&Item::Notice(Notice::Refused))
    );
}

#[test]
fn the_notices_use_the_strings_of_the_boards() {
    assert_eq!(
        Notice::Stopped { secs: 42 }.text(),
        "Lo detuviste a los 42 s"
    );
    assert_eq!(
        Notice::MaxTokens.text(),
        "La respuesta llegó a su longitud máxima"
    );
    assert_eq!(Notice::MaxTokens.actions(), ["Continuar"]);
    assert_eq!(Notice::Refused.text(), "El agente rechazó esta petición");
    let rate = Notice::RateLimited { secs: 30 };
    assert_eq!(rate.text(), "Demasiadas peticiones; se reintenta en 30 s");
    assert_eq!(rate.actions(), ["Reintentar ahora"]);
    let closed = Notice::AgentClosed {
        agent: "Claude Code".into(),
    };
    assert_eq!(closed.text(), "Claude Code se ha cerrado");
    assert_eq!(closed.actions(), ["Ver detalles", "Reintentar"]);
    assert_eq!(
        Notice::Timeout.text(),
        "Tardó demasiado en responder. Reintenta o empieza una conversación nueva."
    );
}

#[test]
fn the_light_follows_the_traffic() {
    let mut t = Transcript::default();
    assert_eq!(t.led(), Led::Idle);
    t.submit("x".into(), 0);
    t.apply(Update::Thought("h".into()), 1);
    assert_eq!(t.led(), Led::Thinking);
    t.apply(
        Update::Call(ToolCall {
            id: "a".into(),
            title: "a".into(),
            kind: StepKind::Read,
            state: StepState::Working,
            diff: None,
            parent: None,
            prompt: None,
            result: None,
        }),
        2,
    );
    assert_eq!(t.led(), Led::Tool);
    t.finish(StopReason::EndTurn, 3);
    assert_eq!(t.led(), Led::Done);
    t.exited("Claude Code", 0);
    assert_eq!(t.led(), Led::Error);
    assert_eq!(
        t.items().last(),
        Some(&Item::Notice(Notice::AgentClosed {
            agent: "Claude Code".into()
        }))
    );
}

#[test]
fn groups_read_like_the_board() {
    let mut t = Transcript::default();
    for (id, k) in [
        ("a", StepKind::Read),
        ("b", StepKind::Read),
        ("c", StepKind::Search),
    ] {
        t.apply(
            Update::Call(ToolCall {
                id: id.into(),
                title: id.into(),
                kind: k,
                state: StepState::Done,
                diff: None,
                parent: None,
                prompt: None,
                result: None,
            }),
            0,
        );
    }
    let lines = t.lines();
    let [Line::Group(g)] = lines.as_slice() else {
        panic!()
    };
    assert_eq!(group_summary(g), "Leyó 2 archivos · Buscó 1 vez");
}

#[test]
fn durations_read_like_the_footer() {
    assert_eq!(duration(42_000), "42 s");
    assert_eq!(duration(108_000), "1 min 48 s");
}

#[test]
fn a_stop_reason_is_read_from_the_prompt_result() {
    assert_eq!(
        stop_reason(&json!({"stopReason": "max_tokens"})),
        Some(StopReason::MaxTokens)
    );
    assert_eq!(stop_reason(&json!({"stopReason": "nope"})), None);
}

#[test]
fn a_thought_is_live_until_it_folds_with_its_duration() {
    use aval_desktop_core::conversation::turn::thought_label;
    assert_eq!(thought_label(1_000, None), "Pensando");
    assert_eq!(thought_label(1_000, Some(3_000)), "Pensó 2 s");
}

#[test]
fn a_group_takes_the_time_of_its_steps() {
    use aval_desktop_core::conversation::turn::group_elapsed;
    let step = |id: &str, started, ended| Step {
        edit: None,
        call: ToolCall {
            id: id.into(),
            title: id.into(),
            kind: StepKind::Read,
            state: StepState::Done,
            diff: None,
            parent: None,
            prompt: None,
            result: None,
        },
        started,
        ended,
    };
    let (a, b, running) = (
        step("a", 0, Some(2_000)),
        step("b", 2_000, Some(3_500)),
        step("c", 4_000, None),
    );
    assert_eq!(group_elapsed(&[&a, &b]), 3_500);
    assert_eq!(
        group_elapsed(&[&a, &running]),
        2_000,
        "a step still open adds nothing"
    );
}

#[test]
fn a_replayed_session_ends_at_rest() {
    let mut t = Transcript::default();
    t.apply(Update::User("hola".into()), 0);
    t.apply(Update::Thought("mmm".into()), 10);
    t.resumed(20);
    assert_eq!(t.led(), Led::Idle);
    assert!(matches!(
        t.items().last(),
        Some(Item::Thought {
            ended: Some(20),
            ..
        })
    ));
}

#[test]
fn a_session_that_cannot_be_resumed_leaves_a_notice() {
    let mut t = Transcript::default();
    t.not_resumed("Claude Code");
    let notice = Notice::NotResumed {
        agent: "Claude Code".into(),
    };
    assert_eq!(
        notice.text(),
        "Claude Code no ha podido reanudar esta conversación. Empieza una nueva."
    );
    assert_eq!(t.items(), [Item::Notice(notice)]);
    assert_eq!(t.led(), Led::Error);
}
