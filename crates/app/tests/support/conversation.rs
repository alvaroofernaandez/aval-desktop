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
            prompt: None,
            result: None,
        }),
        0,
    );
    t
}

fn answer(text: &str) -> Transcript {
    let mut t = Transcript::default();
    t.apply(Update::Answer(text.into()), 0);
    t
}

const FIRST: &str = "Ahora la reconexión espera con un `Backoff`: empieza en 250 ms, se duplica tras cada intento fallido y deja de crecer en 8 s. Al reconectar, vuelve a cero.";

/// Section 5, "llegando": two paragraphs; the second is cut where the caret sits.
pub fn streaming_answer() -> Transcript {
    answer(&format!(
        "{FIRST}\n\nAhora llevo el tope a Ajustes, para que puedas cambiarlo sin recompilar. El valor se guardará en la configuración de aval, en"
    ))
}

/// Section 5, "terminada": a paragraph, a Rust block, a paragraph.
pub fn finished_answer() -> Transcript {
    answer(&format!(
        "{FIRST}\n\n```rust\nimpl Backoff {{\n    pub fn next(&mut self) -> Duration {{\n        let d = self.base * 2u32.pow(self.n.min(5));\n        self.n += 1;\n        d.min(self.cap)\n    }}\n}}\n```\n\nPasan los 14 tests de `cargo test -p protocol` en 0,41 s."
    ))
}
