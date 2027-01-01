use aval_desktop_core::app_life::Summary;
use aval_desktop_core::conversation::helpers::{stop_request, summary};
use aval_desktop_core::conversation::*;
use aval_desktop_core::dialogs::{Host, Key, Outcome};
use serde_json::json;

fn call(t: &mut Transcript, id: &str, parent: Option<&str>, state: StepState) {
    t.apply(
        Update::Call(ToolCall {
            id: id.into(),
            title: format!("title {id}"),
            kind: StepKind::Other,
            state,
            diff: None,
            parent: parent.map(str::to_string),
        }),
        0,
    );
}

fn states(t: &Transcript) -> Vec<HelperState> {
    t.helpers().iter().map(|h| h.state).collect()
}

fn permission_for(call_id: &str) -> Permission {
    Permission::from_request(
        &json!(1),
        &json!({"toolCall": {"toolCallId": call_id, "title": "x"}, "options": []}),
    )
    .unwrap()
}

#[test]
fn a_helper_moves_through_the_six_states() {
    let mut t = Transcript::default();
    call(&mut t, "h", None, StepState::Pending);
    call(&mut t, "c1", Some("h"), StepState::Pending);
    assert_eq!(states(&t), [HelperState::Pending]);
    t.apply(
        Update::Patch(ToolPatch {
            id: "h".into(),
            title: None,
            state: Some(StepState::Working),
            diff: None,
        }),
        1,
    );
    assert_eq!(states(&t), [HelperState::Working]);
    t.ask(permission_for("c1"));
    assert_eq!(states(&t), [HelperState::WaitsForYou]);
    t.pending = None;
    t.apply(
        Update::Patch(ToolPatch {
            id: "h".into(),
            title: None,
            state: Some(StepState::Done),
            diff: None,
        }),
        2,
    );
    assert_eq!(states(&t), [HelperState::Done]);
    t.apply(
        Update::Patch(ToolPatch {
            id: "h".into(),
            title: None,
            state: Some(StepState::Failed),
            diff: None,
        }),
        3,
    );
    assert_eq!(states(&t), [HelperState::Failed]);
    t.stop_helper("h");
    assert_eq!(states(&t), [HelperState::Stopped]);
}

#[test]
fn nested_calls_are_not_top_level_lines_and_give_the_current_step() {
    let mut t = Transcript::default();
    call(&mut t, "h", None, StepState::Working);
    call(&mut t, "c1", Some("h"), StepState::Done);
    call(&mut t, "c2", Some("h"), StepState::Working);
    assert_eq!(t.lines().len(), 1);
    let h = &t.helpers()[0];
    assert_eq!((h.steps, h.step.as_deref()), (2, Some("title c2")));
}

/// The chip's card: how many of each, and what each one does or how it ended.
#[test]
fn the_card_sums_up_the_helpers_of_this_turn() {
    let mut t = Transcript::default();
    call(&mut t, "old", None, StepState::Done);
    call(&mut t, "o1", Some("old"), StepState::Done);
    t.submit("x".into(), 0);
    assert_eq!(t.turn_helpers(), []);
    for (id, state) in [
        ("a", StepState::Done),
        ("b", StepState::Working),
        ("c", StepState::Done),
    ] {
        call(&mut t, id, None, state);
        call(&mut t, &format!("{id}1"), Some(id), state);
    }
    call(&mut t, "a2", Some("a"), StepState::Done);
    let helpers = t.turn_helpers();
    assert_eq!(summary(&helpers), "1 trabajando · 2 terminados");
    let lines: Vec<String> = helpers.iter().map(Helper::line).collect();
    assert_eq!(
        lines,
        [
            "Terminado · 2 pasos",
            "Trabajando · title b1",
            "Terminado · 1 paso"
        ]
    );
    t.stop_helper("b");
    assert_eq!(t.turn_helpers()[1].line(), "Detenido · 1 paso");
}

#[test]
fn a_stopped_helper_leaves_no_result_card() {
    let mut t = Transcript::default();
    call(&mut t, "h", None, StepState::Done);
    call(&mut t, "c", Some("h"), StepState::Done);
    assert_eq!(t.helper_results().len(), 1);
    t.stop_helper("h");
    assert!(t.helper_results().is_empty());
}

#[test]
fn the_stop_modal_starts_on_cancel_and_enter_and_esc_stop_nothing() {
    let mut host = Host::default();
    host.request(stop_request("card"));
    assert_eq!(host.key(Key::Enter), Outcome::Ignored);
    assert!(matches!(host.key(Key::Esc), Outcome::Close(_)));
}

#[test]
fn quit_counts_the_agent_and_its_running_helpers() {
    let mut t = Transcript::default();
    t.submit("x".into(), 0);
    call(&mut t, "h", None, StepState::Working);
    call(&mut t, "c", Some("h"), StepState::Working);
    let mut s = Summary::default();
    t.add_to_quit(&mut s);
    assert_eq!((s.agents, s.helpers), (1, 1));
}
