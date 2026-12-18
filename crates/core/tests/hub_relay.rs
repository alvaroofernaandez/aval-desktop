//! The copy the Relay page draws from its tables exists in both catalogs (#49).

use aval_desktop_core::hub_relay::MARKS;
use aval_desktop_core::i18n::catalog_text;
use aval_desktop_core::settings::AppLanguage;

fn both(key: &str) {
    for lang in [AppLanguage::Es, AppLanguage::En] {
        assert!(catalog_text(lang, key).is_some(), "{key} in {lang:?}");
    }
}

#[test]
fn the_marks_levels_and_tiers_have_their_copy() {
    for mark in MARKS {
        both(mark.key);
    }
    for n in 0..=4 {
        for table in ["level", "why", "tier"] {
            both(&format!("hub.relay.{table}.{n}"));
        }
    }
}
