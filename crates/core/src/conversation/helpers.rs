//! Helpers: the Task tool calls that other calls nest under (issue #39).
//! How nesting is read is `wire::parent_of`, a hypothesis in the profile;
//! whether stopping reaches the agent or only the view is one too, so
//! `stop_helper` changes the view and nothing else.

use super::turn::plural;
use super::{Step, StepState, Transcript};
use crate::app_life::{Summary, confirm};
use crate::dialogs::Request;
use crate::i18n::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperState {
    Pending,
    Working,
    /// A permission request is pending for it or one of its calls.
    WaitsForYou,
    Done,
    Failed,
    Stopped,
}

impl HelperState {
    /// Working, or waiting for an answer.
    pub fn running(self) -> bool {
        matches!(self, HelperState::Working | HelperState::WaitsForYou)
    }

    pub fn label(self) -> String {
        t(match self {
            HelperState::Pending => "conversation.helper.pending",
            HelperState::Working => "conversation.helper.working",
            HelperState::WaitsForYou => "conversation.helper.waits",
            HelperState::Done => "conversation.helper.done",
            HelperState::Failed => "conversation.helper.failed",
            HelperState::Stopped => "conversation.helper.stopped",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Helper {
    pub id: String,
    pub name: String,
    pub state: HelperState,
    /// What it is doing now: its latest call still working.
    pub step: Option<String>,
    pub steps: usize,
}

impl Helper {
    /// What it is doing, or how it ended.
    pub fn line(&self) -> String {
        let more = match &self.step {
            Some(step) if self.state.running() => step.clone(),
            _ => plural("conversation.helper.steps", self.steps),
        };
        format!("{} · {more}", self.state.label())
    }
}

/// "1 trabajando · 2 terminados": only the states someone is in.
pub fn summary(helpers: &[Helper]) -> String {
    let states = [
        (HelperState::Working, "conversation.helper.count.working"),
        (HelperState::WaitsForYou, "conversation.helper.count.waits"),
        (HelperState::Done, "conversation.helper.count.done"),
        (HelperState::Failed, "conversation.helper.count.failed"),
        (HelperState::Stopped, "conversation.helper.count.stopped"),
        (HelperState::Pending, "conversation.helper.count.pending"),
    ];
    let counts = states.into_iter().filter_map(|(state, key)| {
        let n = helpers.iter().filter(|h| h.state == state).count();
        (n > 0).then(|| plural(key, n))
    });
    counts.collect::<Vec<_>>().join(" · ")
}

impl Transcript {
    /// Those started in the current turn, which the chip counts.
    pub fn turn_helpers(&self) -> Vec<Helper> {
        self.helpers_from(self.turn_from)
    }

    fn children<'a>(&'a self, id: &'a str) -> impl Iterator<Item = &'a Step> {
        self.items.iter().filter_map(move |i| match i {
            super::Item::Step(s) if s.call.parent.as_deref() == Some(id) => Some(s),
            _ => None,
        })
    }

    /// One per tool call that has others nested under it, in call order.
    pub fn helpers(&self) -> Vec<Helper> {
        self.helpers_from(0)
    }

    /// The helpers whose call is at `from` or later in the items.
    pub(super) fn helpers_from(&self, from: usize) -> Vec<Helper> {
        let waiting = self.pending.as_ref().map(|p| p.call_id.as_str());
        self.items[from.min(self.items.len())..]
            .iter()
            .filter_map(|i| match i {
                super::Item::Step(s) if self.children(&s.call.id).next().is_some() => Some(s),
                _ => None,
            })
            .map(|s| {
                let id = s.call.id.as_str();
                let asks =
                    waiting.is_some_and(|w| w == id || self.children(id).any(|c| c.call.id == w));
                let state = match s.call.state {
                    _ if self.stopped.iter().any(|x| x == id) => HelperState::Stopped,
                    StepState::Done => HelperState::Done,
                    StepState::Failed => HelperState::Failed,
                    _ if asks => HelperState::WaitsForYou,
                    StepState::Working => HelperState::Working,
                    StepState::Pending => HelperState::Pending,
                };
                Helper {
                    id: id.into(),
                    name: s.call.title.clone(),
                    state,
                    step: self
                        .children(id)
                        .filter(|c| c.call.state == StepState::Working)
                        .last()
                        .map(|c| c.call.title.clone()),
                    steps: self.children(id).count(),
                }
            })
            .collect()
    }

    /// The view stops showing the helper as running. Reaching the agent is a hypothesis.
    pub fn stop_helper(&mut self, id: &str) {
        self.stopped.push(id.into());
    }

    /// Result cards: only a helper that ended by itself leaves one.
    pub fn helper_results(&self) -> Vec<Helper> {
        let ended = |h: &Helper| matches!(h.state, HelperState::Done | HelperState::Failed);
        self.helpers().into_iter().filter(ended).collect()
    }

    /// What quitting would leave running, to add to the window's summary:
    /// the agent if it works, and its helpers that do.
    pub fn add_to_quit(&self, summary: &mut Summary) {
        let helpers = self.helpers();
        summary.helpers += helpers.iter().filter(|h| h.state.running()).count();
        if matches!(
            self.led(),
            super::Led::Thinking | super::Led::Tool | super::Led::Waiting
        ) {
            summary.agents += 1;
        }
    }
}

/// "Detener ayudante": a destructive confirm that starts on Cancel, so
/// Enter and Esc stop nothing (the dialog host's rule).
pub fn stop_request(opener: &str) -> Request {
    confirm("stop-helper", "stop", opener)
}
