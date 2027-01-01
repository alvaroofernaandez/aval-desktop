//! No colour literal outside `crates/app/src/theme/`. A file that must hold a
//! board's own colours (brand logos, image previews) starts a line with
//! `// board-colours: <Board>`.

use std::path::{Path, PathBuf};

/// `path:line: text` of every colour literal under `root`, outside `theme/` and marked files.
fn find_literals(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if path != root.join("theme") {
                    dirs.push(path);
                }
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            if text
                .lines()
                .any(|l| l.trim_start().starts_with("// board-colours: "))
            {
                continue;
            }
            for (n, line) in text.lines().enumerate() {
                if is_literal(line) {
                    found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                }
            }
        }
    }
    found.sort();
    found
}

const CALLS: &[&str] = &["rgb(0x", "rgba(0x", "hsla(", "Rgba {", "Hsla {"];

fn is_literal(line: &str) -> bool {
    // A return type is not a literal: `fn ink() -> Rgba {`.
    let line = &line.replace("-> Rgba {", "").replace("-> Hsla {", "");
    CALLS.iter().any(|c| line.contains(c)) || has_hex_string(line)
}

/// A `"#rgb"`, `"#rrggbb"` or `"#rrggbbaa"` string.
fn has_hex_string(line: &str) -> bool {
    line.match_indices("\"#").any(|(i, _)| {
        let rest = &line[i + 2..];
        let len = rest.find('"').unwrap_or(0);
        matches!(len, 3 | 6 | 8) && rest[..len].chars().all(|c| c.is_ascii_hexdigit())
    })
}

fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

#[test]
fn a_literal_outside_theme_is_found() {
    let dir = tree(&[
        ("features/view.rs", "fn a() {}\nlet c = rgb(0x1a1a1a);\n"),
        ("features/hex.rs", "let s = \"#e46876\";\n"),
        ("features/hsla.rs", "let c = hsla(0.5, 0.2, 0.1, 1.0);\n"),
        (
            "features/struct.rs",
            "let c = Rgba { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };\n",
        ),
    ]);
    let found = find_literals(dir.path());
    assert_eq!(found.len(), 4, "{found:#?}");
    assert!(
        found
            .iter()
            .any(|f| f.ends_with("view.rs:2: let c = rgb(0x1a1a1a);")),
        "{found:#?}"
    );
}

#[test]
fn theme_and_marked_files_are_allowed() {
    let dir = tree(&[
        (
            "theme/colors.rs",
            "const A: Rgba = hex(0x000000ff);\nlet c = rgb(0x1a1a1a);\n",
        ),
        (
            "brand/logos.rs",
            "// board-colours: Brands\nlet c = rgb(0x24292f);\n",
        ),
        ("features/plain.rs", "let issue = \"#34\";\nlet n = 0x1a;\n"),
        (
            "features/returns.rs",
            "fn ink(c: &Colors) -> Rgba {\n    c.fg\n}\nfn dim() -> Hsla {\n",
        ),
    ]);
    assert_eq!(find_literals(dir.path()), Vec::<String>::new());
}

#[test]
fn the_app_has_no_literal_outside_theme() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let found = find_literals(&src);
    assert!(
        found.is_empty(),
        "colour literals outside theme/:\n{}",
        found.join("\n")
    );
}
