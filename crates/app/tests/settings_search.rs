//! Search over the Settings rows: case- and accent-insensitive, title or hint.

use aval_desktop::features::settings::search::search;
use aval_desktop::features::settings::sections::Section;
use aval_desktop_core::settings::Settings;

fn titles(query: &str) -> Vec<(Section, Vec<String>)> {
    search(query, &Settings::default())
        .into_iter()
        .map(|(section, rows)| (section, rows.into_iter().map(|r| r.title).collect()))
        .collect()
}

#[test]
fn ignores_accents_and_case() {
    assert_eq!(
        titles("TAMANO"),
        [(
            Section::Appearance,
            vec!["Tamaño de letra en la terminal".to_string()]
        )]
    );
}

#[test]
fn matches_hints_across_sections() {
    // "cursor" is in a hint of Reducir movimiento and in the title of Cursor parpadeante.
    assert_eq!(
        titles("cursor"),
        [(
            Section::Motion,
            vec![
                "Reducir movimiento".to_string(),
                "Cursor parpadeante".to_string()
            ]
        )]
    );
    let sections: Vec<Section> = titles("agente").into_iter().map(|(s, _)| s).collect();
    assert_eq!(sections, [Section::Notifications, Section::Water]);
}

#[test]
fn no_match_is_empty() {
    assert!(titles("zzz").is_empty());
}
