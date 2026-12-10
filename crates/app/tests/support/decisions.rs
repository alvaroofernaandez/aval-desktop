//! The DecisionQueue board's docked card: the `claude · api` permission ask.

use aval_desktop_core::decisions::{CardView, Decision, Kind, Queue};

/// The board's pending card, as a decision with every G4 field filled.
pub fn pending_card() -> CardView {
    let mut queue = Queue::default();
    let ask = Decision {
        pane: "claude".into(),
        agent: "claude · api".into(),
        kind: Some(Kind::Permission),
        msg: Some("borrar datos de Docker sin usar".into()),
        tool: Some("docker system prune -af --volumes".into()),
        why: Some("Para liberar 41 GB antes del benchmark.".into()),
        risk: Some("También borra los volúmenes sin usar. No se puede deshacer.".into()),
        since: 0,
    };
    queue.sync(vec![ask], 60);
    queue.open("claude");
    queue.card_view(60).unwrap()
}

/// The board's three rows, oldest first: a secret, a plan, a permission.
pub fn queue_items() -> Vec<Decision> {
    let ask = |pane: &str, agent: &str, kind, msg: &str, since| Decision {
        pane: pane.into(),
        agent: agent.into(),
        kind: Some(kind),
        msg: Some(msg.into()),
        tool: None,
        why: None,
        risk: None,
        since,
    };
    vec![
        ask("codex", "codex · web", Kind::Auth, "STRIPE_SECRET_KEY", 0),
        ask(
            "docs",
            "claude · docs",
            Kind::Question,
            "El plan cambió desde su deck",
            300,
        ),
        ask(
            "claude",
            "claude · api",
            Kind::Permission,
            "Borrar datos de Docker sin usar",
            332,
        ),
    ]
}
