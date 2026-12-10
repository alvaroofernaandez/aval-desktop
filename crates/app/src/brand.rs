//! The 19 agent and tool marks of the Brand board: Simple Icons 16.40.0 paths,
//! plus OpenAI, ACP and Windows from their owners' files.
// board-colours: Brand

use std::borrow::Cow;

use gpui::{AssetSource, Rgba, SharedString, Styled, Svg, px, rgb, svg};

use crate::theme::colors::{DARK, LIGHT, contrast};

/// Ink on the Brand board: what a mark without a kept colour is drawn in.
pub const INK_DARK: Rgba = Rgba {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
pub const INK_LIGHT: Rgba = Rgba {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

/// A brand colour must reach this contrast on `panel` to be kept.
const MIN_CONTRAST: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brand {
    Anthropic,
    Claude,
    OpenAi,
    Gemini,
    OpenCode,
    Acp,
    Mcp,
    GitHub,
    Git,
    Npm,
    Homebrew,
    Mermaid,
    Rust,
    MacOs,
    Windows,
    Linux,
    Zed,
    JetBrains,
    Alacritty,
}

/// `Tone::Mono` draws the mark in the surrounding text colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Brand,
    Mono,
}

struct Mark {
    id: &'static str,
    label: &'static str,
    /// Width over height.
    aspect: f32,
    dark: Option<u32>,
    light: Option<u32>,
    svg: &'static [u8],
}

/// In `Brand` order.
const MARKS: [Mark; 19] = [
    Mark {
        id: "anthropic",
        label: "Anthropic",
        aspect: 1.0,
        dark: None,
        light: Some(0x191919),
        svg: include_bytes!("../assets/brands/anthropic.svg"),
    },
    Mark {
        id: "claude",
        label: "Claude",
        aspect: 1.0,
        dark: Some(0xd97757),
        light: Some(0xd97757),
        svg: include_bytes!("../assets/brands/claude.svg"),
    },
    Mark {
        id: "openai",
        label: "OpenAI",
        aspect: 1.0,
        dark: None,
        light: Some(0x000000),
        svg: include_bytes!("../assets/brands/openai.svg"),
    },
    Mark {
        id: "gemini",
        label: "Google Gemini",
        aspect: 1.0,
        dark: Some(0x8e75b2),
        light: Some(0x8e75b2),
        svg: include_bytes!("../assets/brands/gemini.svg"),
    },
    Mark {
        id: "opencode",
        label: "OpenCode",
        aspect: 1.0,
        dark: None,
        light: Some(0x000000),
        svg: include_bytes!("../assets/brands/opencode.svg"),
    },
    Mark {
        id: "acp",
        label: "Agent Client Protocol",
        aspect: 2.623,
        dark: None,
        light: Some(0x000000),
        svg: include_bytes!("../assets/brands/acp.svg"),
    },
    Mark {
        id: "mcp",
        label: "Model Context Protocol",
        aspect: 1.0,
        dark: None,
        light: Some(0x000000),
        svg: include_bytes!("../assets/brands/mcp.svg"),
    },
    Mark {
        id: "github",
        label: "GitHub",
        aspect: 1.0,
        dark: None,
        light: Some(0x181717),
        svg: include_bytes!("../assets/brands/github.svg"),
    },
    Mark {
        id: "git",
        label: "Git",
        aspect: 1.0,
        dark: Some(0xf03c2e),
        light: Some(0xf03c2e),
        svg: include_bytes!("../assets/brands/git.svg"),
    },
    Mark {
        id: "npm",
        label: "npm",
        aspect: 1.0,
        dark: Some(0xcb3837),
        light: Some(0xcb3837),
        svg: include_bytes!("../assets/brands/npm.svg"),
    },
    Mark {
        id: "homebrew",
        label: "Homebrew",
        aspect: 1.0,
        dark: Some(0xfbb040),
        light: None,
        svg: include_bytes!("../assets/brands/homebrew.svg"),
    },
    Mark {
        id: "mermaid",
        label: "Mermaid",
        aspect: 1.0,
        dark: Some(0xff3670),
        light: Some(0xff3670),
        svg: include_bytes!("../assets/brands/mermaid.svg"),
    },
    Mark {
        id: "rust",
        label: "Rust",
        aspect: 1.0,
        dark: None,
        light: Some(0x000000),
        svg: include_bytes!("../assets/brands/rust.svg"),
    },
    Mark {
        id: "macos",
        label: "macOS",
        aspect: 4.255,
        dark: None,
        light: Some(0x000000),
        svg: include_bytes!("../assets/brands/macos.svg"),
    },
    Mark {
        id: "windows",
        label: "Windows",
        aspect: 1.0,
        dark: Some(0x0078d4),
        light: Some(0x0078d4),
        svg: include_bytes!("../assets/brands/windows.svg"),
    },
    Mark {
        id: "linux",
        label: "Linux",
        aspect: 1.0,
        dark: Some(0xfcc624),
        light: None,
        svg: include_bytes!("../assets/brands/linux.svg"),
    },
    Mark {
        id: "zed",
        label: "Zed",
        aspect: 1.0,
        dark: None,
        light: Some(0x084ccf),
        svg: include_bytes!("../assets/brands/zed.svg"),
    },
    Mark {
        id: "jetbrains",
        label: "JetBrains",
        aspect: 1.0,
        dark: None,
        light: Some(0x000000),
        svg: include_bytes!("../assets/brands/jetbrains.svg"),
    },
    Mark {
        id: "alacritty",
        label: "Alacritty",
        aspect: 1.0,
        dark: Some(0xf46d01),
        light: None,
        svg: include_bytes!("../assets/brands/alacritty.svg"),
    },
];

impl Brand {
    pub const ALL: [Brand; 19] = [
        Brand::Anthropic,
        Brand::Claude,
        Brand::OpenAi,
        Brand::Gemini,
        Brand::OpenCode,
        Brand::Acp,
        Brand::Mcp,
        Brand::GitHub,
        Brand::Git,
        Brand::Npm,
        Brand::Homebrew,
        Brand::Mermaid,
        Brand::Rust,
        Brand::MacOs,
        Brand::Windows,
        Brand::Linux,
        Brand::Zed,
        Brand::JetBrains,
        Brand::Alacritty,
    ];

    fn mark(self) -> &'static Mark {
        &MARKS[self as usize]
    }

    pub fn id(self) -> &'static str {
        self.mark().id
    }

    /// The accessible name.
    pub fn label(self) -> &'static str {
        self.mark().label
    }

    pub fn aspect(self) -> f32 {
        self.mark().aspect
    }

    /// The asset path `Assets` serves the mark at.
    pub fn path(self) -> SharedString {
        format!("brands/{}.svg", self.id()).into()
    }

    /// The `brand` tone colour on the dark or light theme.
    pub fn colour(self, light: bool) -> Rgba {
        let m = self.mark();
        if light {
            fill(m.light.map(rgb), LIGHT.panel, INK_LIGHT)
        } else {
            fill(m.dark.map(rgb), DARK.panel, INK_DARK)
        }
    }
}

/// `colour` when it reaches 3:1 on `panel`, else `ink`.
pub fn fill(colour: Option<Rgba>, panel: Rgba, ink: Rgba) -> Rgba {
    colour
        .filter(|c| contrast(*c, panel) >= MIN_CONTRAST)
        .unwrap_or(ink)
}

/// Serves the embedded brand marks to GPUI's `svg()`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(Brand::ALL
            .iter()
            .find(|b| b.path() == path)
            .map(|b| Cow::Borrowed(b.mark().svg)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Brand::ALL
            .iter()
            .map(|b| b.path())
            .filter(|p| p.starts_with(path))
            .collect())
    }
}

/// The mark `size` px high; `Tone::Mono` keeps the parent's text colour.
pub fn mark(brand: Brand, tone: Tone, light: bool, size: f32) -> Svg {
    let width = (size * brand.aspect() * 10.0).round() / 10.0;
    let svg = svg()
        .path(brand.path())
        .w(px(width))
        .h(px(size))
        .flex_none();
    match tone {
        Tone::Brand => svg.text_color(brand.colour(light)),
        Tone::Mono => svg,
    }
}
