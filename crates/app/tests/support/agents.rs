//! The Agents board's sample: the agents core can describe.

use aval_desktop_core::agents::{Entry, Prompt, Roster, State};

/// The board's clock; ages are read against it.
pub const NOW: u64 = 1_800_000_000;

fn entry(terminal: &str, state: State, minutes: u64, spend: f64) -> Entry {
    Entry {
        terminal: terminal.into(),
        state,
        since: NOW - minutes * 60,
        spend_usd: Some(spend),
        prompt: None,
        exit_code: None,
    }
}

/// The board's six agents, in the groups it draws them.
pub fn roster() -> Roster {
    let mut waiting = entry("light-theme", State::Blocked, 8, 0.71);
    waiting.prompt = Some(Prompt {
        kind: None,
        msg: Some("Quiere editar src/theme.rs".into()),
        tool: None,
    });
    let mut roster = Roster::from_snapshot(vec![
        waiting,
        entry("core-link", State::Working, 12, 1.24),
        entry("fix-ci", State::Working, 3, 0.18),
        entry("docs-pass", State::Done, 25, 0.09),
        entry("spike-bench", State::Done, 60, 2.60),
        entry("review-bot", State::Idle, 120, 0.02),
    ]);
    roster.set_total(Some(4.84));
    roster
}
