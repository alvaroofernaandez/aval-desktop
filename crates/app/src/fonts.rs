//! The bundled fonts: Inter for the interface, JetBrains Mono for terminals.

use std::borrow::Cow;

use gpui::App;

/// Each file name with its bytes, embedded in the binary.
pub const FILES: [(&str, &[u8]); 6] = [
    (
        "Inter-Regular.ttf",
        include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    ),
    (
        "Inter-Medium.ttf",
        include_bytes!("../assets/fonts/Inter-Medium.ttf"),
    ),
    (
        "Inter-SemiBold.ttf",
        include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    ),
    (
        "Inter-Bold.ttf",
        include_bytes!("../assets/fonts/Inter-Bold.ttf"),
    ),
    (
        "JetBrainsMono-Regular.ttf",
        include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    ),
    (
        "JetBrainsMono-Medium.ttf",
        include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
    ),
];

/// Registers the bundled fonts with the text system.
pub fn load(cx: &App) -> gpui::Result<()> {
    cx.text_system().add_fonts(
        FILES
            .iter()
            .map(|(_, bytes)| Cow::Borrowed(*bytes))
            .collect(),
    )
}
