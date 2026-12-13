//! Number, date and relative-time formats take the locale as an argument (#22).

use aval_desktop_core::i18n::{
    Locale, format_cost, format_date, format_number, format_relative, locale_for,
};
use aval_desktop_core::settings::{AppLanguage, Formats};

#[test]
fn format_number_en_us() {
    assert_eq!(format_number(Locale::EnUs, 1234567.891, 2), "1,234,567.89");
    assert_eq!(format_number(Locale::EnUs, 0.42, 2), "0.42");
    assert_eq!(format_number(Locale::EnUs, -1200.0, 0), "-1,200");
}

#[test]
fn format_number_es_es() {
    assert_eq!(format_number(Locale::EsEs, 1234567.891, 2), "1.234.567,89");
    assert_eq!(format_number(Locale::EsEs, 0.42, 2), "0,42");
    // Spanish does not group four digits.
    assert_eq!(format_number(Locale::EsEs, 1280.0, 0), "1280");
    assert_eq!(format_number(Locale::EsEs, 12800.0, 0), "12.800");
}

#[test]
fn a_cost_is_written_the_local_way() {
    assert_eq!(format_cost(Locale::EsEs, 0.42), "0,42 $");
    assert_eq!(format_cost(Locale::EnUs, 0.42), "$0.42");
}

#[test]
fn format_relative_es_es() {
    let now = 10_000;
    assert_eq!(format_relative(Locale::EsEs, now, now - 5), "ahora");
    assert_eq!(format_relative(Locale::EsEs, now, now - 120), "hace 2 min");
    assert_eq!(
        format_relative(Locale::EsEs, now, now - 3 * 3600),
        "hace 3 h"
    );
    assert_eq!(
        format_relative(Locale::EsEs, now + 86_400 * 2, now),
        "hace 2 d"
    );
}

#[test]
fn format_relative_en_us() {
    let now = 10_000;
    assert_eq!(format_relative(Locale::EnUs, now, now - 5), "now");
    assert_eq!(format_relative(Locale::EnUs, now, now - 120), "2 min ago");
    assert_eq!(
        format_relative(Locale::EnUs, now, now - 3 * 3600),
        "3 h ago"
    );
    // A moment in the future is not "ago".
    assert_eq!(format_relative(Locale::EnUs, now, now + 30), "now");
}

#[test]
fn format_date_short() {
    // 2026-12-02 12:00 UTC.
    let at = 1_796_212_800;
    assert_eq!(format_date(Locale::EsEs, at, 0), "2 dic");
    assert_eq!(format_date(Locale::EnUs, at, 0), "Dec 2");
    // The offset moves the day: 23:00 UTC on Dec 2 is Dec 3 at +2 h.
    assert_eq!(format_date(Locale::EnUs, at + 11 * 3600, 2 * 3600), "Dec 3");
}

#[test]
fn the_os_locale_is_read_once_and_only_en_means_english() {
    assert_eq!(Locale::from_os(Some("en-GB")), Locale::EnUs);
    assert_eq!(Locale::from_os(Some("en_US.UTF-8")), Locale::EnUs);
    assert_eq!(Locale::from_os(Some("fr-FR")), Locale::EsEs);
    assert_eq!(Locale::from_os(Some("es-MX")), Locale::EsEs);
    assert_eq!(Locale::from_os(None), Locale::EsEs);
}

#[test]
fn formats_resolve_independently_of_the_app_language() {
    let os = Some("en-US");
    assert_eq!(
        locale_for(Formats::System, AppLanguage::Es, os),
        Locale::EnUs
    );
    assert_eq!(locale_for(Formats::EsEs, AppLanguage::En, os), Locale::EsEs);
    assert_eq!(
        locale_for(Formats::EnUs, AppLanguage::Es, None),
        Locale::EnUs
    );
    assert_eq!(
        locale_for(Formats::App, AppLanguage::En, None),
        Locale::EnUs
    );
    assert_eq!(locale_for(Formats::App, AppLanguage::Es, os), Locale::EsEs);
}
