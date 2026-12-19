//! Keys (#8): the action registry, chords, the keymap file, the leader key and
//! the palette filter. Pure: the app reads the file and draws.

use std::fmt;

use toml::Table;

use crate::i18n::t;

/// A palette chip. `Settings` is the "Ajustes" chip: app, window and terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Panes,
    Agents,
    Review,
    Git,
    Settings,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Panes,
        Category::Agents,
        Category::Review,
        Category::Git,
        Category::Settings,
    ];

    /// The copy key of the chip.
    pub fn key(self) -> &'static str {
        match self {
            Category::Panes => "keys.chip.panes",
            Category::Agents => "keys.chip.agents",
            Category::Review => "keys.chip.review",
            Category::Git => "keys.chip.git",
            Category::Settings => "keys.chip.settings",
        }
    }
}

/// What an action needs before it can run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Open,
    /// An agent in the focused pane.
    Agent,
    /// A pane closed this run (#37).
    Reopen,
    /// The tree came from core's `model` (G1): core splits, closes and moves.
    Model,
    /// A feature of another issue that is not built yet.
    Pending,
}

/// One entry of the registry. `leader` is the path after the leader chord:
/// one letter, or `"a n"` for a letter inside the level `a`.
pub struct Action {
    pub id: &'static str,
    pub category: Category,
    pub chord: Option<&'static str>,
    pub leader: Option<&'static str>,
    pub gate: Gate,
}

impl Action {
    pub fn enabled(&self, ctx: &Context) -> bool {
        match self.gate {
            Gate::Open => true,
            Gate::Agent => ctx.agent_in_pane,
            Gate::Reopen => ctx.can_reopen,
            Gate::Model => ctx.model,
            Gate::Pending => false,
        }
    }
}

/// What the enabled predicates read from the window.
pub struct Context {
    pub agent_in_pane: bool,
    /// A pane closed this run can come back (#37).
    pub can_reopen: bool,
    /// The tree came from core's `model` (G1): it can split, close and the like.
    pub model: bool,
}

const fn a(
    id: &'static str,
    category: Category,
    chord: Option<&'static str>,
    leader: Option<&'static str>,
    gate: Gate,
) -> Action {
    Action {
        id,
        category,
        chord,
        leader,
        gate,
    }
}

use Category::{Agents, Git, Panes, Review, Settings};
use Gate::{Agent, Model, Open, Pending, Reopen};

/// The single list of actions: the palette, the leader and the file share it.
/// The order is the order of the leader cells and of the palette.
pub const ACTIONS: &[Action] = &[
    a("pane.split_right", Panes, Some("cmd-d"), Some("v"), Model),
    a(
        "pane.split_down",
        Panes,
        Some("cmd-shift-d"),
        Some("s"),
        Model,
    ),
    a("pane.close", Panes, Some("cmd-w"), Some("x"), Model),
    a("pane.reopen", Panes, Some("cmd-alt-t"), None, Reopen),
    a(
        "pane.zoom",
        Panes,
        Some("cmd-shift-enter"),
        Some("z"),
        Pending,
    ),
    a(
        "pane.go_left",
        Panes,
        Some("cmd-alt-left"),
        Some("h"),
        Model,
    ),
    a(
        "pane.go_right",
        Panes,
        Some("cmd-alt-right"),
        Some("l"),
        Model,
    ),
    a("pane.go_up", Panes, Some("cmd-alt-up"), None, Model),
    a("pane.go_down", Panes, Some("cmd-alt-down"), None, Model),
    a(
        "pane.swap_left",
        Panes,
        Some("cmd-alt-shift-left"),
        None,
        Model,
    ),
    a(
        "pane.swap_right",
        Panes,
        Some("cmd-alt-shift-right"),
        None,
        Model,
    ),
    a("pane.swap_up", Panes, Some("cmd-alt-shift-up"), None, Model),
    a(
        "pane.swap_down",
        Panes,
        Some("cmd-alt-shift-down"),
        None,
        Model,
    ),
    a(
        "pane.resize_left",
        Panes,
        Some("cmd-ctrl-shift-left"),
        None,
        Model,
    ),
    a(
        "pane.resize_right",
        Panes,
        Some("cmd-ctrl-shift-right"),
        None,
        Model,
    ),
    a(
        "pane.resize_up",
        Panes,
        Some("cmd-ctrl-shift-up"),
        None,
        Model,
    ),
    a(
        "pane.resize_down",
        Panes,
        Some("cmd-ctrl-shift-down"),
        None,
        Model,
    ),
    a("tab.new", Panes, Some("cmd-t"), Some("t"), Model),
    a("tab.close", Panes, Some("cmd-shift-w"), None, Model),
    a("tab.next", Panes, Some("ctrl-tab"), None, Open),
    a("tab.prev", Panes, Some("ctrl-shift-tab"), None, Open),
    a("tab.rename", Panes, Some("f2"), None, Model),
    a("tab.select_1", Panes, Some("cmd-1"), None, Open),
    a("tab.select_2", Panes, Some("cmd-2"), None, Open),
    a("tab.select_3", Panes, Some("cmd-3"), None, Open),
    a("tab.select_4", Panes, Some("cmd-4"), None, Open),
    a("tab.select_5", Panes, Some("cmd-5"), None, Open),
    a("tab.select_6", Panes, Some("cmd-6"), None, Open),
    a("tab.select_7", Panes, Some("cmd-7"), None, Open),
    a("tab.select_8", Panes, Some("cmd-8"), None, Open),
    a("tab.select_9", Panes, Some("cmd-9"), None, Open),
    a("space.new", Panes, Some("cmd-n"), Some("n"), Model),
    a("space.next", Panes, Some("cmd-alt-]"), None, Open),
    a("space.prev", Panes, Some("cmd-alt-["), None, Open),
    a("space.rename", Panes, Some("shift-f2"), None, Model),
    a("space.select_1", Panes, Some("ctrl-alt-1"), None, Open),
    a("space.select_2", Panes, Some("ctrl-alt-2"), None, Open),
    a("space.select_3", Panes, Some("ctrl-alt-3"), None, Open),
    a("space.select_4", Panes, Some("ctrl-alt-4"), None, Open),
    a("space.select_5", Panes, Some("ctrl-alt-5"), None, Open),
    a("space.select_6", Panes, Some("ctrl-alt-6"), None, Open),
    a("space.select_7", Panes, Some("ctrl-alt-7"), None, Open),
    a("space.select_8", Panes, Some("ctrl-alt-8"), None, Open),
    a("space.select_9", Panes, Some("ctrl-alt-9"), None, Open),
    a("layout.toggle_sidebar", Panes, Some("cmd-b"), None, Open),
    a("agent.open", Agents, None, Some("a o"), Agent),
    a("agent.next_waiting", Agents, None, Some("a n"), Open),
    a("agent.stop", Agents, None, Some("a s"), Agent),
    a("agent.review", Agents, None, Some("a r"), Agent),
    a("agent.list", Agents, None, Some("a d"), Open),
    a("agent.usage", Agents, None, Some("a u"), Open),
    a("decisions.next", Agents, Some("cmd-j"), None, Open),
    a("review.open", Review, Some("cmd-shift-r"), Some("r"), Open),
    a("inbox.open", Review, None, Some("i"), Open),
    a("plan.open", Agents, Some("cmd-shift-l"), None, Open),
    a("conversation.open", Agents, None, None, Open),
    a("kanban.open", Agents, Some("cmd-shift-b"), None, Open),
    a("app.palette", Settings, Some("cmd-k"), Some("k"), Open),
    a("git.open", Git, None, Some("g"), Open),
    a("layout.toggle_right", Panes, None, Some("e"), Open),
    a("app.settings", Settings, Some("cmd-,"), Some(","), Open),
    // cmd-shift-o is history.open (#41, the History board); the welcome is in the palette.
    a("onboarding.open", Settings, None, None, Open),
    a("history.open", Agents, Some("cmd-shift-o"), None, Open),
    a("hub.open", Settings, Some("cmd-shift-a"), None, Open),
    a("hub.open_overview", Settings, None, None, Open),
    a("hub.open_backups", Settings, None, None, Open),
    a("hub.open_guard", Settings, None, None, Open),
    a("hub.open_secrets", Settings, None, None, Open),
    a("hub.open_relay", Settings, None, None, Open),
    a("hub.open_notes", Settings, None, None, Open),
    a("hub.open_memory", Settings, None, None, Open),
    a("hub.open_skills", Settings, None, None, Open),
    a("hub.open_decks", Settings, None, None, Open),
    a("hub.open_release", Settings, None, None, Pending),
    a("app.help", Settings, Some("cmd-/"), Some("?"), Open),
    a("leader.open", Settings, Some("ctrl-space"), None, Open),
    a("app.quit", Settings, Some("cmd-q"), None, Open),
    a("app.hide", Settings, Some("cmd-h"), None, Open),
    a("window.minimize", Settings, Some("cmd-m"), None, Open),
    a("app.zoom_in", Settings, Some("cmd-="), None, Open),
    a("app.zoom_out", Settings, Some("cmd--"), None, Open),
    a("app.zoom_reset", Settings, Some("cmd-0"), None, Open),
    a("terminal.search", Settings, Some("cmd-f"), None, Open),
    a(
        "terminal.select_all",
        Settings,
        Some("cmd-a"),
        None,
        Pending,
    ),
    a("panels.pin", Settings, Some("cmd-shift-p"), None, Open),
    a("terminal.copy", Settings, Some("cmd-c"), None, Open),
    a("terminal.paste", Settings, Some("cmd-v"), None, Open),
    a("terminal.word_left", Settings, Some("alt-left"), None, Open),
    a(
        "terminal.word_right",
        Settings,
        Some("alt-right"),
        None,
        Open,
    ),
    a(
        "terminal.delete_word",
        Settings,
        Some("alt-backspace"),
        None,
        Open,
    ),
    a(
        "terminal.line_start",
        Settings,
        Some("cmd-left"),
        None,
        Open,
    ),
    a("terminal.line_end", Settings, Some("cmd-right"), None, Open),
    a(
        "terminal.delete_line",
        Settings,
        Some("cmd-backspace"),
        None,
        Open,
    ),
];

pub fn action(id: &str) -> Option<&'static Action> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// The bytes a terminal action sends to the shell, as readline expects them.
pub fn terminal_bytes(id: &str) -> Option<&'static [u8]> {
    Some(match id {
        "terminal.word_left" => b"\x1bb",
        "terminal.word_right" => b"\x1bf",
        "terminal.delete_word" => b"\x1b\x7f",
        "terminal.line_start" => b"\x01",
        "terminal.line_end" => b"\x05",
        "terminal.delete_line" => b"\x15",
        _ => return None,
    })
}

/// `j` and `k` move a list by one, unless a text input has the focus.
pub fn list_move(key: &str, text_focus: bool) -> Option<i32> {
    match (key, text_focus) {
        ("j", false) => Some(1),
        ("k", false) => Some(-1),
        _ => None,
    }
}

// Chords

/// One key with its modifiers; `key` is a single character or a name such as
/// `enter`, `left` or `f2`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: String,
}

const NAMED: &[&str] = &[
    "enter",
    "escape",
    "space",
    "tab",
    "backspace",
    "delete",
    "left",
    "right",
    "up",
    "down",
    "home",
    "end",
    "pageup",
    "pagedown",
];

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n))
}

impl Chord {
    /// `cmd-shift-d`: modifiers in any order, then the key. Anything but a
    /// function key needs `cmd`, `ctrl` or `alt`, or it would eat typing.
    pub fn parse(text: &str) -> Result<Chord, String> {
        let mut rest = text.to_lowercase();
        let mut chord = Chord {
            cmd: false,
            ctrl: false,
            alt: false,
            shift: false,
            key: String::new(),
        };
        loop {
            let flag = [
                ("cmd-", &mut chord.cmd),
                ("ctrl-", &mut chord.ctrl),
                ("alt-", &mut chord.alt),
                ("shift-", &mut chord.shift),
            ]
            .into_iter()
            .find(|(prefix, _)| rest.starts_with(prefix));
            match flag {
                Some((prefix, flag)) => {
                    *flag = true;
                    rest.drain(..prefix.len());
                }
                None => break,
            }
        }
        let single = rest.chars().count() == 1 && !rest.contains(char::is_whitespace);
        if !(single || NAMED.contains(&rest.as_str()) || is_function_key(&rest)) {
            return Err(format!("{rest:?} is not a key"));
        }
        if !is_function_key(&rest) && !(chord.cmd || chord.ctrl || chord.alt) {
            return Err("needs cmd, ctrl or alt".to_string());
        }
        chord.key = rest;
        Ok(chord)
    }

    /// Linux has no cmd: it is ctrl there.
    fn on(mut self, mac: bool) -> Chord {
        if !mac && self.cmd {
            self.cmd = false;
            self.ctrl = true;
            // Ctrl+C and Ctrl+V are the shell's; copy and paste take Ctrl+Shift.
            if matches!(self.key.as_str(), "c" | "v") {
                self.shift = true;
            }
        }
        self
    }

    /// `⌘⇧D` on macOS, `Ctrl+Shift+D` elsewhere.
    pub fn glyphs(&self, mac: bool) -> String {
        let key = match self.key.as_str() {
            "enter" => "↵".to_string(),
            "escape" => "Esc".to_string(),
            "space" => t("keys.key.space"),
            "tab" => "⇥".to_string(),
            "backspace" => "⌫".to_string(),
            "delete" => "⌦".to_string(),
            "left" => "←".to_string(),
            "right" => "→".to_string(),
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            other => other.to_uppercase(),
        };
        let mods = [
            (self.cmd, "⌘", "Cmd"),
            (self.ctrl, "⌃", "Ctrl"),
            (self.alt, "⌥", "Alt"),
            (self.shift, "⇧", "Shift"),
        ];
        let mut parts: Vec<&str> = mods
            .iter()
            .filter(|m| m.0)
            .map(|m| if mac { m.1 } else { m.2 })
            .collect();
        parts.push(&key);
        parts.join(if mac { "" } else { "+" })
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (on, name) in [
            (self.cmd, "cmd"),
            (self.ctrl, "ctrl"),
            (self.alt, "alt"),
            (self.shift, "shift"),
        ] {
            if on {
                write!(f, "{name}-")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

// The keymap file

/// A problem in `desktop-keys.toml`: the value (or the file), the action and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyError {
    pub key: String,
    pub action: String,
    pub reason: String,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?} for {}: {}", self.key, self.action, self.reason)
    }
}

/// The chord of each action, after the file; `errors` are what it got wrong.
#[derive(Clone, Debug)]
pub struct Keymap {
    chords: Vec<(&'static str, Option<Chord>)>,
    pub errors: Vec<KeyError>,
    pub mac: bool,
}

impl Keymap {
    /// The defaults with the overrides of `[bindings]` in `text`. A bad entry or
    /// a conflict is reported in `errors` and the defaults stay for it.
    pub fn load(text: &str, mac: bool) -> Keymap {
        let defaults: Vec<(&'static str, Option<Chord>)> = ACTIONS
            .iter()
            .map(|a| {
                let chord = a.chord.and_then(|c| Chord::parse(c).ok());
                (a.id, chord.map(|c| c.on(mac)))
            })
            .collect();
        let mut keymap = Keymap {
            chords: defaults.clone(),
            errors: Vec::new(),
            mac,
        };
        match text.parse::<Table>() {
            Ok(table) => keymap.apply(&table, &defaults),
            Err(err) => keymap.errors.push(KeyError {
                key: String::new(),
                action: "desktop-keys.toml".to_string(),
                reason: err.message().to_string(),
            }),
        }
        keymap
    }

    fn apply(&mut self, table: &Table, defaults: &[(&'static str, Option<Chord>)]) {
        let Some(bindings) = table.get("bindings").and_then(|b| b.as_table()) else {
            return;
        };
        let mut overridden = Vec::new();
        for (id, value) in bindings {
            let text = value.as_str().unwrap_or_default();
            let fail = |reason: String| KeyError {
                key: text.to_string(),
                action: id.clone(),
                reason,
            };
            let Some(slot) = self.chords.iter_mut().find(|(i, _)| i == id) else {
                self.errors.push(fail("unknown action".to_string()));
                continue;
            };
            if !value.is_str() {
                self.errors
                    .push(fail("the value is not a string".to_string()));
                continue;
            }
            // An empty string removes the default binding.
            let chord = match text {
                "" => Ok(None),
                _ => Chord::parse(text).map(|c| Some(c.on(self.mac))),
            };
            match chord {
                Ok(chord) => {
                    slot.1 = chord;
                    overridden.push(slot.0);
                }
                Err(reason) => self.errors.push(fail(reason)),
            }
        }
        self.resolve_conflicts(&overridden, defaults);
    }

    /// A chord on two actions is an error naming both; the overrides in it go
    /// back to their defaults, so neither action changes.
    fn resolve_conflicts(
        &mut self,
        overridden: &[&'static str],
        defaults: &[(&'static str, Option<Chord>)],
    ) {
        loop {
            let clash = self.chords.iter().find_map(|(_, chord)| {
                let chord = chord.as_ref()?;
                let ids: Vec<&'static str> = self
                    .chords
                    .iter()
                    .filter(|(_, c)| c.as_ref() == Some(chord))
                    .map(|(id, _)| *id)
                    .collect();
                (ids.len() > 1).then(|| (chord.clone(), ids))
            });
            let Some((chord, ids)) = clash else { return };
            self.errors.push(KeyError {
                key: chord.to_string(),
                action: ids.join(" and "),
                reason: "bound to the same keys".to_string(),
            });
            let reverted: Vec<_> = ids.iter().filter(|id| overridden.contains(id)).collect();
            if reverted.is_empty() {
                return;
            }
            for id in reverted {
                if let Some(slot) = self.chords.iter_mut().find(|(i, _)| i == id)
                    && let Some(default) = defaults.iter().find(|(i, _)| i == id)
                {
                    slot.1 = default.1.clone();
                }
            }
        }
    }

    pub fn action_for(&self, chord: &Chord) -> Option<&'static str> {
        self.chords
            .iter()
            .find(|(_, c)| c.as_ref() == Some(chord))
            .map(|(id, _)| *id)
    }

    pub fn chord_of(&self, id: &str) -> Option<&Chord> {
        self.chords
            .iter()
            .find(|(i, _)| *i == id)
            .and_then(|(_, c)| c.as_ref())
    }

    /// What the palette shows for `action`: its chord, or the leader path.
    pub fn binding(&self, action: &Action) -> String {
        if let Some(chord) = self.chord_of(action.id) {
            return chord.glyphs(self.mac);
        }
        let Some(path) = action.leader else {
            return String::new();
        };
        match self.chord_of("leader.open") {
            Some(leader) => format!("{} {path}", leader.glyphs(self.mac)),
            None => path.to_string(),
        }
    }
}

// The palette

/// One palette row.
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: &'static str,
    pub name: String,
    pub category: Category,
    pub binding: String,
    pub enabled: bool,
}

/// Every action of the registry as a palette row, in registry order.
pub fn entries(keymap: &Keymap, ctx: &Context) -> Vec<Entry> {
    ACTIONS
        .iter()
        .map(|a| Entry {
            id: a.id,
            name: t(&format!("keys.action.{}", a.id)),
            category: a.category,
            binding: keymap.binding(a),
            enabled: a.enabled(ctx),
        })
        .collect()
}

fn fold(c: char) -> char {
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'á' | 'à' | 'ä' => 'a',
        'é' | 'è' | 'ë' => 'e',
        'í' | 'ì' | 'ï' => 'i',
        'ó' | 'ò' | 'ö' => 'o',
        'ú' | 'ù' | 'ü' => 'u',
        'ñ' => 'n',
        other => other,
    }
}

/// How well `query` matches `name` as a subsequence; `None` when it does not.
/// Runs, word starts and an early start score higher.
fn score(name: &str, query: &[char]) -> Option<i32> {
    let name: Vec<char> = name.chars().map(fold).collect();
    let mut total = 0;
    let mut at = 0;
    let mut last: Option<usize> = None;
    for &q in query {
        let found = (at..name.len()).find(|&i| name[i] == q)?;
        total += 10;
        if last.is_some_and(|l| l + 1 == found) {
            total += 15;
        }
        if found == 0 || name[found - 1] == ' ' {
            total += 12;
        }
        total -= i32::try_from(found - last.map_or(0, |l| l + 1)).unwrap_or(i32::MAX) / 4;
        last = Some(found);
        at = found + 1;
    }
    Some(total)
}

/// The indices of `entries` to show: in `category` (all when `None`), matching
/// `query` best first. An empty query lists the `recent` ids first, then the
/// registry order. Disabled rows go last.
pub fn filter(
    entries: &[Entry],
    query: &str,
    category: Option<Category>,
    recent: &[&str],
) -> Vec<usize> {
    let query: Vec<char> = query
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(fold)
        .collect();
    let mut hits: Vec<(usize, i32)> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| category.is_none_or(|c| c == e.category))
        .filter_map(|(i, e)| {
            let rank = if query.is_empty() {
                recent
                    .iter()
                    .position(|id| *id == e.id)
                    .map_or(0, |r| 1000 - i32::try_from(r).unwrap_or(0))
            } else {
                score(&e.name, &query)?
            };
            Some((i, rank))
        })
        .collect();
    hits.sort_by_key(|&(i, rank)| (!entries[i].enabled, -rank, i));
    hits.into_iter().map(|(i, _)| i).collect()
}

// The leader key

/// A key press while the leader island is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeaderKey {
    Char(char),
    Back,
    Escape,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    /// The island closes and the action runs.
    Run(&'static str),
    Closed,
}

/// A cell of the island: a letter and either an action or a level.
#[derive(Clone, Debug)]
pub struct Cell {
    pub key: char,
    /// The copy key of the label.
    pub label: String,
    pub group: bool,
    pub action: Option<&'static str>,
    pub enabled: bool,
}

/// The island's state: closed, or open at the root or inside a level. There is
/// no timer: only a key closes it.
#[derive(Clone, Debug, Default)]
pub struct Leader {
    open: bool,
    level: Option<char>,
}

fn path_of(action: &Action) -> Vec<char> {
    action
        .leader
        .iter()
        .flat_map(|p| p.split_whitespace())
        .filter_map(|s| s.chars().next())
        .collect()
}

impl Leader {
    pub fn open(&mut self) {
        self.open = true;
        self.level = None;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The copy key of the island's title: the root's or the level's.
    pub fn title_key(&self) -> String {
        match self.level {
            Some(c) => format!("keys.leader.group.{c}"),
            None => "keys.leader.title".to_string(),
        }
    }

    /// The level the island is in, `None` at the root.
    pub fn level(&self) -> Option<char> {
        self.level
    }

    pub fn cells(&self, ctx: &Context) -> Vec<Cell> {
        let mut cells: Vec<Cell> = Vec::new();
        for action in ACTIONS {
            let path = path_of(action);
            let (key, leaf) = match (self.level, path.as_slice()) {
                (None, [k]) => (*k, true),
                (None, [k, ..]) => (*k, false),
                (Some(l), [p, k]) if *p == l => (*k, true),
                _ => continue,
            };
            if leaf {
                cells.push(Cell {
                    key,
                    label: format!("keys.leader.{}", action.id),
                    group: false,
                    action: Some(action.id),
                    enabled: action.enabled(ctx),
                });
            } else if !cells.iter().any(|c| c.key == key) {
                cells.push(Cell {
                    key,
                    label: format!("keys.leader.group.{key}"),
                    group: true,
                    action: None,
                    enabled: true,
                });
            }
        }
        cells
    }

    pub fn press(&mut self, key: LeaderKey, ctx: &Context) -> Outcome {
        match key {
            LeaderKey::Escape => {
                self.open = false;
                self.level = None;
                Outcome::Closed
            }
            LeaderKey::Back => {
                self.level = None;
                Outcome::Stay
            }
            LeaderKey::Char(c) => {
                let Some(cell) = self.cells(ctx).into_iter().find(|cell| cell.key == c) else {
                    return Outcome::Stay;
                };
                match cell.action {
                    None => {
                        self.level = Some(c);
                        Outcome::Stay
                    }
                    Some(id) if cell.enabled => {
                        self.open = false;
                        self.level = None;
                        Outcome::Run(id)
                    }
                    Some(_) => Outcome::Stay,
                }
            }
        }
    }
}

// The palette's own state

/// What a key does in the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Run,
    NextChip,
    Close,
    Erase,
}

/// The palette's key names (GPUI's) to what they do.
pub fn nav(key: &str) -> Option<Nav> {
    Some(match key {
        "up" => Nav::Up,
        "down" => Nav::Down,
        "enter" => Nav::Run,
        "tab" => Nav::NextChip,
        "escape" => Nav::Close,
        "backspace" => Nav::Erase,
        _ => return None,
    })
}

/// The leader's key names and typed text to a `LeaderKey`: Esc, Backspace, or
/// the one character typed.
pub fn leader_key(key: &str, text: Option<&str>) -> Option<LeaderKey> {
    match key {
        "escape" => Some(LeaderKey::Escape),
        "backspace" => Some(LeaderKey::Back),
        _ => {
            let mut chars = text?.chars();
            let c = chars.next().filter(|c| !c.is_control())?;
            chars.next().is_none().then_some(LeaderKey::Char(c))
        }
    }
}

/// The palette's query, chip and selection.
#[derive(Clone, Debug, Default)]
pub struct Palette {
    pub query: String,
    /// `None` is the "Todo" chip.
    pub chip: Option<Category>,
    pub selected: usize,
}

impl Palette {
    /// ⇥: the next chip, and back to "Todo" after the last.
    pub fn next_chip(&mut self) {
        self.chip = match self.chip {
            None => Category::ALL.first().copied(),
            Some(c) => Category::ALL
                .iter()
                .position(|x| *x == c)
                .and_then(|i| Category::ALL.get(i + 1))
                .copied(),
        };
        self.selected = 0;
    }

    /// Typed `text`. While the query is empty `j` and `k` move the selection
    /// (the field has no text yet); anything else is typed.
    pub fn input(&mut self, text: &str, rows: usize) {
        if self.query.is_empty()
            && let Some(delta) = list_move(text, false)
        {
            self.move_by(delta, rows);
            return;
        }
        self.query.push_str(text);
        self.selected = 0;
    }

    pub fn erase(&mut self) {
        self.query.pop();
        self.selected = 0;
    }

    /// Moves the selection by `delta` inside a list of `rows`.
    pub fn move_by(&mut self, delta: i32, rows: usize) {
        let last = rows.saturating_sub(1);
        let to = i64::try_from(self.selected).unwrap_or(0) + i64::from(delta);
        self.selected = usize::try_from(to.max(0)).unwrap_or(0).min(last);
    }

    /// The action `↵` runs: the selected hit, when it is enabled.
    pub fn run(&self, entries: &[Entry], hits: &[usize]) -> Option<&'static str> {
        let entry = &entries[*hits.get(self.selected)?];
        entry.enabled.then_some(entry.id)
    }
}
