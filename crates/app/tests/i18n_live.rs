//! Language and formats are applied from the settings and read by the whole app (#22).
//! They are process globals, so the tests take turns.

use std::sync::Mutex;

use aval_desktop::i18n;
use aval_desktop_core::i18n::{Locale, active_locale, set_language, t};
use aval_desktop_core::settings::{AppLanguage, Formats, Settings};

static TURN: Mutex<()> = Mutex::new(());

fn with(language: AppLanguage, formats: Formats) -> Settings {
    let mut s = Settings::default();
    s.language.app = language;
    s.language.formats = formats;
    s
}

#[test]
fn choosing_english_changes_the_texts_at_once() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    i18n::apply(&with(AppLanguage::Es, Formats::App), None);
    assert_eq!(t("settings.title"), "Ajustes");
    i18n::apply(&with(AppLanguage::En, Formats::App), None);
    assert_eq!(t("settings.title"), "Settings");
    i18n::apply(&with(AppLanguage::Es, Formats::App), None);
    assert_eq!(t("settings.title"), "Ajustes");
}

#[test]
fn formats_follow_the_setting_not_the_language() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    i18n::apply(&with(AppLanguage::En, Formats::EsEs), None);
    assert_eq!(active_locale(), Locale::EsEs);
    i18n::apply(&with(AppLanguage::Es, Formats::EnUs), None);
    assert_eq!(active_locale(), Locale::EnUs);
    i18n::apply(&with(AppLanguage::En, Formats::App), None);
    assert_eq!(active_locale(), Locale::EnUs);
    set_language(AppLanguage::Es);
}

#[test]
fn system_formats_read_the_os_locale() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    i18n::apply(&with(AppLanguage::Es, Formats::System), Some("en_GB.UTF-8"));
    assert_eq!(active_locale(), Locale::EnUs);
    i18n::apply(&with(AppLanguage::Es, Formats::System), Some("de_DE"));
    assert_eq!(active_locale(), Locale::EsEs);
    set_language(AppLanguage::Es);
}
