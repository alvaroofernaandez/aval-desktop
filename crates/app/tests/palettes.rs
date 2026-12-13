//! The terminal palettes (#21): AA contrast on the Tinta panel, the variant flags and the
//! tables that must equal design/tokens.json.

use aval_desktop::theme::colors::{ANSI_DARK, ANSI_LIGHT, Ansi, DARK, LIGHT, contrast};
use aval_desktop::theme::palettes::{ansi, available, variants};
use aval_desktop_core::settings::Colors;

const TEXT: f32 = 4.5;

fn same(a: &Ansi, b: &Ansi) -> bool {
    a.entries() == b.entries()
}

#[test]
fn every_palette_passes_contrast_or_is_flagged() {
    for &choice in Colors::ALL {
        let v = variants(choice);
        assert!(v.dark.is_some(), "{choice:?} has a dark set");
        for (table, panel, mode) in [
            (v.dark, DARK.panel, "dark"),
            (v.light, LIGHT.panel, "light"),
        ] {
            let Some(table) = table else {
                continue;
            };
            for (name, color) in table.entries() {
                let ratio = contrast(color, panel);
                assert!(ratio >= TEXT, "{choice:?} {mode} {name} is {ratio:.2}:1");
            }
        }
    }
}

#[test]
fn only_nord_and_one_dark_are_dark_only() {
    let dark_only: Vec<_> = Colors::ALL
        .iter()
        .filter(|&&c| !available(c, true))
        .copied()
        .collect();
    assert_eq!(dark_only, [Colors::Nord, Colors::OneDark]);
    assert!(Colors::ALL.iter().all(|&c| available(c, false)));
}

#[test]
fn ink_and_kanagawa_dark_are_the_tokens_tables() {
    assert!(same(ansi(Colors::Ink, false), &ANSI_DARK));
    assert!(same(ansi(Colors::Ink, true), &ANSI_LIGHT));
    assert!(same(ansi(Colors::Kanagawa, false), &ANSI_DARK));
}

#[test]
fn a_dark_only_palette_falls_back_to_tinta_in_light() {
    assert!(same(ansi(Colors::Nord, true), &ANSI_LIGHT));
    assert!(same(ansi(Colors::OneDark, true), &ANSI_LIGHT));
    assert!(!same(ansi(Colors::Nord, false), &ANSI_DARK));
}

#[test]
fn every_palette_but_ink_changes_the_terminal_colours() {
    for &choice in Colors::ALL.iter().filter(|&&c| c != Colors::Ink) {
        for light in [false, true] {
            if !available(choice, light) || (choice == Colors::Kanagawa && !light) {
                continue;
            }
            let tinta = if light { &ANSI_LIGHT } else { &ANSI_DARK };
            assert!(
                !same(ansi(choice, light), tinta),
                "{choice:?} light={light}"
            );
        }
    }
}
