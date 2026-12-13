//! The terminal palettes of `appearance.colors` (#21). A palette changes the ANSI table only;
//! chrome and state colours stay Tinta.
//!
//! aval keeps one hand-written copy per family in `internal/ui/palette_*.go` (single theme
//! source: alvaroofernaandez/aval#52 is still open), so this is the desktop's own copy.
//! Slot mapping: `fg` is aval's `text`, `cur` its `muted`, `green`/`yellow`/`red` its
//! `ok`/`warn`/`fail`, `dim` the Tinta dim. `blue`, `cyan`, `violet` and `pink` are not in aval's
//! families; they come from the upstream files that aval's `themes/SOURCES.md` names, each tagged
//! with its upstream name when swapped. The terminal paints on the Tinta panel, so every value
//! must reach 4.5:1 there. One that does not is swapped as the Tinta light set does (hues to `fg`,
//! cyan to `dim`, as aval's states fall back to `strong`); the swap and its ratio are noted
//! above the table. A hue the upstream family lacks is swapped the same way.
//! Kanagawa dark is `ANSI_DARK` (tokens.json). aval's `terminal` and `mono` families are not
//! offered: they carry no colour of their own.

use std::sync::atomic::{AtomicUsize, Ordering};

use aval_desktop_core::settings::Colors as Choice;

use super::colors::{ANSI_DARK, ANSI_LIGHT, Ansi, hex};

/// The palette the window paints with: the app sets it from `appearance.colors`.
static ACTIVE: AtomicUsize = AtomicUsize::new(0);

pub fn set_active(choice: Choice) {
    let at = Choice::ALL.iter().position(|c| *c == choice).unwrap_or(0);
    ACTIVE.store(at, Ordering::Relaxed);
}

pub fn active() -> Choice {
    Choice::ALL
        .get(ACTIVE.load(Ordering::Relaxed))
        .copied()
        .unwrap_or_default()
}

/// A palette's two sets; `None` marks a family with no such variant.
pub struct Variants {
    pub dark: Option<&'static Ansi>,
    pub light: Option<&'static Ansi>,
}

/// The sets of `choice`.
pub fn variants(choice: Choice) -> Variants {
    let (dark, light) = match choice {
        Choice::Ink => (&ANSI_DARK, Some(&ANSI_LIGHT)),
        Choice::Kanagawa => (&ANSI_DARK, Some(&KANAGAWA_LIGHT)),
        Choice::Catppuccin => (&CATPPUCCIN_DARK, Some(&CATPPUCCIN_LIGHT)),
        Choice::TokyoNight => (&TOKYO_NIGHT_DARK, Some(&TOKYO_NIGHT_LIGHT)),
        Choice::Gruvbox => (&GRUVBOX_DARK, Some(&GRUVBOX_LIGHT)),
        Choice::Dracula => (&DRACULA_DARK, Some(&DRACULA_LIGHT)),
        Choice::Nord => (&NORD_DARK, None),
        Choice::RosePine => (&ROSE_PINE_DARK, Some(&ROSE_PINE_LIGHT)),
        Choice::Solarized => (&SOLARIZED_DARK, Some(&SOLARIZED_LIGHT)),
        Choice::OneDark => (&ONE_DARK_DARK, None),
        Choice::Everforest => (&EVERFOREST_DARK, Some(&EVERFOREST_LIGHT)),
    };
    Variants {
        dark: Some(dark),
        light,
    }
}

/// Whether `choice` has a set for the theme; a dark-only palette is disabled in light.
pub fn available(choice: Choice, light: bool) -> bool {
    let v = variants(choice);
    if light { v.light } else { v.dark }.is_some()
}

/// The table to paint: the set of `choice`, or Tinta where it has none (the setting is kept).
pub fn ansi(choice: Choice, light: bool) -> &'static Ansi {
    let v = variants(choice);
    if light {
        v.light.unwrap_or(&ANSI_LIGHT)
    } else {
        v.dark.unwrap_or(&ANSI_DARK)
    }
}

/// catppuccin mocha.
pub static CATPPUCCIN_DARK: Ansi = Ansi {
    fg: hex(0xcdd6f4),
    cur: hex(0xa6adc8),
    dim: hex(0xa3a3a3),
    blue: hex(0x89b4fa),
    cyan: hex(0x89dceb),
    green: hex(0xa6e3a1),
    yellow: hex(0xf9e2af),
    red: hex(0xf38ba8),
    violet: hex(0xcba6f7),
    pink: hex(0xf5c2e7),
};

/// catppuccin latte.
// cyan: upstream sky #04a5e5 is 2.79:1 on the panel; dim used.
// pink: upstream pink #ea76cb is 2.64:1 on the panel; fg used.
pub static CATPPUCCIN_LIGHT: Ansi = Ansi {
    fg: hex(0x4c4f69),
    cur: hex(0x5c5f77),
    dim: hex(0x525252),
    blue: hex(0x1e66f5),
    cyan: hex(0x525252),
    green: hex(0x4c4f69),
    yellow: hex(0x4c4f69),
    red: hex(0xd20f39),
    violet: hex(0x8839ef),
    pink: hex(0x4c4f69),
};

/// tokyonight night.
pub static TOKYO_NIGHT_DARK: Ansi = Ansi {
    fg: hex(0xc0caf5),
    cur: hex(0xa9b1d6),
    dim: hex(0xa3a3a3),
    blue: hex(0x7aa2f7),
    cyan: hex(0x7dcfff),
    green: hex(0x9ece6a),
    yellow: hex(0xe0af68),
    red: hex(0xf7768e),
    violet: hex(0x9d7cd8),
    pink: hex(0xff007c),
};

/// tokyonight day.
// blue: upstream blue #2e7de9 is 4.02:1 on the panel; fg used.
// red: upstream value #f52a65 is 3.89:1 on the panel; fg used.
pub static TOKYO_NIGHT_LIGHT: Ansi = Ansi {
    fg: hex(0x3760bf),
    cur: hex(0x3760bf),
    dim: hex(0x525252),
    blue: hex(0x3760bf),
    cyan: hex(0x007197),
    green: hex(0x587539),
    yellow: hex(0x8c6c3e),
    red: hex(0x3760bf),
    violet: hex(0x7847bd),
    pink: hex(0xd20065),
};

/// gruvbox dark.
// pink: upstream has no such hue; fg used, as the Tinta set does.
pub static GRUVBOX_DARK: Ansi = Ansi {
    fg: hex(0xebdbb2),
    cur: hex(0xa89984),
    dim: hex(0xa3a3a3),
    blue: hex(0x83a598),
    cyan: hex(0x8ec07c),
    green: hex(0xb8bb26),
    yellow: hex(0xfabd2f),
    red: hex(0xfb4934),
    violet: hex(0xd3869b),
    pink: hex(0xebdbb2),
};

/// gruvbox light.
// yellow: upstream value #b57614 is 3.77:1 on the panel; fg used.
// pink: upstream has no such hue; fg used, as the Tinta set does.
pub static GRUVBOX_LIGHT: Ansi = Ansi {
    fg: hex(0x3c3836),
    cur: hex(0x665c54),
    dim: hex(0x525252),
    blue: hex(0x076678),
    cyan: hex(0x427b58),
    green: hex(0x79740e),
    yellow: hex(0x3c3836),
    red: hex(0x9d0006),
    violet: hex(0x8f3f71),
    pink: hex(0x3c3836),
};

/// dracula.
// blue: upstream has no such hue; fg used, as the Tinta set does.
pub static DRACULA_DARK: Ansi = Ansi {
    fg: hex(0xf8f8f2),
    cur: hex(0xf8f8f2),
    dim: hex(0xa3a3a3),
    blue: hex(0xf8f8f2),
    cyan: hex(0x8be9fd),
    green: hex(0x50fa7b),
    yellow: hex(0xf1fa8c),
    red: hex(0xff5555),
    violet: hex(0xbd93f9),
    pink: hex(0xff79c6),
};

/// dracula alucard.
// blue: upstream has no such hue; fg used, as the Tinta set does.
pub static DRACULA_LIGHT: Ansi = Ansi {
    fg: hex(0x1f1f1f),
    cur: hex(0x6c664b),
    dim: hex(0x525252),
    blue: hex(0x1f1f1f),
    cyan: hex(0x036a96),
    green: hex(0x14710a),
    yellow: hex(0x846e15),
    red: hex(0xcb3a2a),
    violet: hex(0x644ac9),
    pink: hex(0xa3144d),
};

/// nord.
// pink: upstream has no such hue; fg used, as the Tinta set does.
pub static NORD_DARK: Ansi = Ansi {
    fg: hex(0xd8dee9),
    cur: hex(0xd8dee9),
    dim: hex(0xa3a3a3),
    blue: hex(0x81a1c1),
    cyan: hex(0x88c0d0),
    green: hex(0xa3be8c),
    yellow: hex(0xebcb8b),
    red: hex(0xbf616a),
    violet: hex(0xb48ead),
    pink: hex(0xd8dee9),
};

/// rose-pine.
// blue: upstream has no such hue; fg used, as the Tinta set does.
// green: upstream value #31748f is 3.77:1 on the panel; fg used.
pub static ROSE_PINE_DARK: Ansi = Ansi {
    fg: hex(0xe0def4),
    cur: hex(0x908caa),
    dim: hex(0xa3a3a3),
    blue: hex(0xe0def4),
    cyan: hex(0x9ccfd8),
    green: hex(0xe0def4),
    yellow: hex(0xf6c177),
    red: hex(0xeb6f92),
    violet: hex(0xc4a7e7),
    pink: hex(0xebbcba),
};

/// rose-pine dawn.
// blue: upstream has no such hue; fg used, as the Tinta set does.
// cyan: upstream foam #56949f is 3.42:1 on the panel; dim used.
// red: upstream value #b4637a is 4.19:1 on the panel; fg used.
// violet: upstream iris #907aa9 is 3.79:1 on the panel; fg used.
// pink: upstream rose #d7827e is 2.84:1 on the panel; fg used.
pub static ROSE_PINE_LIGHT: Ansi = Ansi {
    fg: hex(0x464261),
    cur: hex(0x464261),
    dim: hex(0x525252),
    blue: hex(0x464261),
    cyan: hex(0x525252),
    green: hex(0x286983),
    yellow: hex(0x464261),
    red: hex(0x464261),
    violet: hex(0x464261),
    pink: hex(0x464261),
};

/// solarized dark.
// red: upstream value #dc322f is 4.26:1 on the panel; fg used.
// violet: upstream violet #6c71c4 is 4.50:1 on the panel; fg used.
// pink: upstream magenta #d33682 is 4.33:1 on the panel; fg used.
pub static SOLARIZED_DARK: Ansi = Ansi {
    fg: hex(0x839496),
    cur: hex(0x839496),
    dim: hex(0xa3a3a3),
    blue: hex(0x268bd2),
    cyan: hex(0x2aa198),
    green: hex(0x859900),
    yellow: hex(0xb58900),
    red: hex(0x839496),
    violet: hex(0x839496),
    pink: hex(0x839496),
};

/// solarized light.
// blue: upstream blue #268bd2 is 3.68:1 on the panel; fg used.
// cyan: upstream cyan #2aa198 is 3.16:1 on the panel; dim used.
// violet: upstream violet #6c71c4 is 4.38:1 on the panel; fg used.
pub static SOLARIZED_LIGHT: Ansi = Ansi {
    fg: hex(0x586e75),
    cur: hex(0x586e75),
    dim: hex(0x525252),
    blue: hex(0x586e75),
    cyan: hex(0x525252),
    green: hex(0x586e75),
    yellow: hex(0x586e75),
    red: hex(0xdc322f),
    violet: hex(0x586e75),
    pink: hex(0xd33682),
};

/// onedark.
// pink: upstream has no such hue; fg used, as the Tinta set does.
pub static ONE_DARK_DARK: Ansi = Ansi {
    fg: hex(0xabb2bf),
    cur: hex(0xabb2bf),
    dim: hex(0xa3a3a3),
    blue: hex(0x61afef),
    cyan: hex(0x56b6c2),
    green: hex(0x98c379),
    yellow: hex(0xe5c07b),
    red: hex(0xe06c75),
    violet: hex(0xc678dd),
    pink: hex(0xabb2bf),
};

/// everforest dark.
// pink: upstream has no such hue; fg used, as the Tinta set does.
pub static EVERFOREST_DARK: Ansi = Ansi {
    fg: hex(0xd3c6aa),
    cur: hex(0x9da9a0),
    dim: hex(0xa3a3a3),
    blue: hex(0x7fbbb3),
    cyan: hex(0x83c092),
    green: hex(0xa7c080),
    yellow: hex(0xdbbc7f),
    red: hex(0xe67e80),
    violet: hex(0xd699b6),
    pink: hex(0xd3c6aa),
};

/// everforest light.
// blue: upstream blue #3a94c5 is 3.38:1 on the panel; fg used.
// cyan: upstream aqua #35a77c is 3.01:1 on the panel; dim used.
// red: upstream value #f85552 is 3.27:1 on the panel; fg used.
// violet: upstream purple #df69ba is 3.06:1 on the panel; fg used.
// pink: upstream has no such hue; fg used, as the Tinta set does.
pub static EVERFOREST_LIGHT: Ansi = Ansi {
    fg: hex(0x5c6a72),
    cur: hex(0x5c6a72),
    dim: hex(0x525252),
    blue: hex(0x5c6a72),
    cyan: hex(0x525252),
    green: hex(0x5c6a72),
    yellow: hex(0x5c6a72),
    red: hex(0x5c6a72),
    violet: hex(0x5c6a72),
    pink: hex(0x5c6a72),
};

/// kanagawa lotus.
// green: upstream value #6f894e is 3.91:1 on the panel; fg used.
// pink: upstream lotusPink #b35b79 is 4.48:1 on the panel; fg used.
pub static KANAGAWA_LIGHT: Ansi = Ansi {
    fg: hex(0x545464),
    cur: hex(0x545464),
    dim: hex(0x525252),
    blue: hex(0x4d699b),
    cyan: hex(0x597b75),
    green: hex(0x545464),
    yellow: hex(0x77713f),
    red: hex(0xc84053),
    violet: hex(0x624c83),
    pink: hex(0x545464),
};
