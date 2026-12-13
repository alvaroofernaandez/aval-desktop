//! Picking a palette in Ajustes changes the terminal ANSI table and nothing in the chrome (#21).
//! The active palette is process-wide, so this binary holds the only tests that set it.

use aval_desktop::features::settings::sections::{Control, Section, rows};
use aval_desktop::theme::colors::{ANSI_DARK, ANSI_LIGHT, DARK, LIGHT};
use aval_desktop::theme::palette;
use aval_desktop::theme::palettes;
use aval_desktop_core::settings::{Colors, Settings, Theme};
use gpui::WindowAppearance;
use std::sync::Mutex;

/// Tests that set the active palette take turns.
static ACTIVE: Mutex<()> = Mutex::new(());

fn colours_row() -> aval_desktop::features::settings::sections::Row {
    rows(Section::Appearance, &Settings::default()).remove(2)
}

#[test]
fn the_colours_row_lists_the_eleven_palettes_and_flags_the_dark_only_ones() {
    let Control::Cards {
        options, dark_only, ..
    } = colours_row().control
    else {
        panic!("not cards");
    };
    assert_eq!(options.len(), 11);
    assert_eq!(options[0], "Tinta");
    assert_eq!(options[3], "Tokyo Night");
    let flagged: Vec<_> = options
        .iter()
        .zip(&dark_only)
        .filter(|(_, d)| **d)
        .map(|(o, _)| o.as_str())
        .collect();
    assert_eq!(flagged, ["Nord", "One Dark"]);
}

#[test]
fn each_card_makes_its_palette_the_setting() {
    let row = colours_row();
    let made: Vec<_> = row.picks.iter().map(|p| p.appearance.colors).collect();
    assert_eq!(made, Colors::ALL);
}

#[test]
fn choosing_gruvbox_changes_the_ansi_table_and_not_the_chrome() {
    let _turn = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    palettes::set_active(Colors::Ink);
    let before = palette(Theme::Dark, WindowAppearance::Dark);
    assert!(std::ptr::eq(before.ansi, &ANSI_DARK));

    palettes::set_active(Colors::Gruvbox);
    let after = palette(Theme::Dark, WindowAppearance::Dark);
    assert!(!std::ptr::eq(after.ansi, &ANSI_DARK));
    assert!(std::ptr::eq(after.colors, &DARK));
    let light = palette(Theme::Light, WindowAppearance::Light);
    assert!(std::ptr::eq(light.colors, &LIGHT));
    assert!(!std::ptr::eq(light.ansi, &ANSI_LIGHT));

    palettes::set_active(Colors::Ink);
}

#[test]
fn a_dark_only_palette_paints_tinta_in_light_and_keeps_the_setting() {
    let _turn = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
    palettes::set_active(Colors::Nord);
    let light = palette(Theme::Light, WindowAppearance::Light);
    assert!(std::ptr::eq(light.ansi, &ANSI_LIGHT));
    assert_eq!(palettes::active(), Colors::Nord);
    let dark = palette(Theme::Dark, WindowAppearance::Dark);
    assert!(!std::ptr::eq(dark.ansi, &ANSI_DARK));
    palettes::set_active(Colors::Ink);
}
