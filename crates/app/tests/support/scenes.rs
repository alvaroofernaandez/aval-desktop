//! The settings each Settings board scene draws.

use aval_desktop::features::settings::sections::Section;
use aval_desktop_core::settings::{Formats, Settings, Theme};

/// Board scene name, its section and its settings.
pub fn scenes() -> Vec<(&'static str, Section, Settings)> {
    let mut appearance = Settings::default();
    appearance.appearance.theme = Theme::Dark;
    let mut language = Settings::default();
    language.language.formats = Formats::App;
    let mut water = Settings::default();
    water.water.enabled = true;
    vec![
        ("Appearance", Section::Appearance, appearance),
        ("Language", Section::Language, language),
        ("Motion", Section::Motion, Settings::default()),
        ("Notifications", Section::Notifications, Settings::default()),
        ("Water", Section::Water, water),
    ]
}
