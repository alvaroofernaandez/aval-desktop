//! The token table equals design/tokens.json.

use aval_desktop::theme::colors::{ANSI_DARK, ANSI_LIGHT, DARK, Entry, LIGHT};
use serde_json::{Map, Value};

const TOKENS: &str = include_str!("../../../design/tokens.json");

/// `#rrggbb` or `rgba(r,g,b,a)` as 8-bit channels, alpha rounded.
fn parse_css(value: &str) -> [u8; 4] {
    if let Some(hex) = value.strip_prefix('#') {
        let n = u32::from_str_radix(hex, 16).unwrap();
        return [(n >> 16) as u8, (n >> 8) as u8, n as u8, 255];
    }
    let inner = value
        .strip_prefix("rgba(")
        .and_then(|v| v.strip_suffix(')'))
        .unwrap();
    let parts: Vec<f32> = inner
        .split(',')
        .map(|p| p.trim().parse().unwrap())
        .collect();
    [
        parts[0] as u8,
        parts[1] as u8,
        parts[2] as u8,
        (parts[3] * 255.0).round() as u8,
    ]
}

fn to_u8(entry: &Entry) -> [u8; 4] {
    let c = entry.1;
    [c.r, c.g, c.b, c.a].map(|v| (v * 255.0).round() as u8)
}

fn assert_parity(group: &str, theme: &str, entries: &[Entry]) {
    let tokens: Value = serde_json::from_str(TOKENS).unwrap();
    let expected: &Map<String, Value> = tokens[group][theme].as_object().unwrap();
    for (key, value) in expected {
        let entry = entries
            .iter()
            .find(|e| e.0 == key)
            .unwrap_or_else(|| panic!("{group}.{theme}.{key} is missing from the table"));
        assert_eq!(
            to_u8(entry),
            parse_css(value.as_str().unwrap()),
            "{group}.{theme}.{key}"
        );
    }
    assert_eq!(
        entries.len(),
        expected.len(),
        "{group}.{theme} has tokens tokens.json lacks"
    );
}

#[test]
fn dark_colours_equal_tokens_json() {
    assert_parity("color", "dark", &DARK.entries());
}

#[test]
fn light_colours_equal_tokens_json() {
    assert_parity("color", "light", &LIGHT.entries());
}

#[test]
fn dark_ansi_equals_tokens_json() {
    assert_parity("ansi", "dark", &ANSI_DARK.entries());
}

#[test]
fn light_ansi_equals_tokens_json() {
    assert_parity("ansi", "light", &ANSI_LIGHT.entries());
}

mod palette {
    use aval_desktop::theme::colors::{DARK, LIGHT};
    use aval_desktop::theme::palette;
    use aval_desktop_core::settings::Theme;
    use gpui::WindowAppearance;

    fn is_dark(theme: Theme, appearance: WindowAppearance) -> bool {
        std::ptr::eq(palette(theme, appearance).colors, &DARK)
    }

    #[test]
    fn the_setting_wins_over_the_os() {
        assert!(is_dark(Theme::Dark, WindowAppearance::Light));
        assert!(!is_dark(Theme::Light, WindowAppearance::Dark));
        assert!(std::ptr::eq(
            palette(Theme::Light, WindowAppearance::Dark).colors,
            &LIGHT
        ));
    }

    #[test]
    fn system_follows_the_os_appearance() {
        assert!(is_dark(Theme::System, WindowAppearance::Dark));
        assert!(is_dark(Theme::System, WindowAppearance::VibrantDark));
        assert!(!is_dark(Theme::System, WindowAppearance::Light));
        assert!(!is_dark(Theme::System, WindowAppearance::VibrantLight));
    }
}
