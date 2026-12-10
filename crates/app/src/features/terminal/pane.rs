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
}

impl Pane {
    pub fn new(id: &str, size: Size) -> Self {
        Pane {
            id: id.to_owned(),
            screen: Screen::new(size),
            stream: TerminalStream::default(),
            exit: None,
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
                    && change.state == Some(TerminalState::Exited)
                    && change.pane.as_deref() == Some(&format!("{}.pane", self.id)) =>
            {
                self.exit = Some(change.code);
                true
            }
            _ => false,
        }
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
