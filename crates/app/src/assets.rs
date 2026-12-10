//! The embedded SVGs that GPUI's `svg()` loads by path.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString, Styled, Svg, px, svg};

use crate::brand::Brand;

/// Lucide icons from the Settings board, drawn in the element's text colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Gear,
    Search,
    X,
    Sun,
    Keyboard,
    Languages,
    Sparkle,
    Bell,
    GlassWater,
    Plug,
    Check,
}

/// In `Icon` order: file name and bytes.
const ICONS: [(&str, &[u8]); 11] = [
    ("gear", include_bytes!("../assets/ui/gear.svg")),
    ("search", include_bytes!("../assets/ui/search.svg")),
    ("x", include_bytes!("../assets/ui/x.svg")),
    ("sun", include_bytes!("../assets/ui/sun.svg")),
    ("keyboard", include_bytes!("../assets/ui/keyboard.svg")),
    ("languages", include_bytes!("../assets/ui/languages.svg")),
    ("sparkle", include_bytes!("../assets/ui/sparkle.svg")),
    ("bell", include_bytes!("../assets/ui/bell.svg")),
    (
        "glass-water",
        include_bytes!("../assets/ui/glass-water.svg"),
    ),
    ("plug", include_bytes!("../assets/ui/plug.svg")),
    ("check", include_bytes!("../assets/ui/check.svg")),
];

impl Icon {
    pub const ALL: [Icon; 11] = [
        Icon::Gear,
        Icon::Search,
        Icon::X,
        Icon::Sun,
        Icon::Keyboard,
        Icon::Languages,
        Icon::Sparkle,
        Icon::Bell,
        Icon::GlassWater,
        Icon::Plug,
        Icon::Check,
    ];

    pub fn path(self) -> SharedString {
        format!("ui/{}.svg", ICONS[self as usize].0).into()
    }

    /// The icon `size` px square; colour it with `text_color`.
    pub fn view(self, size: f32) -> Svg {
        svg().path(self.path()).size(px(size)).flex_none()
    }
}

/// Serves `brands/<id>.svg` and `ui/<name>.svg`.
pub struct Assets;

impl Assets {
    fn all() -> impl Iterator<Item = (SharedString, &'static [u8])> {
        let icons = Icon::ALL
            .into_iter()
            .map(|i| (i.path(), ICONS[i as usize].1));
        let brands = Brand::ALL.into_iter().map(|b| (b.path(), b.svg()));
        icons.chain(brands)
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(Self::all()
            .find(|(p, _)| p == path)
            .map(|(_, bytes)| Cow::Borrowed(bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Self::all()
            .map(|(p, _)| p)
            .filter(|p| p.starts_with(path))
            .collect())
    }
}
