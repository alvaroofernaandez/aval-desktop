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
