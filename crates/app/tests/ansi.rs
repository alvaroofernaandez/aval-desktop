//! 16, 256 and true colour resolve from the active palette, once per frame.

use aval_desktop::theme::ansi::{Resolver, TermColor, builds};
use aval_desktop::theme::palette;
use aval_desktop_core::settings::Theme;
use gpui::{Rgba, WindowAppearance};

fn u8s(c: Rgba) -> [u8; 3] {
    [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8)
}

#[test]
fn sixteen_named_colours_follow_the_owner_mapping() {
    for theme in [Theme::Dark, Theme::Light] {
        let p = palette(theme, WindowAppearance::Dark);
        let (c, a) = (p.colors, p.ansi);
        let r = Resolver::new(&p);
        let expected = [
            c.win, a.red, a.green, a.yellow, a.blue, a.violet, a.cyan, c.fg, a.dim, a.red, a.green,
            a.yellow, a.blue, a.pink, a.cyan, c.fg,
        ];
        for (i, want) in expected.into_iter().enumerate() {
            assert_eq!(
                r.resolve(TermColor::Indexed(i as u8)),
                want,
                "{theme:?} index {i}"
            );
        }
        assert_eq!(r.resolve(TermColor::Foreground), a.fg);
        assert_eq!(r.resolve(TermColor::Background), c.panel);
        assert_eq!(r.resolve(TermColor::Cursor), a.cur);
    }
}

#[test]
fn indexed_256_uses_the_xterm_cube_and_greys() {
    let r = Resolver::new(&palette(Theme::Dark, WindowAppearance::Dark));
    let at = |i| u8s(r.resolve(TermColor::Indexed(i)));
    assert_eq!(at(16), [0, 0, 0]);
    assert_eq!(at(17), [0, 0, 95]);
    assert_eq!(at(196), [255, 0, 0]);
    assert_eq!(at(231), [255, 255, 255]);
    assert_eq!(at(232), [8, 8, 8]);
    assert_eq!(at(255), [238, 238, 238]);
}

#[test]
fn true_colour_passes_through() {
    let r = Resolver::new(&palette(Theme::Light, WindowAppearance::Light));
    assert_eq!(u8s(r.resolve(TermColor::Rgb(12, 200, 99))), [12, 200, 99]);
}

#[test]
fn a_frame_builds_one_resolver_for_every_cell() {
    let before = builds();
    let r = Resolver::new(&palette(Theme::Dark, WindowAppearance::Dark));
    for i in 0..10_000u32 {
        r.resolve(TermColor::Indexed((i % 256) as u8));
    }
    assert_eq!(builds() - before, 1);
}
