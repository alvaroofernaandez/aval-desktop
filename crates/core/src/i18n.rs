//! The string catalogs (docs/build.md, Strings and i18n): Spanish and English, with
//! flat dotted keys.

mod format;

pub use format::{
    Locale, active_locale, format_cost, format_date, format_number, format_relative, locale_for,
    set_active_locale,
};

use crate::settings::AppLanguage;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

const ES: &str = include_str!("../i18n/es.toml");
const EN: &str = include_str!("../i18n/en.toml");

fn parse(source: &str) -> HashMap<String, String> {
    // Both files are part of the build; the i18n tests fail if one stops parsing.
    let table: toml::Table = source.parse().unwrap_or_default();
    table
        .into_iter()
        .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
        .collect()
}

/// The Spanish catalog: the default and the fallback of every other one.
fn catalog() -> &'static HashMap<String, String> {
    static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
    CATALOG.get_or_init(|| parse(ES))
}

fn english() -> &'static HashMap<String, String> {
    static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
    CATALOG.get_or_init(|| parse(EN))
}

fn catalog_of(lang: AppLanguage) -> &'static HashMap<String, String> {
    match lang {
        AppLanguage::Es => catalog(),
        AppLanguage::En => english(),
    }
}

static ACTIVE: AtomicU8 = AtomicU8::new(0);

/// Sets the language `t` reads. The app sets it from the settings and repaints.
pub fn set_language(lang: AppLanguage) {
    ACTIVE.store(
        match lang {
            AppLanguage::Es => 0,
            AppLanguage::En => 1,
        },
        Ordering::Relaxed,
    );
}

pub fn language() -> AppLanguage {
    match ACTIVE.load(Ordering::Relaxed) {
        1 => AppLanguage::En,
        _ => AppLanguage::Es,
    }
}

pub fn has_key(key: &str) -> bool {
    catalog().contains_key(key)
}

/// `key` in `primary`, else in `fallback`.
pub fn lookup<'a>(
    primary: &'a HashMap<String, String>,
    fallback: &'a HashMap<String, String>,
    key: &str,
) -> Option<&'a str> {
    primary
        .get(key)
        .or_else(|| fallback.get(key))
        .map(String::as_str)
}

/// The keys of one catalog.
pub fn catalog_keys(lang: AppLanguage) -> Vec<String> {
    catalog_of(lang).keys().cloned().collect()
}

/// The raw text of `key` in one catalog, with no fallback.
pub fn catalog_text(lang: AppLanguage, key: &str) -> Option<&'static str> {
    catalog_of(lang).get(key).map(String::as_str)
}

/// The text of `key` in the active language. A key the active catalog lacks shows the
/// Spanish text and logs a warning; a key neither has returns the key.
pub fn t(key: &str) -> String {
    let active = catalog_of(language());
    if let Some(text) = active.get(key) {
        return text.clone();
    }
    match lookup(active, catalog(), key) {
        Some(text) => {
            tracing::warn!(key, "i18n key missing in the active language");
            text.to_string()
        }
        None => {
            tracing::warn!(key, "missing i18n key");
            key.to_string()
        }
    }
}

/// `t` with each `{name}` replaced by its value.
pub fn t_with(key: &str, values: &[(&str, &str)]) -> String {
    values.iter().fold(t(key), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

/// The text for a core error `code`; a code the catalog does not know reads
/// as `internal`.
pub fn error_text(code: &str) -> String {
    let key = format!("core.error.{code}");
    if has_key(&key) {
        t(&key)
    } else {
        t("core.error.internal")
    }
}
