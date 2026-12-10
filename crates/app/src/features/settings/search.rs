//! Filters the Settings rows by what was typed in the search field.

use aval_desktop_core::settings::Settings;

use super::sections::{Row, Section, rows};

/// Lowercase without accents, so "tamano" finds "Tamaño".
fn fold(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// The rows whose title or hint holds `query`, by section in nav order; empty when none does.
pub fn search(query: &str, settings: &Settings) -> Vec<(Section, Vec<Row>)> {
    let query = fold(query.trim());
    Section::ALL
        .into_iter()
        .map(|section| {
            let found: Vec<Row> = rows(section, settings)
                .into_iter()
                .filter(|r| fold(&r.title).contains(&query) || fold(&r.hint).contains(&query))
                .collect();
            (section, found)
        })
        .filter(|(_, found)| !found.is_empty())
        .collect()
}
