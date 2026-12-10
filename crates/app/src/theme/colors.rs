//! Colour tokens: `color.<theme>` and `ansi.<theme>` of design/tokens.json.

use gpui::Rgba;

/// A token's name in design/tokens.json and its value.
pub type Entry = (&'static str, Rgba);

/// `0xRRGGBBAA` as a colour; `const` so the table needs no startup work.
const fn hex(v: u32) -> Rgba {
    Rgba {
        r: ((v >> 24) & 0xff) as f32 / 255.0,
        g: ((v >> 16) & 0xff) as f32 / 255.0,
        b: ((v >> 8) & 0xff) as f32 / 255.0,
        a: (v & 0xff) as f32 / 255.0,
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

pub const DARK: Colors = Colors {
    win: hex(0x000000ff),
    panel: hex(0x0b0b0bff),
    raised: hex(0x141414ff),
    hover: hex(0x1c1c1cff),
    sel: hex(0x262626ff),
    border: hex(0x2e2e2eff),
    strong: hex(0x808080ff),
    fg: hex(0xffffffff),
    muted: hex(0xa3a3a3ff),
    ok: hex(0x98bb6cff),
    warn: hex(0xe6c384ff),
    fail: hex(0xe46876ff),
    ok_bg: hex(0x98bb6c1f),
    warn_bg: hex(0xe6c3841f),
    fail_bg: hex(0xe468761f),
    on_fail: hex(0x000000ff),
    scrim: hex(0x00000099),
};

pub const LIGHT: Colors = Colors {
    win: hex(0xf0f0f0ff),
    panel: hex(0xffffffff),
    raised: hex(0xffffffff),
    hover: hex(0xf2f2f2ff),
    sel: hex(0xe6e6e6ff),
    border: hex(0xd4d4d4ff),
    strong: hex(0x6b6b6bff),
    fg: hex(0x000000ff),
    muted: hex(0x525252ff),
    ok: hex(0x5a7339ff),
    warn: hex(0x77713fff),
    fail: hex(0xc34043ff),
    ok_bg: hex(0x5a73391a),
    warn_bg: hex(0x77713f1a),
    fail_bg: hex(0xc340431a),
    on_fail: hex(0xffffffff),
    scrim: hex(0x00000052),
};

pub const ANSI_DARK: Ansi = Ansi {
    fg: hex(0xdcd7baff),
    cur: hex(0xc8c093ff),
    dim: hex(0xa3a3a3ff),
    blue: hex(0x7e9cd8ff),
    cyan: hex(0x7fb4caff),
    green: hex(0x98bb6cff),
    yellow: hex(0xe6c384ff),
    red: hex(0xe46876ff),
    violet: hex(0x957fb8ff),
    pink: hex(0xd27e99ff),
};

pub const ANSI_LIGHT: Ansi = Ansi {
    fg: hex(0x000000ff),
    cur: hex(0x000000ff),
    dim: hex(0x525252ff),
    blue: hex(0x000000ff),
    cyan: hex(0x525252ff),
    green: hex(0x5a7339ff),
    yellow: hex(0x77713fff),
    red: hex(0xc34043ff),
    violet: hex(0x000000ff),
    pink: hex(0x000000ff),
};
