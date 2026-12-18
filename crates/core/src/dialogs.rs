//! The window dialog model: phases, one dialog at a time, focus and keys.

use std::collections::VecDeque;

pub mod ask;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Preview,
    Confirm,
    Run,
    Ok,
    Fail,
    Blocked,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IllegalJump {
    pub from: Phase,
    pub to: Phase,
}

impl Phase {
    /// The phase after `self`, or the jump that is not allowed.
    pub fn to(self, next: Phase) -> Result<Phase, IllegalJump> {
        let allowed = match self {
            Phase::Preview => matches!(
                next,
                Phase::Confirm | Phase::Fail | Phase::Blocked | Phase::Rejected
            ),
            Phase::Confirm => matches!(next, Phase::Run | Phase::Ok | Phase::Fail),
            Phase::Run => matches!(next, Phase::Ok | Phase::Fail),
            _ => false,
        };
        if allowed {
            Ok(next)
        } else {
            Err(IllegalJump {
                from: self,
                to: next,
            })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Cancel,
    Primary,
    Secondary,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub id: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    pub destructive: bool,
    /// Text fields before the buttons in the Tab order.
    pub fields: usize,
    /// Left to right: Cancel first, the primary last (at most three).
    pub buttons: Vec<Button>,
    /// What had the focus when the dialog opened; it gets it back on close.
    pub opener: String,
    pub phase: Phase,
}

impl Request {
    /// `alertdialog` if destructive, else `dialog` (Modals board).
    pub fn aria_role(&self) -> &'static str {
        if self.destructive {
            "alertdialog"
        } else {
            "dialog"
        }
    }

    fn targets(&self) -> Vec<Target> {
        let fields = (0..self.fields).map(Target::Field);
        let buttons = self.buttons.iter().map(|b| Target::Button(b.id.clone()));
        fields.chain(buttons).collect()
    }

    /// A destructive dialog starts on Cancel, the safe exit; a form on its
    /// first field; any other on the primary.
    fn first_focus(&self) -> usize {
        let wanted = if self.destructive {
            Role::Cancel
        } else if self.fields > 0 {
            return 0;
        } else {
            Role::Primary
        };
        let at = self.buttons.iter().position(|b| b.role == wanted);
        at.map_or(0, |i| self.fields + i)
    }

    fn primary(&self) -> Option<&Button> {
        self.buttons.iter().find(|b| b.role == Role::Primary)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Field(usize),
    Button(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Tab,
    ShiftTab,
    Esc,
    Enter,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Moved,
    /// Run this button.
    Activate(String),
    /// Closed; give the focus back to this opener.
    Close(String),
    Ignored,
}

#[derive(Debug)]
struct Open {
    request: Request,
    targets: Vec<Target>,
    at: usize,
}

impl Open {
    fn new(request: Request) -> Self {
        Open {
            targets: request.targets(),
            at: request.first_focus(),
            request,
        }
    }
}

/// One dialog at a time; a later request waits in a queue.
#[derive(Debug, Default)]
pub struct Host {
    open: Option<Open>,
    queue: VecDeque<Request>,
}

impl Host {
    /// Opens the request, or queues it. True if it opened now.
    pub fn request(&mut self, request: Request) -> bool {
        if self.open.is_some() {
            self.queue.push_back(request);
            return false;
        }
        self.open = Some(Open::new(request));
        true
    }

    pub fn current(&self) -> Option<&Request> {
        self.open.as_ref().map(|o| &o.request)
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn focus(&self) -> Option<&Target> {
        let open = self.open.as_ref()?;
        open.targets.get(open.at)
    }

    /// Moves the open dialog to `next`; an illegal jump is an error.
    pub fn advance(&mut self, next: Phase) -> Result<(), IllegalJump> {
        if let Some(open) = self.open.as_mut() {
            open.request.phase = open.request.phase.to(next)?;
        }
        Ok(())
    }

    /// Applies a key. While it runs the dialog takes none. On `Close` the
    /// next queued request opens in its place.
    pub fn key(&mut self, key: Key) -> Outcome {
        let Some(open) = self.open.as_mut() else {
            return Outcome::Ignored;
        };
        if open.request.phase == Phase::Run || open.targets.is_empty() {
            return Outcome::Ignored;
        }
        match key {
            Key::Tab | Key::ShiftTab => {
                let n = open.targets.len();
                let step = if key == Key::Tab { 1 } else { n - 1 };
                open.at = (open.at + step) % n;
                Outcome::Moved
            }
            // A destructive dialog never runs on a blind Enter: only the
            // primary the user moved to runs.
            Key::Enter => match open.request.primary() {
                Some(b) if !open.request.destructive => Outcome::Activate(b.id.clone()),
                Some(b) if open.targets.get(open.at) == Some(&Target::Button(b.id.clone())) => {
                    Outcome::Activate(b.id.clone())
                }
                _ => Outcome::Ignored,
            },
            Key::Esc => {
                let opener = open.request.opener.clone();
                self.open = self.queue.pop_front().map(Open::new);
                Outcome::Close(opener)
            }
        }
    }
}
