//! The message box rules: no I/O, no clock, no GPUI (issue #40). The view maps
//! keys to these calls and runs the returned `Action`.

pub mod mention;
pub mod picker;

use crate::conversation::SlashCommand;

/// The longest text one paste or message may add: 100 KB (hypothesis: the owner settles).
pub const MAX_TEXT: usize = 100 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// `session/prompt` with this text.
    Send(String),
    /// `session/cancel`.
    Cancel,
    /// A paste over `MAX_TEXT`: refused, the text is unchanged.
    TooLong,
    /// `session/set_mode` with this mode id.
    SetMode(String),
    /// Another agent: a new conversation.
    SwitchAgent(String),
    /// "Añade o quita agentes en Ajustes".
    OpenSettings,
}

#[derive(Default)]
pub struct Composer {
    text: String,
    queue: Vec<String>,
    commands: Vec<SlashCommand>,
    files: Vec<String>,
    picker: Option<picker::Picker>,
    selected: usize,
    menu_closed: bool,
    running: bool,
    locked: bool,
    offline: bool,
    armed: bool,
    /// The message in flight came from the queue, not from the draft.
    queued: bool,
}

impl Composer {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn queue(&self) -> &[String] {
        &self.queue
    }

    pub fn running(&self) -> bool {
        self.running
    }

    /// One Esc seen while running; the next one cancels.
    pub fn armed(&self) -> bool {
        self.armed
    }

    /// The commands of the last `available_commands_update`.
    pub fn set_commands(&mut self, commands: Vec<SlashCommand>) {
        self.commands = commands;
        self.selected = 0;
    }

    pub fn picker(&self) -> Option<&picker::Picker> {
        self.picker.as_ref()
    }

    /// Opens "Agente y modelo" with the agent `current` checked.
    pub fn open_agents(&mut self, current: &str) {
        self.picker = Some(picker::agents(current));
    }

    /// Opens the mode list: `(id, name)` pairs.
    pub fn open_modes(&mut self, available: &[(String, String)], current: Option<&str>) {
        self.picker = (!available.is_empty()).then(|| picker::modes(available, current));
    }

    /// The project files the `@` menu searches.
    pub fn set_files(&mut self, files: Vec<String>) {
        self.files = files;
    }

    /// The files the `@` menu lists: the last word starts with `@`.
    pub fn mention_menu(&self) -> Vec<&str> {
        match mention::query(&self.text) {
            Some(q) if !self.menu_closed && !self.locked => {
                mention::fuzzy(q, &self.files, mention::LIMIT)
            }
            _ => Vec::new(),
        }
    }

    /// The files of the text's `@` mentions: the prompt's resource links.
    pub fn mentions(&self, text: &str) -> Vec<&str> {
        mention::linked(text, &self.files)
    }

    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    pub fn offline(&self) -> bool {
        self.offline
    }

    /// Back online with nothing running, the queue's next message goes: no
    /// turn end is left to send it. The draft never goes by itself.
    pub fn set_offline(&mut self, offline: bool) -> Action {
        self.offline = offline;
        match offline || self.running {
            true => Action::None,
            false => self.next_queued(),
        }
    }

    fn next_queued(&mut self) -> Action {
        if self.offline || self.queue.is_empty() {
            return Action::None;
        }
        self.running = true;
        self.queued = true;
        Action::Send(self.queue.remove(0))
    }

    /// A `Send` that never left: the text returns where it came from and the
    /// box stops running, so nothing is lost.
    pub fn unsent(&mut self, text: String) {
        self.running = false;
        match self.queued {
            true => self.queue.insert(0, text),
            false if self.text.is_empty() => self.text = text,
            false => self.text = format!("{text}\n{}", self.text),
        }
    }

    pub fn set_running(&mut self, running: bool) {
        self.running = running;
        self.armed = false;
    }

    /// Typed characters, a paste, or the newline of Shift+Enter.
    pub fn insert(&mut self, s: &str) -> Action {
        if self.locked || self.picker.is_some() {
            return Action::None;
        }
        if self.text.len() + s.len() > MAX_TEXT {
            return Action::TooLong;
        }
        self.text.push_str(s);
        self.edited();
        Action::None
    }

    pub fn backspace(&mut self) {
        if !self.locked && self.picker.is_none() && self.text.pop().is_some() {
            self.edited();
        }
    }

    fn edited(&mut self) {
        self.selected = 0;
        self.menu_closed = false;
        self.armed = false;
    }

    /// The commands the `/` menu lists: only while the text is a single `/word`
    /// at the start, filtered by prefix. Empty means no menu.
    pub fn menu(&self) -> Vec<&str> {
        let Some(word) = self.text.strip_prefix('/') else {
            return Vec::new();
        };
        if self.menu_closed || self.locked || word.contains(char::is_whitespace) {
            return Vec::new();
        }
        let word = word.to_lowercase();
        let names = self.commands.iter().map(|c| c.name.as_str());
        names
            .filter(|n| n.to_lowercase().starts_with(&word))
            .collect()
    }

    /// The line the menu shows beside a command; empty when the agent sent none.
    pub fn describe(&self, name: &str) -> &str {
        let found = self.commands.iter().find(|c| c.name == name);
        found.map_or("", |c| c.description.as_str())
    }

    /// Either menu is showing.
    pub fn menu_open(&self) -> bool {
        self.picker.is_some() || !self.menu().is_empty() || !self.mention_menu().is_empty()
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn select(&mut self, delta: isize) {
        let n = match &self.picker {
            Some(p) => p.len(),
            None => self.menu().len().max(self.mention_menu().len()),
        };
        if let Some(p) = self.picker.as_mut() {
            p.selected = (p.selected as isize + delta).rem_euclid(n as isize) as usize;
        } else if n > 0 {
            self.selected = (self.selected as isize + delta).rem_euclid(n as isize) as usize;
        }
    }

    /// Enter: inserts the chosen command while the menu is open, else sends,
    /// or queues while the agent works. Blank text and an offline link never send.
    pub fn enter(&mut self) -> Action {
        if self.locked {
            return Action::None;
        }
        if let Some(picker) = self.picker.take() {
            return self.pick(picker);
        }
        if let Some(name) = self.menu().get(self.selected).map(|n| n.to_string()) {
            self.text = format!("/{name} ");
            self.edited();
            return Action::None;
        }
        if let Some(path) = self
            .mention_menu()
            .get(self.selected)
            .map(|p| p.to_string())
        {
            let at = self.text.len() - mention::query(&self.text).map_or(0, str::len);
            self.text.truncate(at);
            self.text.push_str(&format!("{path} "));
            self.edited();
            return Action::None;
        }
        if self.text.trim().is_empty() || self.offline {
            return Action::None;
        }
        // Leading indentation stays: only the tail is trimmed.
        let text = std::mem::take(&mut self.text).trim_end().to_string();
        self.edited();
        self.submit(text)
    }

    /// A message can go now, or wait in the queue.
    pub fn accepts(&self) -> bool {
        !self.locked && !self.offline
    }

    /// Sends `text` past the draft, which stays; queues while the agent works.
    pub fn submit(&mut self, text: String) -> Action {
        if !self.accepts() {
            return Action::None;
        }
        if self.running {
            self.queue.push(text);
            return Action::None;
        }
        self.running = true;
        self.queued = false;
        Action::Send(text)
    }

    /// Enter on a picker row.
    fn pick(&mut self, p: picker::Picker) -> Action {
        let Some(row) = p.rows.get(p.selected) else {
            return Action::OpenSettings;
        };
        match (p.kind, row.checked) {
            (_, true) => Action::None,
            (picker::Kind::Agent, _) => Action::SwitchAgent(row.value.clone()),
            (picker::Kind::Mode, _) => Action::SetMode(row.value.clone()),
        }
    }

    /// Esc: closes the menu; while running, the second press in a row cancels.
    /// The queue stays: the cancelled turn's end sends the next message.
    pub fn escape(&mut self) -> Action {
        if self.locked {
            return Action::None;
        }
        if self.picker.take().is_some() {
            return Action::None;
        }
        if self.menu_open() {
            self.menu_closed = true;
        } else if self.running {
            if self.armed {
                self.armed = false;
                return Action::Cancel;
            }
            self.armed = true;
        }
        Action::None
    }

    /// A turn ended, whatever its stop reason: the next queued message goes,
    /// one per turn end, unless the link is down (the queue waits).
    pub fn finished(&mut self) -> Action {
        self.armed = false;
        self.running = false;
        self.next_queued()
    }

    /// Removes one queued message (the strip's close icon, or Esc on the strip).
    pub fn unqueue(&mut self, index: usize) {
        if index < self.queue.len() {
            self.queue.remove(index);
        }
    }
}
