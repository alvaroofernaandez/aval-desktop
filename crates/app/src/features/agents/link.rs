//! Core's agents in the link thread: the roster from the startup `agents`
//! call, kept by `agent.state` and `terminal.exit`. Nothing polls.

use aval_desktop_core::agents::{Entry, Prompt, Roster, State, epoch};
use aval_desktop_core::decisions::Kind;
use aval_desktop_protocol::client::{ClientError, Connection};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::types::{AgentInfo, AgentState, BlockKind, Usage};

/// The time of a state we cannot read: it reads as "ahora", never as ancient.
const UNREAD: u64 = u64::MAX;

fn state(wire: AgentState) -> State {
    match wire {
        AgentState::Working => State::Working,
        AgentState::Blocked => State::Blocked,
        AgentState::Done => State::Done,
        AgentState::Error => State::Error,
        // A state a newer core sends claims no work.
        AgentState::Idle | AgentState::Unknown => State::Idle,
    }
}

fn prompt(kind: Option<BlockKind>, msg: &Option<String>, tool: &Option<String>) -> Option<Prompt> {
    if kind.is_none() && msg.is_none() && tool.is_none() {
        return None;
    }
    let kind = kind.and_then(|k| match k {
        BlockKind::Permission => Some(Kind::Permission),
        BlockKind::Question => Some(Kind::Question),
        BlockKind::Auth => Some(Kind::Auth),
        BlockKind::Unknown => None,
    });
    Some(Prompt {
        kind,
        msg: msg.clone(),
        tool: tool.clone(),
    })
}

fn entry(info: &AgentInfo) -> Entry {
    Entry {
        terminal: info.terminal.clone(),
        state: state(info.state),
        since: epoch(&info.since).unwrap_or(UNREAD),
        spend_usd: info.spend_usd,
        prompt: prompt(info.kind, &info.msg, &info.tool),
        exit_code: None,
    }
}

/// The roster the link thread keeps.
pub struct Tracker {
    pub roster: Roster,
}

impl Tracker {
    pub fn new(agents: &[AgentInfo]) -> Self {
        Tracker {
            roster: Roster::from_snapshot(agents.iter().map(entry).collect()),
        }
    }

    /// Applies `event`; true when the roster changed and must be sent again.
    pub fn on(&mut self, event: &Event) -> bool {
        match event {
            Event::AgentState {
                terminal,
                state: wire,
                at,
                spend_usd,
                kind,
                msg,
                tool,
                ..
            } => {
                self.roster.apply_state(
                    terminal,
                    state(*wire),
                    epoch(at).unwrap_or(UNREAD),
                    *spend_usd,
                    prompt(*kind, msg, tool),
                );
                true
            }
            Event::TerminalExit {
                terminal,
                exit_code,
            } => {
                self.roster.apply_exit(terminal, *exit_code);
                true
            }
            _ => false,
        }
    }
}

/// The `usage` total; none while core has no spend to count.
pub fn usage_total(requests: &mut Connection) -> Result<Option<f64>, ClientError> {
    let spends: Vec<f64> = requests
        .call(&Usage {})?
        .iter()
        .filter_map(|p| p.spend_usd)
        .collect();
    Ok((!spends.is_empty()).then(|| spends.iter().sum()))
}
