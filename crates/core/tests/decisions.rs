use aval_desktop_core::decisions::*;

fn decision(pane: &str, agent: &str, since: u64) -> Decision {
    Decision {
        pane: pane.into(),
        agent: agent.into(),
        kind: None,
        msg: None,
        tool: None,
        since,
    }
}

fn queue(items: Vec<Decision>) -> Queue {
    let mut q = Queue::default();
    q.sync(items, 100);
    q
}

#[test]
fn the_queue_lists_the_oldest_first() {
    let q = queue(vec![
        decision("c", "claude", 30),
        decision("a", "codex", 10),
        decision("b", "claude", 20),
    ]);
    let panes: Vec<_> = q.items().iter().map(|d| d.pane.as_str()).collect();
    assert_eq!(panes, ["a", "b", "c"]);
    assert_eq!(q.chip(), "3 por decidir");
}

#[test]
fn next_jumps_to_the_oldest_then_around() {
    let q = queue(vec![decision("b", "x", 20), decision("a", "y", 10)]);
    assert_eq!(q.next(None).unwrap().pane, "a");
    assert_eq!(q.next(Some("a")).unwrap().pane, "b");
    assert_eq!(q.next(Some("b")).unwrap().pane, "a");
    assert!(Queue::default().next(None).is_none());
}

#[test]
fn without_g4_the_card_only_says_the_agent_waits() {
    let d = decision("a", "claude · api", 10);
    assert_eq!(d.title(), "claude · api te espera");
    assert_eq!(d.detail(), None);
}

#[test]
fn with_g4_the_card_shows_kind_msg_and_tool() {
    let mut d = decision("a", "claude · api", 10);
    d.kind = Some(Kind::Permission);
    d.msg = Some("Borrar datos de Docker sin usar".into());
    d.tool = Some("docker system prune".into());
    assert_eq!(d.kind_label().as_deref(), Some("pide permiso"));
    assert_eq!(
        d.detail().as_deref(),
        Some("Borrar datos de Docker sin usar")
    );
    assert_eq!(d.tool.as_deref(), Some("docker system prune"));
}

#[test]
fn the_age_reads_in_minutes() {
    let d = decision("a", "x", 100);
    assert_eq!(d.age(220), "hace 2 min");
}

#[test]
fn an_answer_gives_a_receipt_that_expires_after_three_seconds() {
    let mut q = queue(vec![decision("a", "x", 10)]);
    q.open("a");
    assert_eq!(q.answer(Choice::Once, 100), Ok(()));
    assert_eq!(
        q.card().unwrap().receipt().as_deref(),
        Some("Permitido una vez")
    );
    q.tick(102);
    assert!(q.card().is_some());
    q.tick(103);
    assert!(q.card().is_none());
}

#[test]
fn the_receipts_name_each_choice() {
    for (choice, text) in [
        (Choice::Always, "Permitido siempre"),
        (Choice::Deny, "No permitido"),
    ] {
        let mut q = queue(vec![decision("a", "x", 10)]);
        q.open("a");
        q.answer(choice, 100).unwrap();
        assert_eq!(q.card().unwrap().receipt().as_deref(), Some(text));
    }
}

#[test]
fn a_decision_whose_agent_left_blocked_reads_already_answered() {
    let mut q = queue(vec![decision("a", "x", 10), decision("b", "y", 20)]);
    q.open("a");
    q.sync(vec![decision("b", "y", 20)], 200);
    assert_eq!(
        q.card().unwrap().receipt().as_deref(),
        Some("Ya estaba respondida")
    );
    q.tick(203);
    assert!(q.card().is_none());
    assert_eq!(q.items().len(), 1);
}

#[test]
fn a_disconnected_core_disables_the_answers() {
    let mut q = queue(vec![decision("a", "x", 10)]);
    q.open("a");
    q.set_connected(false);
    assert!(q.disabled());
    assert_eq!(q.answer(Choice::Deny, 100), Err(AnswerError::Disconnected));
    q.set_connected(true);
    assert!(!q.disabled());
    assert_eq!(q.answer(Choice::Deny, 100), Ok(()));
}

#[test]
fn answering_with_no_open_card_fails() {
    let mut q = queue(vec![decision("a", "x", 10)]);
    assert_eq!(q.answer(Choice::Once, 100), Err(AnswerError::NoCard));
}
