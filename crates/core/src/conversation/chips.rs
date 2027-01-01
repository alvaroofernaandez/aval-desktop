//! What the chips over the message box count, and how full the ring is (#42).

use super::command::Phase;
use super::edit::edits;
use super::{Command, Item, Transcript};
use crate::hub_relay::{RELAY_AT, WARN_AT, fill_pct};
use crate::i18n::{Locale, format_number, t, t_with};

/// Done or active, over all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Count {
    pub n: usize,
    pub of: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    pub path: String,
    pub added: usize,
    pub removed: usize,
}

/// The files one copy of the project changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes {
    /// The helper's name; none for the conversation itself.
    pub helper: Option<String>,
    pub files: Vec<Changed>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Helpers,
    Processes,
    Changes,
    Tasks,
}

/// One chip of the row, as it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub kind: Kind,
    pub count: Count,
    /// Processes only: `count` is of those that failed.
    pub failed: bool,
}

/// A process, as its row of the card reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub command: String,
    pub phase: Phase,
    /// "Falló · 8 s".
    pub state: String,
    /// "código 2".
    pub code: Option<String>,
}

impl Job {
    /// What a screen reader says; `opens` when a click shows its output.
    pub fn aria(&self, opens: bool) -> String {
        let parts = [Some(&self.command), Some(&self.state), self.code.as_ref()];
        let text = parts.into_iter().flatten().cloned().collect::<Vec<_>>();
        let text = text.join(", ");
        match opens {
            true => t_with("conversation.chips.processes.see", &[("process", &text)]),
            false => text,
        }
    }
}

impl Command {
    /// Its row at `now`, on the clock it started on.
    pub fn job(&self, now: u64) -> Job {
        let secs = self.ended.unwrap_or(now).saturating_sub(self.started) / 1000;
        let (n, unit) = match secs {
            0..60 => (secs, "conversation.duration.s"),
            60..3600 => (secs / 60, "conversation.chips.time.min"),
            _ => (secs / 3600, "conversation.chips.time.hour"),
        };
        let time = t_with(unit, &[("n", &n.to_string())]);
        let failed = self.exit.filter(|code| *code != 0);
        Job {
            // A script of several lines still is one row.
            command: self.command.replace('\n', " "),
            phase: self.phase(),
            state: format!("{} · {time}", self.status()),
            code: failed.map(|n| {
                t_with(
                    "conversation.chips.processes.code",
                    &[("n", &n.to_string())],
                )
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Normal,
    /// Relay starts.
    Warn,
    /// Relay runs as soon as the agent finishes.
    Full,
}

impl Chip {
    pub fn label(&self) -> String {
        t(match self.kind {
            Kind::Helpers => "conversation.chips.helpers",
            Kind::Processes => "conversation.chips.processes",
            Kind::Changes => "conversation.chips.changes",
            Kind::Tasks => "conversation.chips.tasks",
        })
    }

    /// "2/3", "4" or "1 falló".
    pub fn text(&self) -> String {
        let Count { n, of } = self.count;
        match self.kind {
            Kind::Helpers | Kind::Tasks => format!("{n}/{of}"),
            _ if self.failed => self.say(match n {
                1 => "conversation.chips.failed.one",
                _ => "conversation.chips.failed.other",
            }),
            _ => n.to_string(),
        }
    }

    /// What a screen reader says.
    pub fn aria(&self) -> String {
        match self.kind {
            Kind::Helpers => self.say("conversation.chips.helpers.aria"),
            Kind::Processes => {
                let state = match self.failed {
                    true => self.text(),
                    false => self.say("conversation.chips.working"),
                };
                t_with("conversation.chips.processes.aria", &[("state", &state)])
            }
            Kind::Changes if self.count.n == 1 => self.say("conversation.chips.changes.aria.one"),
            Kind::Changes => self.say("conversation.chips.changes.aria.other"),
            Kind::Tasks => self.say("conversation.chips.tasks.aria"),
        }
    }

    fn say(&self, key: &str) -> String {
        let (n, of) = (self.count.n.to_string(), self.count.of.to_string());
        t_with(key, &[("n", &n), ("of", &of)])
    }
}

impl Transcript {
    /// The chips that have something to show, in the board's order. The card `open`
    /// shows the failures, so its chip is not red, and stays while it has rows.
    pub fn chip_row(&self, open: Option<Kind>) -> Vec<Chip> {
        let processes = self.processes();
        let of = |p| processes.iter().filter(move |c| c.phase() == p);
        let shown = open == Some(Kind::Processes);
        let failed = of(Phase::Failed).filter(|c| !c.seen && !shown).count();
        let jobs = match failed {
            0 => of(Phase::Working).count(),
            n => n,
        };
        let listed = if shown { processes.len() } else { jobs };
        let files = self.changes.iter().map(|c| c.files.len()).sum();
        [
            (Kind::Helpers, self.helpers_chip()),
            (Kind::Processes, count(jobs, listed)),
            (Kind::Changes, count(files, files)),
            (Kind::Tasks, self.tasks_chip()),
        ]
        .into_iter()
        .filter_map(|(kind, count)| {
            Some(Chip {
                kind,
                count: count?,
                failed: kind == Kind::Processes && failed > 0,
            })
        })
        .collect()
    }

    /// The helpers of this turn: those at work over all of them.
    pub fn helpers_chip(&self) -> Option<Count> {
        let helpers = self.turn_helpers();
        let n = helpers.iter().filter(|h| h.state.running()).count();
        count(n, helpers.len())
    }

    /// The plan: the steps done over all of them.
    pub fn tasks_chip(&self) -> Option<Count> {
        count(self.plan.iter().filter(|e| e.done).count(), self.plan.len())
    }

    /// The files changed up to the end of the last turn, by who changed them:
    /// the conversation first, then its helpers by their first edit.
    pub fn changes(&self) -> &[Changes] {
        &self.changes
    }

    /// The commands the agent left running when a turn ended, newest first.
    pub fn processes(&self) -> Vec<&Command> {
        let commands = self.items.iter().rev().filter_map(|i| match i {
            Item::Command(c) if c.background => Some(c),
            _ => None,
        });
        commands.collect()
    }

    /// What to send so the agent makes room; none if it does not list the command.
    pub fn compact(&self) -> Option<String> {
        let listed = self.commands.iter().any(|c| c.name == "compact");
        listed.then(|| "/compact".into())
    }

    /// The person saw the processes: those that failed stop painting the chip red.
    pub fn see_failed(&mut self) {
        for item in &mut self.items {
            if let Item::Command(c) = item {
                c.seen |= c.background && c.phase() == Phase::Failed;
            }
        }
    }

    /// A turn ended: what still works is in the background, and the changes are final.
    pub(super) fn settle_chips(&mut self) {
        for item in &mut self.items {
            if let Item::Command(c) = item {
                c.background |= c.phase() == Phase::Working;
            }
        }
        let mut owners: Vec<(Option<&str>, Vec<Changed>)> = vec![(None, Vec::new())];
        for (step, card) in edits(&self.items) {
            let parent = step.call.parent.as_deref();
            let at = owners.iter().position(|(o, _)| *o == parent);
            let at = at.unwrap_or_else(|| {
                owners.push((parent, Vec::new()));
                owners.len() - 1
            });
            let files = &mut owners[at].1;
            match files.iter_mut().find(|f| f.path == card.path) {
                Some(f) => {
                    f.added += card.added();
                    f.removed += card.removed();
                }
                None => files.push(Changed {
                    path: card.path.clone(),
                    added: card.added(),
                    removed: card.removed(),
                }),
            }
        }
        let name = |id: &str| {
            self.items.iter().find_map(|i| match i {
                Item::Step(s) if s.call.id == id => Some(s.call.title.clone()),
                _ => None,
            })
        };
        let changes = owners
            .into_iter()
            .filter(|(_, files)| !files.is_empty())
            .map(|(owner, files)| Changes {
                // A helper whose own call never came still gets its group.
                helper: owner.map(|id| name(id).unwrap_or_else(|| id.to_string())),
                files,
            })
            .collect();
        self.changes = changes;
    }
}

/// Tokens as the board writes them: "76k".
pub fn tokens(locale: Locale, n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{}k", n / 1_000),
        _ => {
            let tenths = n / 100_000;
            let decimals = usize::from(!tenths.is_multiple_of(10));
            format!("{}M", format_number(locale, tenths as f64 / 10., decimals))
        }
    }
}

fn count(n: usize, of: usize) -> Option<Count> {
    (of > 0).then_some(Count { n, of })
}

/// How full the conversation is, 0 to 100; none when the agent does not say.
pub fn ring(usage: Option<(u64, u64)>, relay: bool) -> Option<(u32, Level)> {
    let (used, size) = usage?;
    let pct = fill_pct(used, size)?;
    let level = match relay {
        true if pct >= RELAY_AT.into() => Level::Full,
        true if pct >= WARN_AT.into() => Level::Warn,
        _ => Level::Normal,
    };
    Some((pct, level))
}
