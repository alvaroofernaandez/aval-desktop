//! The picker's state and keys, pure: the search text, the selection, the
//! rename field and the delete question. The view maps keys to these calls
//! and runs the [`Action`] they return.

use super::Record;

/// What the view does after a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Close,
    /// `session/load` this conversation (or focus it where it is open).
    Resume(String),
    /// Start a new conversation whose first message is this text.
    NewWith(String),
    Rename {
        id: String,
        title: String,
    },
    Delete(String),
    LoadMore,
}

/// Which button of the delete question has the focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Button {
    /// "Cancelar": where the focus starts.
    #[default]
    Cancel,
    Confirm,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    List,
    Rename {
        id: String,
        text: String,
    },
    Delete {
        id: String,
        focus: Button,
    },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Picker {
    pub query: String,
    pub selected: usize,
    /// Pages of 50 loaded.
    pub pages: usize,
    pub mode: Mode,
}

impl Picker {
    pub fn new() -> Self {
        Picker {
            pages: 1,
            ..Picker::default()
        }
    }

    /// Typed `text` into the search or the rename field.
    pub fn input(&mut self, text: &str) {
        match &mut self.mode {
            Mode::List => {
                self.query.push_str(text);
                self.selected = 0;
                self.pages = 1;
            }
            Mode::Rename { text: field, .. } => field.push_str(text),
            Mode::Delete { .. } => {}
        }
    }

    pub fn erase(&mut self) {
        match &mut self.mode {
            Mode::List => {
                self.query.pop();
                self.selected = 0;
                self.pages = 1;
            }
            Mode::Rename { text, .. } => {
                text.pop();
            }
            Mode::Delete { .. } => {}
        }
    }

    /// Moves the selection by `delta` inside `rows`; in the delete question it moves the focus.
    pub fn move_by(&mut self, delta: i32, rows: usize) {
        match &mut self.mode {
            Mode::List => {
                let to = i64::try_from(self.selected).unwrap_or(0) + i64::from(delta);
                self.selected = usize::try_from(to.max(0))
                    .unwrap_or(0)
                    .min(rows.saturating_sub(1));
            }
            Mode::Delete { focus, .. } => {
                *focus = if delta < 0 {
                    Button::Cancel
                } else {
                    Button::Confirm
                }
            }
            Mode::Rename { .. } => {}
        }
    }

    /// The hover icon "Renombrar".
    pub fn start_rename(&mut self, record: &Record) {
        self.mode = Mode::Rename {
            id: record.id.clone(),
            text: record.title.clone(),
        };
    }

    /// The hover icon "Eliminar": asks first, with the focus on "Cancelar".
    pub fn ask_delete(&mut self, record: &Record) {
        self.mode = Mode::Delete {
            id: record.id.clone(),
            focus: Button::Cancel,
        };
    }

    /// "Cargar anteriores".
    pub fn load_more(&mut self) -> Action {
        self.pages += 1;
        Action::LoadMore
    }

    /// `↵` with `selected` the record under the selection, if any.
    pub fn enter(&mut self, selected: Option<&Record>) -> Action {
        match std::mem::take(&mut self.mode) {
            Mode::List => match selected {
                Some(r) if super::can_resume(&r.agent) => Action::Resume(r.id.clone()),
                _ if self.query.trim().is_empty() => Action::None,
                _ => Action::NewWith(self.query.trim().to_string()),
            },
            Mode::Rename { id, text } => {
                if text.trim().is_empty() {
                    // An empty name is not saved: the field stays open.
                    self.mode = Mode::Rename { id, text };
                    return Action::None;
                }
                Action::Rename {
                    id,
                    title: text.trim().to_string(),
                }
            }
            Mode::Delete {
                id,
                focus: Button::Confirm,
            } => Action::Delete(id),
            Mode::Delete { .. } => Action::None,
        }
    }

    /// `Esc`: leaves the rename or the question; from the list, closes the picker.
    pub fn escape(&mut self) -> Action {
        match std::mem::take(&mut self.mode) {
            Mode::List => Action::Close,
            _ => Action::None,
        }
    }
}
