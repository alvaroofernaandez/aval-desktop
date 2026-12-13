//! The English catalog sits next to the Spanish one and never drifts from it (#22).

use std::collections::{BTreeSet, HashMap};

use aval_desktop_core::i18n::{catalog_keys, catalog_text, lookup};
use aval_desktop_core::settings::AppLanguage;

fn placeholders(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        found.insert(after[..close].to_string());
        rest = &after[close + 1..];
    }
    found
}

#[test]
fn en_has_exactly_the_keys_of_es() {
    let es: BTreeSet<_> = catalog_keys(AppLanguage::Es).into_iter().collect();
    let en: BTreeSet<_> = catalog_keys(AppLanguage::En).into_iter().collect();
    assert!(!es.is_empty());
    let missing: Vec<_> = es.difference(&en).collect();
    let extra: Vec<_> = en.difference(&es).collect();
    assert!(missing.is_empty(), "keys without English: {missing:?}");
    assert!(extra.is_empty(), "English keys with no Spanish: {extra:?}");
}

#[test]
fn every_english_text_has_the_placeholders_of_the_spanish_one() {
    for key in catalog_keys(AppLanguage::Es) {
        let es = catalog_text(AppLanguage::Es, &key).unwrap_or_default();
        let en = catalog_text(AppLanguage::En, &key).unwrap_or_default();
        assert_eq!(placeholders(es), placeholders(en), "placeholders of {key}");
    }
}

#[test]
fn every_english_text_is_filled_in() {
    for key in catalog_keys(AppLanguage::En) {
        let en = catalog_text(AppLanguage::En, &key).unwrap_or_default();
        assert!(!en.trim().is_empty(), "{key} is empty");
    }
}

#[test]
fn every_core_error_code_is_in_both_catalogs() {
    for lang in [AppLanguage::Es, AppLanguage::En] {
        for code in [
            "version",
            "handshake",
            "peer",
            "bad_request",
            "not_found",
            "agent_busy",
            "ambiguous",
            "dirty",
            "has_children",
            "not_running",
            "timeout",
            "stale",
            "spawn",
            "internal",
        ] {
            let key = format!("core.error.{code}");
            assert!(catalog_text(lang, &key).is_some(), "{key} in {lang:?}");
        }
    }
}

#[test]
fn language_names_are_the_same_autonyms_in_both() {
    for key in ["settings.language.app.en", "settings.language.app.es"] {
        assert_eq!(
            catalog_text(AppLanguage::En, key),
            catalog_text(AppLanguage::Es, key),
            "{key}"
        );
    }
}

#[test]
fn a_key_missing_from_the_primary_catalog_shows_the_fallback() {
    let es: HashMap<String, String> =
        [("a".into(), "hola".into()), ("b".into(), "adiós".into())].into();
    let en: HashMap<String, String> = [("a".into(), "hello".into())].into();
    assert_eq!(lookup(&en, &es, "a"), Some("hello"));
    assert_eq!(lookup(&en, &es, "b"), Some("adiós"));
    assert_eq!(lookup(&en, &es, "c"), None);
}
