//! Applies the language and formats settings (#22). The catalog and the locale are process
//! globals, so after `apply` the caller calls `cx.refresh_windows()` and every view repaints
//! in the new language in the same frame.

use aval_desktop_core::i18n::{locale_for, set_active_locale, set_language};
use aval_desktop_core::settings::Settings;

/// The OS locale tag (`LC_ALL`, `LC_MESSAGES`, then `LANG`), if any.
pub fn os_locale() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|v| !v.is_empty())
}

/// Applies the language and formats of `settings`; `os_locale` is what `system` resolves to.
pub fn apply(settings: &Settings, os_locale: Option<&str>) {
    let language = settings.language.app;
    set_language(language);
    set_active_locale(locale_for(settings.language.formats, language, os_locale));
}
