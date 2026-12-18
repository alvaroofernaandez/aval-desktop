//! No user-facing prose in the app sources: every visible text comes from the catalogs, so
//! switching the language changes the whole window (#22). A literal that reads as a phrase
//! (letters and at least one space, starting with a letter) is flagged unless the line is a
//! log, a panic message, an assertion, a comment or an attribute, or the file is on the
//! allow-list below (proper nouns that are not translated).

use std::fs;
use std::path::{Path, PathBuf};

/// Files whose literals are product names, not copy.
const ALLOWED_FILES: &[&str] = &["brand.rs"];

/// Exact literals that are not copy: the font family, the app bundle name, HTTP headers and
/// the internal reasons of an `Err(String)` that are logged and never drawn.
const ALLOWED_LITERALS: &[&str] = &[
    "JetBrains Mono",
    // A command as the CLI is typed, not copy.
    "aval lesson test",
    "git push origin main",
    "aval desktop.app",
    "aval desktop",
    "aval not found",
    "Accept: application/vnd.github+json",
    "User-Agent: aval-desktop",
    "core did not answer",
    "version changed",
    "no repository",
    "HTTP error",
];

/// A line holding one of these is not UI text.
const NOT_UI: &[&str] = &[
    "//",
    "tracing::",
    "expect(",
    "panic!",
    "assert",
    "#[",
    "unreachable!",
    "debug_assert",
    "write!",
    "writeln!",
    "eprintln!",
    "println!",
    "Err(",
    "anyhow!",
    "env!",
    "include_str!",
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "bench") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The string literals of one line, without escapes handled beyond `\"`.
fn literals(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = line.chars().peekable();
    let mut current: Option<String> = None;
    while let Some(c) = chars.next() {
        match (&mut current, c) {
            (None, '"') => current = Some(String::new()),
            (Some(text), '\\') => {
                if let Some(next) = chars.next() {
                    text.push(next);
                }
            }
            (Some(_), '"') => found.extend(current.take()),
            (Some(text), c) => text.push(c),
            (None, _) => {}
        }
    }
    found
}

fn reads_as_prose(text: &str) -> bool {
    let letters = text.chars().filter(|c| c.is_alphabetic()).count();
    text.contains(' ')
        && text.chars().next().is_some_and(char::is_alphabetic)
        && letters >= 4
        && !text.contains('{')
}

#[test]
fn the_app_sources_hold_no_hardcoded_prose() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    let mut hits = Vec::new();
    for file in files {
        let name = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if ALLOWED_FILES.contains(&name) {
            continue;
        }
        let source = fs::read_to_string(&file).expect("read source");
        for (n, line) in source.lines().enumerate() {
            if NOT_UI.iter().any(|m| line.contains(m)) {
                continue;
            }
            for text in literals(line) {
                if reads_as_prose(&text) && !ALLOWED_LITERALS.contains(&text.as_str()) {
                    hits.push(format!("{}:{}: {text:?}", file.display(), n + 1));
                }
            }
        }
    }
    assert!(hits.is_empty(), "hardcoded text:\n{}", hits.join("\n"));
}

#[test]
fn the_scan_flags_prose_and_lets_keys_and_ids_through() {
    assert!(reads_as_prose("Nuevo espacio"));
    assert!(reads_as_prose("Close the panel"));
    assert!(!reads_as_prose("settings.title"));
    assert!(!reads_as_prose("ob-skip"));
    assert!(!reads_as_prose("{n} de {total}"));
    assert_eq!(
        literals(r#"t("a.b") + "Hola mundo""#),
        ["a.b", "Hola mundo"]
    );
}
