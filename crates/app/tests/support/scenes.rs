//! The settings each Settings board scene draws.

use aval_desktop::features::settings::sections::Section;
use aval_desktop_core::settings::{Formats, Settings, Theme};

/// Board scene name, its section and its settings.
pub fn scenes() -> Vec<(&'static str, Section, Settings)> {
    // The board is dark only; System would follow the host, and a CI runner is light.
    let mut dark = Settings::default();
    dark.appearance.theme = Theme::Dark;
    let mut language = dark.clone();
    language.language.formats = Formats::App;
    let mut water = dark.clone();
    water.water.enabled = true;
    vec![
        ("Appearance", Section::Appearance, dark.clone()),
        ("Language", Section::Language, language),
        ("Motion", Section::Motion, dark.clone()),
        ("Notifications", Section::Notifications, dark),
        ("Water", Section::Water, water),
    ]
}
