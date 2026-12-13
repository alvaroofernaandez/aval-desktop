//! `desktop.toml`: the settings and their rules (docs/build.md, Settings).
//! String in, string out; the app reads and writes the file.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::inbox::Inbox;
use toml::Table;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub terminal: Terminal,
    pub language: Language,
    pub motion: Motion,
    pub notifications: Notifications,
    pub water: Water,
    pub onboarding: Onboarding,
    pub keys: Keys,
    pub core: Core,
    pub editor: Editor,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub layout: Layout,
    pub theme: Theme,
    pub colors: Colors,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terminal {
    pub font_size: FontSize,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Language {
    pub app: AppLanguage,
    pub formats: Formats,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Motion {
    pub reduce: ReduceMotion,
    pub fades: bool,
    pub cursor_blink: bool,
    pub logo_animation: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Notifications {
    pub toast_on_done: bool,
    pub unread_badge: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Water {
    pub enabled: bool,
    pub interval_min: WaterInterval,
    pub wait_for_agent: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Onboarding {
    pub seen: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keys {
    pub style: KeyStyle,
}

/// The key preset the welcome asks for. Both presets bind the same keys until
/// the Vim preset is settled (#8).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyStyle {
    #[default]
    Standard,
    Vim,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Core {
    /// Empty: find `aval` on the login-shell `PATH` (ADR 0002).
    pub aval_path: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Full,
    Narrow,
    Focus,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Dark,
    Light,
    #[default]
    System,
}

/// An enum stored as a string: an unknown value reads as the default, so one
/// stale value never invalidates the file (and so is never saved over).
macro_rules! named_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name { $($(#[$vmeta])* $variant),+ }

        impl $name {
            /// Every value, in the order Ajustes lists them.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The value in `desktop.toml`.
            pub fn name(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            /// `None` for a value this version does not know.
            pub fn from_name(name: &str) -> Option<$name> {
                match name { $($text => Some($name::$variant),)+ _ => None }
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.name())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d)?;
                Ok($name::from_name(&text).unwrap_or_default())
            }
        }
    };
}

named_enum! {
    /// The terminal palette (`appearance.colors`); the chrome stays Tinta.
    Colors {
        #[default]
        Ink = "ink",
        Kanagawa = "kanagawa",
        Catppuccin = "catppuccin",
        TokyoNight = "tokyo-night",
        Gruvbox = "gruvbox",
        Dracula = "dracula",
        Nord = "nord",
        RosePine = "rose-pine",
        Solarized = "solarized",
        OneDark = "one-dark",
        Everforest = "everforest",
    }
}

named_enum! {
    /// `language.app`: `es` or `en`; anything else is `es`.
    AppLanguage {
        #[default]
        Es = "es",
        En = "en",
    }
}

named_enum! {
    /// `language.formats`: how numbers, dates and times are written.
    Formats {
        /// Follows `language.app`.
        App = "app",
        #[default]
        System = "system",
        EsEs = "es-ES",
        EnUs = "en-US",
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReduceMotion {
    #[default]
    System,
    Always,
    Never,
}

/// Whether motion is reduced: `always` is on, `never` is off, `system` follows
/// the OS flag.
pub fn reduce_motion(setting: ReduceMotion, os_flag: bool) -> bool {
    match setting {
        ReduceMotion::System => os_flag,
        ReduceMotion::Always => true,
        ReduceMotion::Never => false,
    }
}

/// Terminal font size in px, 9 to 24.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct FontSize(u8);

impl FontSize {
    pub fn new(px: u8) -> Option<Self> {
        (9..=24).contains(&px).then_some(FontSize(px))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

/// Minutes between water reminders: 30, 45, 60 or 90.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct WaterInterval(u8);

impl WaterInterval {
    pub fn new(min: u8) -> Option<Self> {
        [30, 45, 60, 90]
            .contains(&min)
            .then_some(WaterInterval(min))
    }

    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for Motion {
    fn default() -> Self {
        Motion {
            reduce: ReduceMotion::System,
            fades: true,
            cursor_blink: true,
            logo_animation: true,
        }
    }
}

impl Default for Notifications {
    fn default() -> Self {
        Notifications {
            toast_on_done: true,
            unread_badge: true,
        }
    }
}

impl Default for Water {
    fn default() -> Self {
        Water {
            enabled: false,
            interval_min: WaterInterval(45),
            wait_for_agent: true,
        }
    }
}

impl Default for FontSize {
    fn default() -> Self {
        FontSize(13)
    }
}

macro_rules! bounded {
    ($t:ident, $what:literal) => {
        impl TryFrom<u8> for $t {
            type Error = String;
            fn try_from(v: u8) -> Result<Self, String> {
                $t::new(v).ok_or_else(|| format!("{v} is not a valid {}", $what))
            }
        }

        impl From<$t> for u8 {
            fn from(v: $t) -> u8 {
                v.0
            }
        }
    };
}

bounded!(FontSize, "font size (9 to 24)");
bounded!(WaterInterval, "interval (30, 45, 60 or 90)");

/// The file as read: the settings, and the table they came from so unknown
/// keys survive a save.
#[derive(Debug)]
pub struct Loaded {
    pub settings: Settings,
    /// Why the file was refused; it is then never saved over.
    pub invalid: Option<String>,
    table: Table,
}

impl Loaded {
    /// `None` is a missing file.
    pub fn from_text(text: Option<&str>) -> Self {
        let parsed = text.map(|t| {
            let table: Table = t.parse().map_err(|e: toml::de::Error| e.to_string())?;
            let settings = Settings::deserialize(table.clone()).map_err(|e| e.to_string())?;
            Ok::<_, String>((settings, table))
        });
        match parsed {
            None => Loaded {
                settings: Settings::default(),
                invalid: None,
                table: Table::new(),
            },
            Some(Ok((settings, table))) => Loaded {
                settings,
                invalid: None,
                table,
            },
            Some(Err(why)) => Loaded {
                settings: Settings::default(),
                invalid: Some(why),
                table: Table::new(),
            },
        }
    }

    /// The file to write for `settings`, or `None` when the file on disk was
    /// invalid.
    pub fn render(&self, settings: &Settings) -> Option<String> {
        if self.invalid.is_some() {
            return None;
        }
        let typed = Table::try_from(settings).ok()?;
        let mut out = self.table.clone();
        for (section, values) in typed {
            match (out.get_mut(&section), values) {
                (Some(toml::Value::Table(have)), toml::Value::Table(new)) => have.extend(new),
                (_, values) => {
                    out.insert(section, values);
                }
            }
        }
        Some(out.to_string())
    }
}

/// `state.json`: what the app remembers between runs that is not a setting.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub window: Option<Window>,
    /// Split ratios per tab id, each between 0 and 1.
    pub splits: BTreeMap<String, Vec<f64>>,
    pub last_space: Option<String>,
    /// The update version the user chose to skip.
    pub skipped_version: Option<String>,
    /// Unix seconds of the last update check.
    pub last_check: Option<u64>,
    /// The bell's notices, so the list survives a restart (#10).
    pub inbox: Inbox,
    /// Which panels are shown (window shell).
    pub chrome: crate::shell::Chrome,
    /// The newest version the last check found, so the button shows again
    /// within the cache window.
    pub latest_version: Option<String>,
}

/// Wider or taller than any display: a corrupt value.
const MAX_SIDE: u32 = 16_384;

const SAVE_AFTER: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl State {
    /// `None` is a missing file. Anything unreadable gives the defaults.
    pub fn from_json(text: Option<&str>) -> Self {
        let Some(mut state) = text.and_then(|t| serde_json::from_str::<State>(t).ok()) else {
            return State::default();
        };
        state.window = state.window.filter(Window::plausible);
        state
            .splits
            .retain(|_, ratios| ratios.iter().all(|r| *r > 0.0 && *r < 1.0));
        state
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

impl Window {
    fn plausible(&self) -> bool {
        (1..=MAX_SIDE).contains(&self.width) && (1..=MAX_SIDE).contains(&self.height)
    }
}

/// At most one save per 2 s after a change. Time is passed in.
#[derive(Debug, Default)]
pub struct Debounce {
    deadline: Option<Instant>,
}

impl Debounce {
    pub fn changed(&mut self, now: Instant) {
        self.deadline.get_or_insert(now + SAVE_AFTER);
    }

    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// True once when the save is due.
    pub fn due(&mut self, now: Instant) -> bool {
        let due = self.deadline.is_some_and(|d| now >= d);
        if due {
            self.deadline = None;
        }
        due
    }
}

/// The editor `path:line` links open in (#16).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Editor {
    /// A template with `{path}`, `{line}` and `{col}`. Empty: `open {path}`.
    pub command: String,
}

/// The arguments to run for `command`: split on blanks (single and double
/// quotes group, nothing else is special), then `{path}`, `{line}` and `{col}`
/// filled in (`col` is 1 when the link has none). No shell is involved. An
/// empty template opens the path with no line.
pub fn editor_argv(command: &str, path: &str, line: u32, col: Option<u32>) -> Vec<String> {
    let words = split_words(if command.trim().is_empty() {
        "open {path}"
    } else {
        command
    });
    let (line, col) = (line.to_string(), col.unwrap_or(1).to_string());
    words
        .into_iter()
        .map(|w| {
            w.replace("{path}", path)
                .replace("{line}", &line)
                .replace("{col}", &col)
        })
        .collect()
}

fn split_words(text: &str) -> Vec<String> {
    let (mut words, mut word, mut quote, mut open) = (Vec::new(), String::new(), None, false);
    for c in text.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                open = true;
            }
            (None, c) if c.is_whitespace() => {
                if open || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                open = false;
            }
            (None, c) => word.push(c),
        }
    }
    if open || !word.is_empty() {
        words.push(word);
    }
    words
}
