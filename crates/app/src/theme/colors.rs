//! Colour tokens: `color.<theme>` and `ansi.<theme>` of design/tokens.json.

use gpui::Rgba;

/// A token's name in design/tokens.json and its value.
pub type Entry = (&'static str, Rgba);

/// `0xRRGGBB` as an opaque colour; `const` so the table needs no startup work.
pub(super) const fn hex(v: u32) -> Rgba {
    alpha(v, 1.0)
}

/// `0xRRGGBB` with the exact alpha of tokens.json (`rgba(.., .12)`), not rounded to 8 bits.
/// `c` with its opacity set to `a`, for marks drawn over text.
pub fn faded(c: Rgba, a: f32) -> Rgba {
    Rgba { a, ..c }
}

const fn alpha(v: u32, a: f32) -> Rgba {
    Rgba {
        r: ((v >> 16) & 0xff) as f32 / 255.0,
        g: ((v >> 8) & 0xff) as f32 / 255.0,
        b: (v & 0xff) as f32 / 255.0,
        a,
    }
}

/// Chrome colours. `strong` is the strong border; the `*_bg` tints and `scrim` carry alpha.
pub struct Colors {
    pub win: Rgba,
    pub panel: Rgba,
    pub raised: Rgba,
    pub hover: Rgba,
    pub sel: Rgba,
    pub border: Rgba,
    pub strong: Rgba,
    pub fg: Rgba,
    pub muted: Rgba,
    pub ok: Rgba,
    pub warn: Rgba,
    pub fail: Rgba,
    pub ok_bg: Rgba,
    pub warn_bg: Rgba,
    pub fail_bg: Rgba,
    pub on_fail: Rgba,
    pub scrim: Rgba,
}

impl Colors {
    pub fn entries(&self) -> Vec<Entry> {
        vec![
            ("win", self.win),
            ("panel", self.panel),
            ("raised", self.raised),
            ("hover", self.hover),
            ("sel", self.sel),
            ("border", self.border),
            ("strong", self.strong),
            ("fg", self.fg),
            ("muted", self.muted),
            ("ok", self.ok),
            ("warn", self.warn),
            ("fail", self.fail),
            ("okBg", self.ok_bg),
            ("warnBg", self.warn_bg),
            ("failBg", self.fail_bg),
            ("onFail", self.on_fail),
            ("scrim", self.scrim),
        ]
    }
}

/// The terminal palette: foreground, cursor, dim and seven hues.
pub struct Ansi {
    pub fg: Rgba,
    pub cur: Rgba,
    pub dim: Rgba,
    pub blue: Rgba,
    pub cyan: Rgba,
    pub green: Rgba,
    pub yellow: Rgba,
    pub red: Rgba,
    pub violet: Rgba,
    pub pink: Rgba,
}

impl Ansi {
    pub fn entries(&self) -> Vec<Entry> {
        vec![
            ("fg", self.fg),
            ("cur", self.cur),
            ("dim", self.dim),
            ("blue", self.blue),
            ("cyan", self.cyan),
            ("green", self.green),
            ("yellow", self.yellow),
            ("red", self.red),
            ("violet", self.violet),
            ("pink", self.pink),
        ]
    }
}

pub static DARK: Colors = Colors {
    win: hex(0x000000),
    panel: hex(0x0b0b0b),
    raised: hex(0x141414),
    hover: hex(0x1c1c1c),
    sel: hex(0x262626),
    border: hex(0x2e2e2e),
    strong: hex(0x808080),
    fg: hex(0xffffff),
    muted: hex(0xa3a3a3),
    ok: hex(0x98bb6c),
    warn: hex(0xe6c384),
    fail: hex(0xe46876),
    ok_bg: alpha(0x98bb6c, 0.12),
    warn_bg: alpha(0xe6c384, 0.12),
    fail_bg: alpha(0xe46876, 0.12),
    on_fail: hex(0x000000),
    scrim: alpha(0x000000, 0.60),
};

pub static LIGHT: Colors = Colors {
    win: hex(0xf0f0f0),
    panel: hex(0xffffff),
    raised: hex(0xffffff),
    hover: hex(0xf2f2f2),
    sel: hex(0xe6e6e6),
    border: hex(0xd4d4d4),
    strong: hex(0x6b6b6b),
    fg: hex(0x000000),
    muted: hex(0x525252),
    ok: hex(0x5a7339),
    warn: hex(0x77713f),
    fail: hex(0xc34043),
    ok_bg: alpha(0x5a7339, 0.10),
    warn_bg: alpha(0x77713f, 0.10),
    fail_bg: alpha(0xc34043, 0.10),
    on_fail: hex(0xffffff),
    scrim: alpha(0x000000, 0.32),
};

pub static ANSI_DARK: Ansi = Ansi {
    fg: hex(0xdcd7ba),
    cur: hex(0xc8c093),
    dim: hex(0xa3a3a3),
    blue: hex(0x7e9cd8),
    cyan: hex(0x7fb4ca),
    green: hex(0x98bb6c),
    yellow: hex(0xe6c384),
    red: hex(0xe46876),
    violet: hex(0x957fb8),
    pink: hex(0xd27e99),
};

pub static ANSI_LIGHT: Ansi = Ansi {
    fg: hex(0x000000),
    cur: hex(0x000000),
    dim: hex(0x525252),
    blue: hex(0x000000),
    cyan: hex(0x525252),
    green: hex(0x5a7339),
    yellow: hex(0x77713f),
    red: hex(0xc34043),
    violet: hex(0x000000),
    pink: hex(0x000000),
};

/// WCAG 2 contrast ratio of two opaque colours, 1.0 to 21.0.
pub fn contrast(a: Rgba, b: Rgba) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn luminance(c: Rgba) -> f32 {
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// `fg` composited over an opaque `bg`.
pub fn over(fg: Rgba, bg: Rgba) -> Rgba {
    let mix = |f: f32, b: f32| f * fg.a + b * (1.0 - fg.a);
    Rgba {
        r: mix(fg.r, bg.r),
        g: mix(fg.g, bg.g),
        b: mix(fg.b, bg.b),
        a: 1.0,
    }
}
