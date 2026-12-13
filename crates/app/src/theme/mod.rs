//! aval's design tokens (design/tokens.json), written by hand; tests keep them equal.

pub mod ansi;
pub mod colors;
pub mod dots;
pub mod led;
pub mod motion;
pub mod palettes;

use aval_desktop_core::settings::Theme;
use gpui::WindowAppearance;

use colors::{ANSI_DARK, ANSI_LIGHT, Ansi, Colors, DARK, LIGHT};

/// The colours a window paints with.
pub struct Palette {
    pub colors: &'static Colors,
    pub ansi: &'static Ansi,
}

impl Palette {
    pub fn is_light(&self) -> bool {
        std::ptr::eq(self.colors, &LIGHT)
    }
}

/// `appearance.theme` picks the palette; `system` follows the OS appearance.
pub fn palette(theme: Theme, appearance: WindowAppearance) -> Palette {
    let dark = match theme {
        Theme::Dark => true,
        Theme::Light => false,
        Theme::System => matches!(
            appearance,
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        ),
    };
    if dark {
        Palette {
            colors: &DARK,
            ansi: &ANSI_DARK,
        }
    } else {
        Palette {
            colors: &LIGHT,
            ansi: &ANSI_LIGHT,
        }
    }
}
