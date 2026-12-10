//! The brand marks equal table `B` of design/canvas/Brand.dc.html, and a brand
//! colour is kept only at 3:1 on `panel`.

use std::fs;
use std::path::PathBuf;

use aval_desktop::brand::{Brand, INK_DARK, INK_LIGHT, fill};
use aval_desktop::theme::colors::{DARK, LIGHT, contrast};
use gpui::{Rgba, rgb};
use serde_json::{Map, Value};

const BOARD: &str = include_str!("../../../design/canvas/Brand.dc.html");

fn table() -> Map<String, Value> {
    let start = BOARD.find("const B = ").unwrap() + "const B = ".len();
    let end = start + BOARD[start..].find(";\n").unwrap();
    serde_json::from_str(&BOARD[start..end]).unwrap()
}

fn hex(v: &Value) -> Option<Rgba> {
    v.as_str()
        .map(|s| rgb(u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap()))
}

#[test]
fn claude_light_keeps_its_colour_at_3_12_on_panel() {
    assert_eq!(Brand::Claude.colour(true), rgb(0xd97757));
    let ratio = contrast(rgb(0xd97757), LIGHT.panel);
    assert!((ratio - 3.12).abs() < 0.01, "{ratio}");
}

#[test]
fn every_kept_colour_reaches_3_to_1_on_panel_and_equals_the_board() {
    let b = table();
    for brand in Brand::ALL {
        let entry = &b[brand.id()];
        for (light, colors, ink) in [(false, &DARK, INK_DARK), (true, &LIGHT, INK_LIGHT)] {
            let got = brand.colour(light);
            let want = hex(&entry[if light { "light" } else { "dark" }]).unwrap_or(ink);
            assert_eq!(got, want, "{} light={light}", brand.id());
            assert!(
                got == ink || contrast(got, colors.panel) >= 3.0,
                "{}",
                brand.id()
            );
        }
    }
}

#[test]
fn a_colour_under_3_to_1_falls_back_to_ink() {
    // Homebrew's #FBB040 is 1.8:1 on white: the board leaves it out in light.
    assert_eq!(fill(Some(rgb(0xfbb040)), LIGHT.panel, INK_LIGHT), INK_LIGHT);
    assert_eq!(fill(None, DARK.panel, INK_DARK), INK_DARK);
    assert_eq!(
        fill(Some(rgb(0xfbb040)), DARK.panel, INK_DARK),
        rgb(0xfbb040)
    );
}

#[test]
fn every_brand_has_its_svg_label_and_aspect() {
    let b = table();
    let ids: Vec<_> = Brand::ALL.iter().map(|b| b.id()).collect();
    assert_eq!(ids, b.keys().map(String::as_str).collect::<Vec<_>>());
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/brands");
    for brand in Brand::ALL {
        let entry = &b[brand.id()];
        let svg = fs::read_to_string(dir.join(format!("{}.svg", brand.id())))
            .unwrap_or_else(|_| panic!("{}.svg missing", brand.id()));
        assert!(
            svg.contains(&format!("viewBox=\"{}\"", entry["vb"].as_str().unwrap())),
            "{}",
            brand.id()
        );
        assert!(
            svg.contains(&format!("d=\"{}\"", entry["d"].as_str().unwrap())),
            "{}",
            brand.id()
        );
        assert_eq!(brand.label(), entry["label"].as_str().unwrap());
        assert_eq!(brand.aspect(), entry["aspect"].as_f64().unwrap() as f32);
    }
}
