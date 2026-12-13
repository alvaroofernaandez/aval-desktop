//! Zoom steps of the terminal font, inside the setting's bounds.

use crate::settings::FontSize;

/// One step up (`delta` > 0) or down (`delta` < 0), held at the bounds.
pub fn step(size: FontSize, delta: i8) -> FontSize {
    let px = i16::from(size.get()) + i16::from(delta);
    u8::try_from(px)
        .ok()
        .and_then(FontSize::new)
        .unwrap_or(size)
}

/// The setting's default.
pub fn reset() -> FontSize {
    FontSize::default()
}
