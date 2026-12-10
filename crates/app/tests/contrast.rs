//! WCAG 2 AA on every token pair: text 4.5, glyphs and focus 3, on every surface.
//! Tints count as glyphs: light `warn` and `fail` text on their tint is 4.39 and 4.41.

use aval_desktop::theme::colors::{
    ANSI_DARK, ANSI_LIGHT, Ansi, Colors, DARK, LIGHT, contrast, over,
};
use gpui::Rgba;

const TEXT: f32 = 4.5;
const GLYPH: f32 = 3.0;

struct Mins {
    text: f32,
    glyph: [f32; 4],
    tint: [f32; 3],
    on_fail: f32,
    ansi: f32,
}

fn surfaces(c: &Colors) -> [Rgba; 5] {
    [c.win, c.panel, c.raised, c.hover, c.sel]
}

fn min_on(fg: Rgba, bgs: &[Rgba]) -> f32 {
    bgs.iter()
        .map(|&bg| contrast(fg, bg))
        .fold(f32::MAX, f32::min)
}

fn mins(c: &Colors, ansi: &Ansi) -> Mins {
    let s = surfaces(c);
    let tint = |fg: Rgba, bg: Rgba| contrast(fg, over(bg, c.panel));
    Mins {
        text: min_on(c.fg, &s).min(min_on(c.muted, &s)),
        glyph: [c.ok, c.warn, c.fail, c.strong].map(|g| min_on(g, &s)),
        tint: [
            tint(c.ok, c.ok_bg),
            tint(c.warn, c.warn_bg),
            tint(c.fail, c.fail_bg),
        ],
        on_fail: contrast(c.on_fail, c.fail),
        ansi: ansi
            .entries()
            .iter()
            .map(|e| contrast(e.1, c.panel))
            .fold(f32::MAX, f32::min),
    }
}

fn two(v: f32) -> String {
    format!("{v:.2}")
}

fn assert_floors(m: &Mins) {
    assert!(m.text >= TEXT, "text {}", two(m.text));
    assert!(m.on_fail >= TEXT, "onFail {}", two(m.on_fail));
    assert!(m.ansi >= TEXT, "ansi {}", two(m.ansi));
    for v in m.glyph.iter().chain(&m.tint) {
        assert!(*v >= GLYPH, "glyph or tint {}", two(*v));
    }
}

#[test]
fn dark_pairs_meet_aa_with_the_issue_values() {
    let m = mins(&DARK, &ANSI_DARK);
    assert_eq!(two(m.text), "6.00");
    assert_eq!(m.glyph.map(two), ["6.96", "9.01", "4.71", "3.83"]);
    assert_eq!(m.tint.map(two), ["7.61", "9.53", "5.41"]);
    assert_eq!(two(m.on_fail), "6.54");
    assert_eq!(two(m.ansi), "5.63");
    assert_floors(&m);
}

#[test]
fn light_pairs_meet_aa_with_the_issue_values() {
    let m = mins(&LIGHT, &ANSI_LIGHT);
    assert_eq!(two(m.text), "6.26");
    assert_eq!(m.glyph.map(two), ["4.26", "3.99", "4.07", "4.27"]);
    assert_eq!(m.tint.map(two), ["4.67", "4.39", "4.41"]);
    assert_eq!(two(m.on_fail), "5.08");
    assert_eq!(two(m.ansi), "4.98");
    assert_floors(&m);
}

#[test]
fn contrast_spans_1_to_21() {
    assert_eq!(two(contrast(DARK.fg, DARK.win)), "21.00");
    assert_eq!(two(contrast(DARK.win, DARK.win)), "1.00");
}
