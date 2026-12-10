//! What the app knows of one terminal: its screen, where its stream is, and
//! whether it exited. Pure: events in, state out.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_protocol::events::Event;
use aval_desktop_protocol::stream::{Apply, TerminalStream};
use aval_desktop_protocol::types::TerminalState;

use super::screen::{Screen, Size};

pub struct Pane {
    id: String,
    pub screen: Screen,
    stream: TerminalStream,
    /// `Some(code)` once the terminal exited; the code is `None` when core sent none.
    exit: Option<Option<i32>>,
    /// The last state seen, from `ls` or a `state` op.
    state: Option<TerminalState>,
    /// Set when the terminal went `restoring` to `alive`.
    resend: bool,
}

impl Pane {
    pub fn new(id: &str, size: Size) -> Self {
        Pane {
            id: id.to_owned(),
            screen: Screen::new(size),
            stream: TerminalStream::default(),
            exit: None,
            state: None,
            resend: false,
        }
    }

    /// Applies an event of the subscribed connection; true when the screen or
    /// the exit line changed and the view must repaint.
    pub fn on(&mut self, event: &Event) -> bool {
        match event {
            Event::TerminalOutput {
                terminal,
                data,
                seq,
            } if *terminal == self.id => match self.stream.output(*seq, data) {
                Apply::Reset(bytes) => {
                    self.screen.reset(*seq);
                    self.screen.feed(bytes);
                    true
                }
                Apply::Feed(bytes) => {
                    self.screen.feed(bytes);
                    true
                }
                Apply::Skip => false,
            },
            Event::TerminalResync { terminal, .. } | Event::TerminalGap { terminal, .. }
                if *terminal == self.id =>
            {
                self.stream.resync();
                false
            }
            Event::ModelChanged { change }
                if change.op == "state"
                    && change.pane.as_deref() == Some(&format!("{}.pane", self.id)) =>
            {
                let Some(state) = change.state else {
                    return false;
                };
                if state == TerminalState::Exited {
                    self.exit = Some(change.code);
                    self.state = Some(state);
                    return true;
                }
                self.set_state(state)
            }
            _ => false,
        }
    }

    /// The state `ls` reports; true when the screen changed.
    ///
    /// `restoring` to `alive` is a new stream (contract section 3): the pane
    /// clears and the next output counts from 0, with no `terminal.resync`.
    pub fn set_state(&mut self, state: TerminalState) -> bool {
        let new_stream =
            self.state == Some(TerminalState::Restoring) && state == TerminalState::Alive;
        self.state = Some(state);
        if new_stream {
            self.screen.reset(0);
            self.stream.resync();
            self.exit = None;
            self.resend = true;
        }
        new_stream
    }

    /// True once after the terminal went `restoring` to `alive`: core does not
    /// keep the size, so the view sends it again.
    pub fn take_resend(&mut self) -> bool {
        std::mem::take(&mut self.resend)
    }

    /// The last line of an exited terminal; `None` while it runs.
    pub fn exit_line(&self) -> Option<String> {
        let code = self.exit?;
        Some(match code {
            Some(code) => t_with("terminal.exited_code", &[("code", &code.to_string())]),
            None => t("terminal.exited"),
        })
    }
}
