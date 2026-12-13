//! The string catalog (docs/build.md, Strings and i18n). Spanish is the only
//! catalog for now; keys are flat and dotted.

mod format;

pub use format::{Locale, format_cost, format_date, format_number, format_relative, locale_for};

use std::collections::HashMap;
use std::sync::OnceLock;

const ES: &str = include_str!("../i18n/es.toml");

fn catalog() -> &'static HashMap<String, String> {
    static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        // es.toml is part of the build; `every_key_used_in_the_source_exists`
        // and the other i18n tests fail if it stops parsing.
        let table: toml::Table = ES.parse().unwrap_or_default();
        table
            .into_iter()
            .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
            .collect()
    })
}

pub fn has_key(key: &str) -> bool {
    catalog().contains_key(key)
}

/// The text of `key`; a missing key returns the key and logs a warning.
pub fn t(key: &str) -> String {
    match catalog().get(key) {
        Some(text) => text.clone(),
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
