//! The Settings dialog's sections and rows as plain data: the view draws them
//! and search filters them.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::{
    AppLanguage, Colors, FontSize, Formats, Layout, ReduceMotion, Settings, Theme, WaterInterval,
};
use aval_desktop_core::update::{Failure, Update};

use super::sounds::Sounds;
use aval_desktop_protocol::link::LinkState;

use crate::assets::Icon;
use crate::theme::palettes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Keyboard,
    Language,
    Motion,
    Notifications,
    Water,
    Connection,
    /// Ajustes > App: the version and the update (#37).
    App,
}

impl Section {
    /// In nav order.
    pub const ALL: [Section; 8] = [
        Section::Appearance,
        Section::Keyboard,
        Section::Language,
        Section::Motion,
        Section::Notifications,
        Section::Water,
        Section::Connection,
        Section::App,
    ];

    pub fn title(self) -> String {
        match self {
            Section::Appearance => t("settings.appearance.title"),
            Section::Keyboard => t("settings.keyboard.title"),
            Section::Language => t("settings.language.title"),
            Section::Motion => t("settings.motion.title"),
            Section::Notifications => t("settings.notifications.title"),
            Section::Water => t("settings.water.title"),
            Section::Connection => t("settings.connection.title"),
            Section::App => t("settings.app.title"),
        }
    }

    pub fn hint(self) -> Option<String> {
        match self {
            Section::Appearance => Some(t("settings.appearance.hint")),
            Section::Language => Some(t("settings.language.hint")),
            Section::Motion => Some(t("settings.motion.hint")),
            Section::Notifications => Some(t("settings.notifications.hint")),
            Section::Water => Some(t("settings.water.hint")),
            Section::Keyboard | Section::Connection | Section::App => None,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Section::Appearance => Icon::Sun,
            Section::Keyboard => Icon::Keyboard,
            Section::Language => Icon::Languages,
            Section::Motion => Icon::Sparkle,
            Section::Notifications => Icon::Bell,
            Section::Water => Icon::GlassWater,
            Section::Connection => Icon::Plug,
            Section::App => Icon::CircleArrowUp,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Segmented {
        options: Vec<String>,
        selected: usize,
    },
    /// The Colores palette cards.
    Cards {
        options: Vec<String>,
        selected: usize,
        /// Per card: the palette has no light set, so it is disabled under the light theme.
        dark_only: Vec<bool>,
    },
    /// `enabled: false` is drawn but inert (Sonidos, with a core that cannot set it).
    Switch {
        on: bool,
        enabled: bool,
    },
    /// The terminal font size.
    Stepper {
        value: String,
    },
    Button {
        label: String,
    },
    /// Teclado: the keymap path and a button that opens it.
    OpenFile {
        label: String,
    },
    /// Conexión: the link state, read-only.
    Status,
    /// Conexión: where aval listens, read-only.
    Address,
    /// A one-line text field.
    Field {
        value: String,
    },
    /// Ajustes > App: buttons, each doing one update step.
    Actions(Vec<(UpdateAction, String)>),
    /// Ajustes > App: how far the download is, read-only.
    Percent(u8),
}

/// What a button of Ajustes > App asks the app to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateAction {
    /// Look for a version again.
    Check,
    /// Download, check and install the one offered.
    Start,
    /// Stop offering the one offered.
    Skip,
    /// Restart on the installed version.
    Restart,
}

/// The rows of Ajustes > App for the running `version`, the state of the update
/// and the version the user skipped.
pub fn app_rows(version: &str, update: &Update, skipped: Option<&str>) -> Vec<Row> {
    let action = |a: UpdateAction, key: &str| (a, t(key));
    let check = || action(UpdateAction::Check, "settings.app.action.check");
    let retry = || action(UpdateAction::Check, "update.fail.retry");
    let with_version = |key: &str, v: &str| t_with(key, &[("version", v)]);
    let (title, hint, control) = match update {
        Update::Idle => match skipped {
            Some(v) => (
                with_version("settings.app.skipped", v),
                t("settings.app.skipped.hint"),
                Control::Actions(vec![check()]),
            ),
            None => (
                t("settings.app.latest"),
                with_version("settings.app.version", version),
                Control::Actions(vec![check()]),
            ),
        },
        Update::Available(v) => (
            with_version("settings.app.available", v),
            t("settings.app.available.hint"),
            Control::Actions(vec![
                action(UpdateAction::Start, "settings.app.action.now"),
                action(UpdateAction::Skip, "settings.app.action.skip"),
            ]),
        ),
        Update::Downloading {
            version: v,
            percent,
        } => (
            with_version("settings.app.downloading", v),
            t_with("settings.app.downloading.hint", &[("current", version)]),
            Control::Percent(*percent),
        ),
        Update::Ready(v) => (
            with_version("settings.app.ready", v),
            t("settings.app.ready.hint"),
            Control::Actions(vec![action(
                UpdateAction::Restart,
                "settings.app.action.restart",
            )]),
        ),
        Update::Failed(why) => failure(why, retry()),
    };
    vec![row(title, hint, (control, Vec::new()))]
}

/// The card of a failed check or update: what happened, why, and the way out.
fn failure(why: &Failure, retry: (UpdateAction, String)) -> (String, String, Control) {
    let again = Control::Actions(vec![retry]);
    match why {
        Failure::Offline => (
            t("update.fail.offline"),
            t("update.fail.offline.detail"),
            again,
        ),
        Failure::RateLimited => (t("update.fail.rate"), t("update.fail.rate.hint"), again),
        Failure::Check(detail) => (t("update.fail.offline"), detail.clone(), again),
        Failure::ChecksumMismatch => (t("update.fail.checksum"), String::new(), again),
        Failure::Translocated => (
            t("update.fail.translocated"),
            String::new(),
            Control::Actions(Vec::new()),
        ),
        Failure::CannotReplace => (
            t("update.fail.replace"),
            String::new(),
            Control::Actions(Vec::new()),
        ),
    }
}

/// The CoreStates chip for `state`.
pub fn status(state: &LinkState) -> String {
    match state {
        LinkState::Ready => t("core.state.connected"),
        LinkState::Connecting => t("core.state.connecting"),
        LinkState::Reconnecting { retry_in } => t_with(
            "core.state.reconnecting",
            &[("seconds", &retry_in.as_secs().to_string())],
        ),
        LinkState::Mismatch => t("core.state.mismatch.title"),
        LinkState::Unresponsive => t("core.state.unreachable"),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub title: String,
    pub hint: String,
    pub control: Control,
    /// The settings each choice makes, in the control's order: one per option, the
    /// toggled settings for a switch, smaller then larger for the stepper.
    pub picks: Vec<Settings>,
    /// The Sonidos switch: the dialog toggles it through core, not `desktop.toml`.
    pub toggles_sounds: bool,
}

fn row(title: String, hint: String, (control, picks): (Control, Vec<Settings>)) -> Row {
    Row {
        title,
        hint,
        control,
        picks,
        toggles_sounds: false,
    }
}

fn with(s: &Settings, change: impl FnOnce(&mut Settings)) -> Settings {
    let mut next = s.clone();
    change(&mut next);
    next
}

/// Options that each set one value; the pressed one is the value `s` has.
fn choice<T: Copy + PartialEq, const N: usize>(
    s: &Settings,
    labels: [String; N],
    values: [T; N],
    current: T,
    set: fn(&mut Settings, T),
) -> (Vec<String>, usize, Vec<Settings>) {
    let selected = values.iter().position(|v| *v == current).unwrap_or(0);
    let picks = values.iter().map(|&v| with(s, |n| set(n, v))).collect();
    (labels.into(), selected, picks)
}

fn segmented<T: Copy + PartialEq, const N: usize>(
    s: &Settings,
    labels: [String; N],
    values: [T; N],
    current: T,
    set: fn(&mut Settings, T),
) -> (Control, Vec<Settings>) {
    let (options, selected, picks) = choice(s, labels, values, current, set);
    (Control::Segmented { options, selected }, picks)
}

fn switch(s: &Settings, on: bool, set: fn(&mut Settings, bool)) -> (Control, Vec<Settings>) {
    (
        Control::Switch { on, enabled: true },
        vec![with(s, |n| set(n, !on))],
    )
}

const COLOURS: [Colors; 11] = [
    Colors::Ink,
    Colors::Kanagawa,
    Colors::Catppuccin,
    Colors::TokyoNight,
    Colors::Gruvbox,
    Colors::Dracula,
    Colors::Nord,
    Colors::RosePine,
    Colors::Solarized,
    Colors::OneDark,
    Colors::Everforest,
];

/// The catalog key of each palette name, in `COLOURS` order.
const COLOUR_KEYS: [&str; 11] = [
    "settings.appearance.colors.ink",
    "settings.appearance.colors.kanagawa",
    "settings.appearance.colors.catppuccin",
    "settings.appearance.colors.tokyo_night",
    "settings.appearance.colors.gruvbox",
    "settings.appearance.colors.dracula",
    "settings.appearance.colors.nord",
    "settings.appearance.colors.rose_pine",
    "settings.appearance.colors.solarized",
    "settings.appearance.colors.one_dark",
    "settings.appearance.colors.everforest",
];

/// The rows of `section` showing `s`, with the sounds off.
pub fn rows(section: Section, s: &Settings) -> Vec<Row> {
    rows_with_sounds(section, s, &Sounds::default())
}

/// `rows`, with the Sonidos switch as `sounds` says.
pub fn rows_with_sounds(section: Section, s: &Settings, sounds: &Sounds) -> Vec<Row> {
    match section {
        Section::Appearance => {
            let px = s.terminal.font_size.get();
            let size = |to: u8| {
                with(s, |n| {
                    n.terminal.font_size = FontSize::new(to).unwrap_or(n.terminal.font_size)
                })
            };
            let (options, selected, colour_picks) = choice(
                s,
                COLOUR_KEYS.map(t),
                COLOURS,
                s.appearance.colors,
                |n, v| n.appearance.colors = v,
            );
            vec![
                row(
                    t("settings.appearance.layout.title"),
                    t("settings.appearance.layout.hint"),
                    segmented(
                        s,
                        [
                            t("settings.appearance.layout.full"),
                            t("settings.appearance.layout.narrow"),
                            t("settings.appearance.layout.focus"),
                        ],
                        [Layout::Full, Layout::Narrow, Layout::Focus],
                        s.appearance.layout,
                        |n, v| n.appearance.layout = v,
                    ),
                ),
                row(
                    t("settings.appearance.theme.title"),
                    t("settings.appearance.theme.hint"),
                    segmented(
                        s,
                        [
                            t("settings.appearance.theme.dark"),
                            t("settings.appearance.theme.light"),
                            t("settings.appearance.theme.system"),
                        ],
                        [Theme::Dark, Theme::Light, Theme::System],
                        s.appearance.theme,
                        |n, v| n.appearance.theme = v,
                    ),
                ),
                row(
                    t("settings.appearance.colors.title"),
                    t("settings.appearance.colors.hint"),
                    (
                        Control::Cards {
                            options,
                            selected,
                            dark_only: COLOURS.map(|c| !palettes::available(c, true)).to_vec(),
                        },
                        colour_picks,
                    ),
                ),
                row(
                    t("settings.appearance.font_size.title"),
                    t("settings.appearance.font_size.hint"),
                    (
                        Control::Stepper {
                            value: t_with(
                                "settings.appearance.font_size.value",
                                &[("px", &px.to_string())],
                            ),
                        },
                        vec![size(px.saturating_sub(1)), size(px + 1)],
                    ),
                ),
            ]
        }
        Section::Language => vec![
            row(
                t("settings.language.app.title"),
                t("settings.language.app.hint"),
                segmented(
                    s,
                    [t("settings.language.app.en"), t("settings.language.app.es")],
                    [AppLanguage::En, AppLanguage::Es],
                    s.language.app,
                    |n, v| n.language.app = v,
                ),
            ),
            row(
                t("settings.language.formats.title"),
                t("settings.language.formats.hint"),
                segmented(
                    s,
                    [
                        t("settings.language.formats.app"),
                        t("settings.language.formats.system"),
                        t("settings.language.formats.es_es"),
                        t("settings.language.formats.en_us"),
                    ],
                    [Formats::App, Formats::System, Formats::EsEs, Formats::EnUs],
                    s.language.formats,
                    |n, v| n.language.formats = v,
                ),
            ),
        ],
        Section::Motion => vec![
            row(
                t("settings.motion.reduce.title"),
                t("settings.motion.reduce.hint"),
                segmented(
                    s,
                    [
                        t("settings.motion.reduce.system"),
                        t("settings.motion.reduce.always"),
                        t("settings.motion.reduce.never"),
                    ],
                    [
                        ReduceMotion::System,
                        ReduceMotion::Always,
                        ReduceMotion::Never,
                    ],
                    s.motion.reduce,
                    |n, v| n.motion.reduce = v,
                ),
            ),
            row(
                t("settings.motion.fades.title"),
                t("settings.motion.fades.hint"),
                switch(s, s.motion.fades, |n, v| n.motion.fades = v),
            ),
            row(
                t("settings.motion.cursor_blink.title"),
                t("settings.motion.cursor_blink.hint"),
                switch(s, s.motion.cursor_blink, |n, v| n.motion.cursor_blink = v),
            ),
            row(
                t("settings.motion.logo_animation.title"),
                t("settings.motion.logo_animation.hint"),
                switch(s, s.motion.logo_animation, |n, v| {
                    n.motion.logo_animation = v
                }),
            ),
        ],
        Section::Notifications => vec![
            Row {
                toggles_sounds: true,
                ..row(
                    t("settings.notifications.sounds.title"),
                    sounds
                        .note
                        .clone()
                        .unwrap_or_else(|| t("settings.notifications.sounds.hint")),
                    (
                        Control::Switch {
                            on: sounds.on,
                            enabled: sounds.enabled,
                        },
                        Vec::new(),
                    ),
                )
            },
            row(
                t("settings.notifications.toast_on_done.title"),
                t("settings.notifications.toast_on_done.hint"),
                switch(s, s.notifications.toast_on_done, |n, v| {
                    n.notifications.toast_on_done = v
                }),
            ),
            row(
                t("settings.notifications.unread_badge.title"),
                t("settings.notifications.unread_badge.hint"),
                switch(s, s.notifications.unread_badge, |n, v| {
                    n.notifications.unread_badge = v
                }),
            ),
        ],
        Section::Water => {
            let minutes = WATER_MINUTES.map(|m| WaterInterval::new(m).expect("a board interval"));
            vec![
                row(
                    t("settings.water.enabled.title"),
                    t("settings.water.enabled.hint"),
                    switch(s, s.water.enabled, |n, v| n.water.enabled = v),
                ),
                row(
                    t("settings.water.interval.title"),
                    t("settings.water.interval.hint"),
                    segmented(
                        s,
                        WATER_MINUTES.map(|m| {
                            t_with("settings.water.interval.value", &[("min", &m.to_string())])
                        }),
                        minutes,
                        s.water.interval_min,
                        |n, v| n.water.interval_min = v,
                    ),
                ),
                row(
                    t("settings.water.wait_for_agent.title"),
                    t("settings.water.wait_for_agent.hint"),
                    switch(s, s.water.wait_for_agent, |n, v| n.water.wait_for_agent = v),
                ),
                row(
                    t("settings.water.preview.title"),
                    t("settings.water.preview.hint"),
                    (
                        Control::Button {
                            label: t("settings.water.preview.button"),
                        },
                        Vec::new(),
                    ),
                ),
            ]
        }
        Section::Keyboard => vec![row(
            t("settings.keyboard.file.title"),
            t("settings.keyboard.file.hint"),
            (
                Control::OpenFile {
                    label: t("settings.keyboard.open"),
                },
                Vec::new(),
            ),
        )],
        Section::App => app_rows(env!("CARGO_PKG_VERSION"), &Update::Idle, None),
        Section::Connection => vec![
            row(
                t("settings.connection.status.title"),
                String::new(),
                (Control::Status, Vec::new()),
            ),
            row(
                t("settings.connection.address.title"),
                t("settings.connection.address.hint"),
                (Control::Address, Vec::new()),
            ),
            row(
                t("settings.connection.aval_path.title"),
                t("settings.connection.aval_path.hint"),
                (
                    Control::Field {
                        value: s.core.aval_path.clone(),
                    },
                    Vec::new(),
                ),
            ),
        ],
    }
}

/// The intervals `WaterInterval` accepts, in board order.
const WATER_MINUTES: [u8; 4] = [30, 45, 60, 90];
