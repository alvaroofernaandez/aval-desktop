//! The bundled fonts are exactly the files `SOURCES.md` records.

use std::fs;
use std::path::PathBuf;

use aval_desktop::fonts::FILES;
use sha2::{Digest, Sha256};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/fonts")
}

#[test]
fn every_font_hash_equals_sources() {
    let sources = fs::read_to_string(dir().join("SOURCES.md")).expect("SOURCES.md");
    for (name, bytes) in FILES {
        let hash = Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let line = sources
            .lines()
            .find(|l| l.contains(&format!("`{name}`")))
            .unwrap_or_else(|| panic!("{name} missing from SOURCES.md"));
        assert!(line.contains(&hash), "{name}: {hash} not in {line}");
    }
}

#[test]
fn the_six_fonts_and_both_licences_ship() {
    let names: Vec<_> = FILES.iter().map(|(n, _)| *n).collect();
    assert_eq!(
        names,
        [
            "Inter-Regular.ttf",
            "Inter-Medium.ttf",
            "Inter-SemiBold.ttf",
            "Inter-Bold.ttf",
            "JetBrainsMono-Regular.ttf",
            "JetBrainsMono-Medium.ttf",
        ]
    );
    for licence in ["Inter-OFL.txt", "JetBrainsMono-OFL.txt"] {
        let text = fs::read_to_string(dir().join(licence)).unwrap();
        assert!(
            text.contains("SIL Open Font License, Version 1.1"),
            "{licence}"
        );
    }
}
