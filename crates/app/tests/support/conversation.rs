//! The Transcript board's scenes: what the agent sent, as the reducer takes it.

use aval_desktop_core::conversation::{Diff, StepKind, StepState, ToolCall, Transcript, Update};

/// Section 7 "Tarjeta de edición": link.rs with 2 lines out and 18 in, 22 rows in all.
/// The board draws `−4` and context at row 12, which the reducer cannot: masked.
pub fn edit_card() -> Transcript {
    let old = [
        "impl Link {",
        "    pub async fn reconnect(&mut self) -> Result<()> {",
        "        sleep(Duration::from_millis(500)).await;",
        "        self.connect().await",
    ];
    // The first seven added lines are the board's; the rest sit under its fade.
    let added = [
        "        loop {",
        "            match self.connect().await {",
        "                Ok(()) => { self.backoff.reset(); return Ok(()) }",
        "                Err(e) if e.is_fatal() => return Err(e),",
        "                Err(_) => sleep(self.backoff.next()).await,",
        "            }",
        "        }",
    ];
    let filler = (0..11).map(|n| format!("        step_{n}();"));
    let new: Vec<String> = old[..2]
        .iter()
        .map(|l| l.to_string())
        .chain(added.iter().map(|l| l.to_string()))
        .chain(filler)
        .collect();
    let old: Vec<String> = old.iter().map(|l| l.to_string()).collect();
    let mut t = Transcript::default();
    t.apply(
        Update::Call(ToolCall {
            id: "e1".into(),
            title: "link.rs".into(),
            kind: StepKind::Edit,
            state: StepState::Done,
            diff: Some(Diff {
                path: "crates/protocol/src/link.rs".into(),
                old: old.join("\n"),
                new: new.join("\n"),
            }),
            parent: None,
        }),
        0,
    );
    t
}
