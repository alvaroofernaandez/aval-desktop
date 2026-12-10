//! The app icon and logo masters are the boards' inline SVGs.

use std::fs;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The first `<svg>` on `board` whose opening tag contains `tag`, with the
/// board's default `{{dot}}` (#ffffff).
fn board_svg(board: &str, tag: &str) -> String {
    let path = root().join(format!("../../design/canvas/{board}.dc.html"));
    let html = fs::read_to_string(path).unwrap();
    html.match_indices("<svg ")
        .map(|(i, _)| &html[i..i + html[i..].find("</svg>").unwrap() + 6])
        .find(|svg| svg[..svg.find('>').unwrap()].contains(tag))
        .unwrap_or_else(|| panic!("{board}: no <svg> with {tag}"))
        .replace("{{dot}}", "#ffffff")
}

/// viewBox and children: the root's size and labels belong to the board's layout.
fn essence(svg: &str) -> (String, String) {
    let open = &svg[..svg.find('>').unwrap()];
    let vb = open
        .split("viewBox=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    let body = &svg[open.len() + 1..svg.rfind("</svg>").unwrap()];
    let body: String = body.split_whitespace().collect::<Vec<_>>().join(" ");
    (vb.to_string(), body)
}

fn assert_master(file: &str, board: &str, tag: &str) {
    let master = fs::read_to_string(root().join("assets").join(file))
        .unwrap_or_else(|_| panic!("{file} missing"));
    assert!(
        master.contains("xmlns=\"http://www.w3.org/2000/svg\""),
        "{file}: no xmlns"
    );
    assert_eq!(essence(&master), essence(&board_svg(board, tag)), "{file}");
}

#[test]
fn icon_variants_equal_the_board() {
    assert_master("icons/default.svg", "AppIcons", "Icono por defecto");
    assert_master("icons/light.svg", "AppIcons", "Icono claro");
    assert_master("icons/tinted.svg", "AppIcons", "Icono tintado");
}

#[test]
fn icon_tiers_equal_the_board() {
    // 64 cells is the default variant; 32 cells from 128 px; the 16x16 drawing at 64 px or less.
    assert_master("icons/tier-128.svg", "AppIcons", r#"width="112""#);
    assert_master(
        "icons/tier-64.svg",
        "AppIcons",
        r#"width="64" height="64" shape-rendering"#,
    );
}

#[test]
fn logos_equal_the_boards() {
    assert_master(
        "logo/master.svg",
        "AppIcons",
        r#"width="24" height="24" aria-hidden"#,
    );
    assert_master("logo/dots.svg", "AppIcons", r#"width="88""#);
    assert_master(
        "logo/horizontal.svg",
        "LogoSystem",
        "Firma horizontal sobre papel",
    );
    assert_master(
        "logo/vertical.svg",
        "LogoSystem",
        "Firma vertical sobre papel",
    );
}

#[test]
fn the_logo_readme_keeps_the_never_rules() {
    let readme = fs::read_to_string(root().join("assets/logo/README.md")).expect("README.md");
    for rule in ["frame", "colour", "gradient", "stroke"] {
        assert!(
            readme.to_lowercase().contains(rule),
            "README misses the {rule} rule"
        );
    }
}
