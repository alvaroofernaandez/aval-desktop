//! The embedded SVGs that GPUI's `svg()` loads by path.

use std::borrow::Cow;

use gpui::{
    App, AssetSource, IntoElement, RenderOnce, SharedString, StyleRefinement, Styled, Svg,
    TimedTransformation, Window, px, svg,
};

use crate::brand::Brand;

/// Lucide icons from the boards, drawn in the element's text colour.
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
    SquareTerminal,
    Bot,
    FilePlus,
    Plus,
    Columns2,
    Command,
    PanelRight,
    ChevronDown,
    ChevronRight,
    Presentation,
    ShieldCheck,
    TriangleAlert,
    Trash2,
    CircleArrowUp,
    RotateCcw,
    ChevronUp,
    MessageSquare,
    Send,
    FileText,
    Lock,
    Undo2,
    Gauge,
    Clock,
    Info,
    ArrowRight,
    LoaderCircle,
    CircleX,
    ExternalLink,
    Power,
    ArrowUp,
    Pencil,
    History,
    KeyRound,
    Box,
    ArchiveRestore,
    GitBranch,
    File,
    Shield,
    Orbit,
    FileDiff,
    ListChecks,
    Shrink,
    ChevronLeft,
}

/// In `Icon` order: file name and bytes.
const ICONS: [(&str, &[u8]); 54] = [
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
    (
        "square-terminal",
        include_bytes!("../assets/ui/square-terminal.svg"),
    ),
    ("bot", include_bytes!("../assets/ui/bot.svg")),
    ("file-plus", include_bytes!("../assets/ui/file-plus.svg")),
    ("plus", include_bytes!("../assets/ui/plus.svg")),
    ("columns-2", include_bytes!("../assets/ui/columns-2.svg")),
    ("command", include_bytes!("../assets/ui/command.svg")),
    (
        "panel-right",
        include_bytes!("../assets/ui/panel-right.svg"),
    ),
    (
        "chevron-down",
        include_bytes!("../assets/ui/chevron-down.svg"),
    ),
    (
        "chevron-right",
        include_bytes!("../assets/ui/chevron-right.svg"),
    ),
    (
        "presentation",
        include_bytes!("../assets/ui/presentation.svg"),
    ),
    (
        "shield-check",
        include_bytes!("../assets/ui/shield-check.svg"),
    ),
    (
        "triangle-alert",
        include_bytes!("../assets/ui/triangle-alert.svg"),
    ),
    ("trash-2", include_bytes!("../assets/ui/trash-2.svg")),
    (
        "circle-arrow-up",
        include_bytes!("../assets/ui/circle-arrow-up.svg"),
    ),
    ("rotate-ccw", include_bytes!("../assets/ui/rotate-ccw.svg")),
    ("chevron-up", include_bytes!("../assets/ui/chevron-up.svg")),
    (
        "message-square",
        include_bytes!("../assets/ui/message-square.svg"),
    ),
    ("send", include_bytes!("../assets/ui/send.svg")),
    ("file-text", include_bytes!("../assets/ui/file-text.svg")),
    ("lock", include_bytes!("../assets/ui/lock.svg")),
    ("undo-2", include_bytes!("../assets/ui/undo-2.svg")),
    ("gauge", include_bytes!("../assets/ui/gauge.svg")),
    ("clock", include_bytes!("../assets/ui/clock.svg")),
    ("info", include_bytes!("../assets/ui/info.svg")),
    (
        "arrow-right",
        include_bytes!("../assets/ui/arrow-right.svg"),
    ),
    (
        "loader-circle",
        include_bytes!("../assets/ui/loader-circle.svg"),
    ),
    ("circle-x", include_bytes!("../assets/ui/circle-x.svg")),
    (
        "external-link",
        include_bytes!("../assets/ui/external-link.svg"),
    ),
    ("power", include_bytes!("../assets/ui/power.svg")),
    ("arrow-up", include_bytes!("../assets/ui/arrow-up.svg")),
    ("pencil", include_bytes!("../assets/ui/pencil.svg")),
    ("history", include_bytes!("../assets/ui/history.svg")),
    ("key-round", include_bytes!("../assets/ui/key-round.svg")),
    ("box", include_bytes!("../assets/ui/box.svg")),
    (
        "archive-restore",
        include_bytes!("../assets/ui/archive-restore.svg"),
    ),
    ("git-branch", include_bytes!("../assets/ui/git-branch.svg")),
    ("file", include_bytes!("../assets/ui/file.svg")),
    ("shield", include_bytes!("../assets/ui/shield.svg")),
    ("orbit", include_bytes!("../assets/ui/orbit.svg")),
    ("file-diff", include_bytes!("../assets/ui/file-diff.svg")),
    (
        "list-checks",
        include_bytes!("../assets/ui/list-checks.svg"),
    ),
    ("shrink", include_bytes!("../assets/ui/shrink.svg")),
    (
        "chevron-left",
        include_bytes!("../assets/ui/chevron-left.svg"),
    ),
];

impl Icon {
    pub const ALL: [Icon; 54] = [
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
        Icon::SquareTerminal,
        Icon::Bot,
        Icon::FilePlus,
        Icon::Plus,
        Icon::Columns2,
        Icon::Command,
        Icon::PanelRight,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Presentation,
        Icon::ShieldCheck,
        Icon::TriangleAlert,
        Icon::Trash2,
        Icon::CircleArrowUp,
        Icon::RotateCcw,
        Icon::ChevronUp,
        Icon::MessageSquare,
        Icon::Send,
        Icon::FileText,
        Icon::Lock,
        Icon::Undo2,
        Icon::Gauge,
        Icon::Clock,
        Icon::Info,
        Icon::ArrowRight,
        Icon::LoaderCircle,
        Icon::CircleX,
        Icon::ExternalLink,
        Icon::Power,
        Icon::ArrowUp,
        Icon::Pencil,
        Icon::History,
        Icon::KeyRound,
        Icon::Box,
        Icon::ArchiveRestore,
        Icon::GitBranch,
        Icon::File,
        Icon::Shield,
        Icon::Orbit,
        Icon::FileDiff,
        Icon::ListChecks,
        Icon::Shrink,
        Icon::ChevronLeft,
    ];

    pub fn path(self) -> SharedString {
        format!("ui/{}.svg", ICONS[self as usize].0).into()
    }

    /// The icon `size` px square, in the text colour of its parent unless
    /// `text_color` sets another.
    pub fn view(self, size: f32) -> IconView {
        IconView(svg().path(self.path()).size(px(size)).flex_none())
    }
}

/// GPUI draws no SVG without a colour of its own, so this one inherits it.
#[derive(IntoElement)]
pub struct IconView(Svg);

impl IconView {
    pub fn with_timed_transformation(self, turn: TimedTransformation) -> Self {
        IconView(self.0.with_timed_transformation(turn))
    }
}

impl Styled for IconView {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl RenderOnce for IconView {
    fn render(mut self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let inherited = window.text_style().color;
        self.0.style().text.color.get_or_insert(inherited);
        self.0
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
