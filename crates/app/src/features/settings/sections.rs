//! The Settings dialog's sections and rows as plain data: the view draws them
//! and search filters them.

use aval_desktop_core::i18n::{t, t_with};
use aval_desktop_core::settings::{
    AppLanguage, Colors, Formats, Layout, ReduceMotion, Settings, Theme,
};

use crate::assets::Icon;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Appearance,
    Keyboard,
    Language,
    Motion,
    Notifications,
    Water,
    Connection,
}

impl Section {
    /// In nav order.
    pub const ALL: [Section; 7] = [
        Section::Appearance,
        Section::Keyboard,
        Section::Language,
        Section::Motion,
        Section::Notifications,
        Section::Water,
        Section::Connection,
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
        }
    }

    pub fn hint(self) -> Option<String> {
        match self {
            Section::Appearance => Some(t("settings.appearance.hint")),
            Section::Language => Some(t("settings.language.hint")),
            Section::Motion => Some(t("settings.motion.hint")),
            Section::Notifications => Some(t("settings.notifications.hint")),
            Section::Water => Some(t("settings.water.hint")),
            Section::Keyboard | Section::Connection => None,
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
    },
    /// `enabled: false` is drawn but inert (Sonidos).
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
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub title: String,
    pub hint: String,
    pub control: Control,
}

fn row(title: String, hint: String, control: Control) -> Row {
    Row {
        title,
        hint,
        control,
    }
}

fn segmented<const N: usize>(options: [String; N], selected: usize) -> Control {
    Control::Segmented {
        options: options.into(),
        selected,
    }
}

fn switch(on: bool) -> Control {
    Control::Switch { on, enabled: true }
}

/// The rows of `section` showing `s`; Teclado and Conexión have none yet.
pub fn rows(section: Section, s: &Settings) -> Vec<Row> {
    match section {
        Section::Appearance => vec![
            row(
                t("settings.appearance.layout.title"),
                t("settings.appearance.layout.hint"),
                segmented(
                    [
                        t("settings.appearance.layout.full"),
                        t("settings.appearance.layout.narrow"),
                        t("settings.appearance.layout.focus"),
                    ],
                    match s.appearance.layout {
                        Layout::Full => 0,
                        Layout::Narrow => 1,
                        Layout::Focus => 2,
                    },
                ),
            ),
            row(
                t("settings.appearance.theme.title"),
                t("settings.appearance.theme.hint"),
                segmented(
                    [
                        t("settings.appearance.theme.dark"),
                        t("settings.appearance.theme.light"),
                        t("settings.appearance.theme.system"),
                    ],
                    match s.appearance.theme {
                        Theme::Dark => 0,
                        Theme::Light => 1,
                        Theme::System => 2,
                    },
                ),
            ),
            row(
                t("settings.appearance.colors.title"),
                t("settings.appearance.colors.hint"),
                Control::Cards {
                    options: vec![
                        t("settings.appearance.colors.ink"),
                        t("settings.appearance.colors.kanagawa"),
                    ],
                    selected: match s.appearance.colors {
                        Colors::Ink => 0,
                        Colors::Kanagawa => 1,
                    },
                },
            ),
            row(
                t("settings.appearance.font_size.title"),
                t("settings.appearance.font_size.hint"),
                Control::Stepper {
                    value: t_with(
                        "settings.appearance.font_size.value",
                        &[("px", &s.terminal.font_size.get().to_string())],
                    ),
                },
            ),
        ],
        Section::Language => vec![
            row(
                t("settings.language.app.title"),
                t("settings.language.app.hint"),
                segmented(
                    [t("settings.language.app.en"), t("settings.language.app.es")],
                    match s.language.app {
                        AppLanguage::En => 0,
                        AppLanguage::Es => 1,
                    },
                ),
            ),
            row(
                t("settings.language.formats.title"),
                t("settings.language.formats.hint"),
                segmented(
                    [
                        t("settings.language.formats.app"),
                        t("settings.language.formats.system"),
                    ],
                    match s.language.formats {
                        Formats::App => 0,
                        Formats::System => 1,
                    },
                ),
            ),
        ],
        Section::Motion => vec![
            row(
                t("settings.motion.reduce.title"),
                t("settings.motion.reduce.hint"),
                segmented(
                    [
                        t("settings.motion.reduce.system"),
                        t("settings.motion.reduce.always"),
                        t("settings.motion.reduce.never"),
                    ],
                    match s.motion.reduce {
                        ReduceMotion::System => 0,
                        ReduceMotion::Always => 1,
                        ReduceMotion::Never => 2,
                    },
                ),
            ),
            row(
                t("settings.motion.fades.title"),
                t("settings.motion.fades.hint"),
                switch(s.motion.fades),
            ),
            row(
                t("settings.motion.cursor_blink.title"),
                t("settings.motion.cursor_blink.hint"),
                switch(s.motion.cursor_blink),
            ),
            row(
                t("settings.motion.logo_animation.title"),
                t("settings.motion.logo_animation.hint"),
                switch(s.motion.logo_animation),
            ),
        ],
        Section::Notifications => vec![
            row(
                t("settings.notifications.sounds.title"),
                t("settings.notifications.sounds.hint"),
                Control::Switch {
                    on: false,
                    enabled: false,
                },
            ),
            row(
                t("settings.notifications.toast_on_done.title"),
                t("settings.notifications.toast_on_done.hint"),
                switch(s.notifications.toast_on_done),
            ),
            row(
                t("settings.notifications.unread_badge.title"),
                t("settings.notifications.unread_badge.hint"),
                switch(s.notifications.unread_badge),
            ),
        ],
        Section::Water => vec![
            row(
                t("settings.water.enabled.title"),
                t("settings.water.enabled.hint"),
                switch(s.water.enabled),
            ),
            row(
                t("settings.water.interval.title"),
                t("settings.water.interval.hint"),
                Control::Segmented {
                    options: WATER_MINUTES
                        .iter()
                        .map(|m| {
                            t_with("settings.water.interval.value", &[("min", &m.to_string())])
                        })
                        .collect(),
                    selected: WATER_MINUTES
                        .iter()
                        .position(|m| *m == s.water.interval_min.get())
                        .unwrap_or(0),
                },
            ),
            row(
                t("settings.water.wait_for_agent.title"),
                t("settings.water.wait_for_agent.hint"),
                switch(s.water.wait_for_agent),
            ),
            row(
                t("settings.water.preview.title"),
                t("settings.water.preview.hint"),
                Control::Button {
                    label: t("settings.water.preview.button"),
                },
            ),
        ],
        Section::Keyboard | Section::Connection => Vec::new(),
    }
}

/// The intervals `WaterInterval` accepts, in board order.
const WATER_MINUTES: [u8; 4] = [30, 45, 60, 90];
