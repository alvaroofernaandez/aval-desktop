//! A command the agent runs in a terminal of core, as the command card shows it.
//! No clock: time arrives as milliseconds on the caller's clock.

use super::{Item, Transcript};
use crate::i18n::{active_locale, format_number, t, t_with};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub terminal: String,
    pub command: String,
    pub cwd: String,
    pub started: u64,
    pub ended: Option<u64>,
    pub exit: Option<i32>,
    /// The turn that started it ended and it was still working.
    pub(super) background: bool,
    /// It failed and the person saw it in the card.
    pub(super) seen: bool,
    raw: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Working,
    Done,
    Failed,
    /// Released or killed, or the agent went away, before an exit arrived.
    Stopped,
}

/// The most output lines the card shows (Transcript board: 160 px at 18 px a line).
pub const MAX_LINES: usize = 8;
/// The most output bytes kept; the oldest go first.
const KEEP: usize = 16 * 1024;

impl Command {
    pub fn new(terminal: &str, command: &str, cwd: &str, now: u64) -> Self {
        Command {
            terminal: terminal.into(),
            command: command.into(),
            cwd: cwd.into(),
            started: now,
            ended: None,
            exit: None,
            background: false,
            seen: false,
            raw: Vec::new(),
        }
    }

    /// What the terminal printed.
    pub fn feed(&mut self, bytes: &[u8]) {
        self.raw.extend_from_slice(bytes);
        if self.raw.len() > KEEP {
            let mut cut = self.raw.len() - KEEP;
            // Do not start in the middle of a UTF-8 character.
            while cut < self.raw.len() && self.raw[cut] & 0b1100_0000 == 0b1000_0000 {
                cut += 1;
            }
            self.raw.drain(..cut);
        }
    }

    /// Bytes of output kept.
    pub fn kept(&self) -> usize {
        self.raw.len()
    }

    /// The command ended with `code` at `now`.
    pub fn finish(&mut self, code: i32, now: u64) {
        self.exit = Some(code);
        self.ended.get_or_insert(now);
    }

    /// The terminal was released, killed or lost without an exit: the card stops.
    pub fn stop(&mut self, now: u64) {
        if self.exit.is_none() {
            self.ended.get_or_insert(now);
        }
    }

    pub fn phase(&self) -> Phase {
        match self.exit {
            None if self.ended.is_some() => Phase::Stopped,
            None => Phase::Working,
            Some(0) => Phase::Done,
            Some(_) => Phase::Failed,
        }
    }

    /// The last `MAX_LINES` lines of output, plain text.
    pub fn lines(&self) -> Vec<String> {
        let text = plain(&String::from_utf8_lossy(&self.raw));
        let mut lines: Vec<String> = text
            .lines()
            // A carriage return rewrites the line: only what follows the last one shows.
            .map(|l| l.rsplit('\r').next().unwrap_or(l).to_string())
            .collect();
        let from = lines.len().saturating_sub(MAX_LINES);
        lines.drain(..from);
        lines
    }

    /// "Trabajando", "Terminado" or "Falló".
    pub fn status(&self) -> String {
        t(match self.phase() {
            Phase::Working => "conversation.command.working",
            Phase::Done => "conversation.command.done",
            Phase::Failed => "conversation.command.failed",
            Phase::Stopped => "conversation.command.stopped",
        })
    }

    /// "3,1 s": the time so far, or the time it took. Under a second it has two
    /// decimals ("0,41 s"), from a second on one.
    pub fn seconds(&self, now: u64) -> String {
        let ms = self.ended.unwrap_or(now).saturating_sub(self.started);
        let places = if ms < 1000 { 2 } else { 1 };
        let n = format_number(active_locale(), ms as f64 / 1000.0, places);
        t_with("conversation.duration.s", &[("n", &n)])
    }

    /// "código de salida 101" once it failed.
    pub fn exit_text(&self) -> Option<String> {
        match self.exit {
            Some(code) if code != 0 => Some(t_with(
                "conversation.command.exit",
                &[("n", &code.to_string())],
            )),
            _ => None,
        }
    }
}

/// `text` without terminal escape sequences (colours, cursor moves, titles).
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: parameters, then a final byte 0x40..=0x7e.
            Some('[') => {
                for n in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&n) {
                        break;
                    }
                }
            }
            // OSC: up to BEL or ESC \.
            Some(']') => {
                while let Some(n) = chars.next() {
                    if n == '\u{7}' || (n == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    out
}

impl Transcript {
    /// The agent created terminal `terminal` to run `command` in `cwd`.
    pub fn command_started(&mut self, terminal: &str, command: &str, cwd: &str, now: u64) {
        let card = Command::new(terminal, command, cwd, now);
        self.items.push(Item::Command(card));
    }

    pub fn command_output(&mut self, terminal: &str, bytes: &[u8]) {
        if let Some(c) = self.command_mut(terminal) {
            c.feed(bytes);
        }
    }

    pub fn command_exited(&mut self, terminal: &str, code: i32, now: u64) {
        if let Some(c) = self.command_mut(terminal) {
            c.finish(code, now);
        }
    }

    /// Whether a card is still working: the view keeps its clock ticking.
    /// The terminal went away without an exit event.
    pub fn command_stopped(&mut self, terminal: &str, now: u64) {
        if let Some(c) = self.command_mut(terminal) {
            c.stop(now);
        }
    }

    pub fn commands_working(&self) -> bool {
        let mut cards = self.items.iter().filter_map(|i| match i {
            Item::Command(c) => Some(c),
            _ => None,
        });
        cards.any(|c| c.phase() == Phase::Working)
    }

    fn command_mut(&mut self, terminal: &str) -> Option<&mut Command> {
        self.items.iter_mut().rev().find_map(|i| match i {
            Item::Command(c) if c.terminal == terminal => Some(c),
            _ => None,
        })
    }
}
