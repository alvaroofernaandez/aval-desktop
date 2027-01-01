//! Visual check: `cargo test -p aval-desktop --test visual [-- <filter>]`.
//! A runner of its own, because GPUI's Mac platform needs the main thread.

mod support {
    pub mod agents;
    #[cfg(target_os = "macos")]
    pub mod conversation;
    #[cfg(target_os = "macos")]
    pub mod decisions;
    #[cfg(target_os = "macos")]
    pub mod dialogs;
    #[cfg(target_os = "macos")]
    pub mod frame;
    #[cfg(target_os = "macos")]
    pub mod history;
    #[cfg(target_os = "macos")]
    pub mod hub;
    #[cfg(target_os = "macos")]
    pub mod inbox;
    #[cfg(target_os = "macos")]
    pub mod onboarding;
    #[cfg(target_os = "macos")]
    pub mod review;
    pub mod scenes;
    pub mod sidebar;
    #[cfg(target_os = "macos")]
    pub mod titlebar;
    pub mod toasts;
    pub mod visual;
}

use std::panic::{AssertUnwindSafe, catch_unwind};

#[cfg(target_os = "macos")]
use aval_desktop::brand::Brand;
#[cfg(target_os = "macos")]
use aval_desktop::theme::colors::{Colors, DARK, LIGHT};
#[cfg(target_os = "macos")]
use aval_desktop::theme::led::{LedSize, LedState};
use image::{Rgba, RgbaImage};
use support::visual::{
    AGENTS_DIFF_RATIO, MAX_DIFF_RATIO, Outcome, Region, SIDEBAR_DIFF_RATIO, WORDMARK_DIFF_RATIO,
    assert_matches_board, assert_matches_board_in, assert_matches_board_within, check, compare,
    compare_masked,
};

/// Calibrated on the Palette board (2026-12-10): the compared parts differ on 2.61% and 3.50%,
/// all text edges (the parts sit on the board to the pixel); see docs/build.md, Visual check.
const PALETTE_DIFF_RATIO: f64 = 0.04;
/// Calibrated on the Leader board (2026-12-10): the island is mostly 12 px text and key caps;
/// root differs on 4.19%, agents on 3.05%, aligned to the pixel.
const LEADER_DIFF_RATIO: f64 = 0.05;

/// Calibrated on the TitleBar board (2026-12-10): Chrome and Metal place text up to 3 px apart
/// by the end of the bar and the worst scene differs on 5.91%; see docs/build.md, Visual check.
const TITLEBAR_DIFF_RATIO: f64 = 0.07;
/// Calibrated on the Workspace and CoreStates boards (2026-12-10): a pane edge strip differs on
/// 0.41-0.52% (corner antialiasing), the banner card on 0.68-2.40% (text); see docs/build.md.
const FRAME_EDGE_RATIO: f64 = 0.01;
const BANNER_DIFF_RATIO: f64 = 0.03;
/// Calibrated on the DecisionQueue board (2026-12-10): the card differs on 8.87% dark and 8.96% light, all text edges; see docs/build.md.
const CARD_DIFF_RATIO: f64 = 0.09;
/// Local 3.26% dark and 2.85% light; CI runners gave 2.85-3.92% and once 4.59% light for the same code, all text edges; see docs/build.md.
const QUEUE_DIFF_RATIO: f64 = 0.06;
/// Calibrated on the Inbox board (2026-12-10): the menu differs on 5.83%, all text edges; see docs/build.md.
const INBOX_DIFF_RATIO: f64 = 0.07;
/// Calibrated on the Toasts board (2026-12-13): the toasts differ on 7.05%, all text edges; see docs/build.md.
const TOASTS_DIFF_RATIO: f64 = 0.085;
/// Calibrated on the Review board (2026-12-10): the panels differ on 4.15% dark and 4.50% light (text edges, the unmasked send area); see docs/build.md.
const REVIEW_DIFF_RATIO: f64 = 0.06;
/// Gaps the aside has not closed: the board's three file groups (core has no staged split).
#[cfg(target_os = "macos")]
const REVIEW_MASKS: [(u32, u32, u32, u32); 2] = [(682, 36, 320, 570), (96, 528, 566, 32)];
/// Calibrated on the Transcript edit card (2026-12-18): 5.03%, all text edges (the board colours the
/// syntax, the app draws plain text); an 8 px shift differs on 9.71%; see docs/build.md.
/// Calibrated on the Transcript answers (2026-12-18): "llegando" 2.93% and "terminada" 4.56%, text
/// edges and the board's syntax colours; an 8 px shift differs on 7.40%; see docs/build.md.
const ANSWER_DIFF_RATIO: f64 = 0.055;
const TRANSCRIPT_DIFF_RATIO: f64 = 0.065;
/// Composer board (2026-12-18), measured + 1.5 points: 5.32%, 5.26%, 8.38% and 2.83%; see docs/build.md.
const COMPOSER_IDLE: f64 = 0.069;
const COMPOSER_TYPING: f64 = 0.068;
const COMPOSER_RUNNING: f64 = 0.099;
const COMPOSER_PERMISSION: f64 = 0.043;
/// Slash, mention, model and offline (2026-12-19), measured + 1.5 points: 2.18%, 2.54%, 5.27% and 8.34%.
const COMPOSER_SLASH: f64 = 0.037;
const COMPOSER_MENTION: f64 = 0.041;
const COMPOSER_MODEL: f64 = 0.068;
const COMPOSER_OFFLINE: f64 = 0.099;
/// Light variants (2026-12-19), measured + 1.5 points: 5.08, 5.13, 6.95, 2.94, 0.64, 1.36, 5.06 and 8.10%.
const COMPOSER_IDLE_LIGHT: f64 = 0.066;
const COMPOSER_TYPING_LIGHT: f64 = 0.067;
const COMPOSER_RUNNING_LIGHT: f64 = 0.085;
const COMPOSER_PERMISSION_LIGHT: f64 = 0.045;
const COMPOSER_SLASH_LIGHT: f64 = 0.022;
const COMPOSER_MENTION_LIGHT: f64 = 0.029;
const COMPOSER_MODEL_LIGHT: f64 = 0.066;
const COMPOSER_OFFLINE_LIGHT: f64 = 0.096;
/// The open menus on the ComposerStates sheet (2027-01-01), measured + 1.5 points: 4.70, 4.95, 0.56 and 0.75%.
const COMPOSER_MENU_SLASH: f64 = 0.062;
const COMPOSER_MENU_SLASH_LIGHT: f64 = 0.065;
const COMPOSER_MENU_MENTION: f64 = 0.021;
const COMPOSER_MENU_MENTION_LIGHT: f64 = 0.023;
/// Detener and its ring alone (2027-01-01), the higher measure (2.01 and 2.16%) + 1.5 points;
/// without the ring it gives 5.48 and 5.25%.
const COMPOSER_STOP: f64 = 0.036;
/// The chip row of the SessionChips sheet (2027-01-01), the higher measure (6.20 and 5.77%)
/// + 1.5 points.
const SESSION_CHIPS: f64 = 0.077;
const PROCESSES_CARD: f64 = 0.038;
const CHANGES_CARD: f64 = 0.043;
const CONTEXT_CARD: f64 = 0.032;
/// A helper's panel (2027-01-02), the higher measure (4.72 and 3.92%) + 1.5 points.
const HELPER_ACTIVITY: f64 = 0.062;
/// History board (2027-01-01), measured + 1.5 points; the search ones stay under the 5.64% its
/// second line gave when the matched words broke it into several; see docs/build.md.
const HISTORY_LIST: f64 = 0.088;
const HISTORY_SEARCH: f64 = 0.055;
const HISTORY_RENAME: f64 = 0.089;
const HISTORY_DELETE: f64 = 0.079;
const HISTORY_EMPTY: f64 = 0.03;
const HISTORY_LIST_LIGHT: f64 = 0.090;
const HISTORY_SEARCH_LIGHT: f64 = 0.055;
const HISTORY_RENAME_LIGHT: f64 = 0.091;
const HISTORY_DELETE_LIGHT: f64 = 0.087;
const HISTORY_EMPTY_LIGHT: f64 = 0.03;
const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const INK: Rgba<u8> = Rgba([26, 26, 26, 255]);

/// A white image with solid `INK` blocks (x, y, width, height).
fn blocks(width: u32, height: u32, rects: &[(u32, u32, u32, u32)]) -> RgbaImage {
    let mut image = RgbaImage::from_pixel(width, height, WHITE);
    for &(x, y, w, h) in rects {
        for py in y..y + h {
            for px in x..x + w {
                image.put_pixel(px, py, INK);
            }
        }
    }
    image
}

/// `count` pixels of a 100x100 white image set to `INK`, row by row.
fn with_differing(count: u32) -> RgbaImage {
    let mut image = RgbaImage::from_pixel(100, 100, WHITE);
    for i in 0..count {
        image.put_pixel(i % 100, i / 100, INK);
    }
    image
}

fn equal_images_pass() -> Outcome {
    let a = blocks(200, 100, &[(20, 20, 40, 40)]);
    let diff = compare(&a, &a.clone()).unwrap();
    assert_eq!(diff.differing, 0);
    assert_eq!(diff.total, 20_000);
    assert!(diff.passes());
    Outcome::Pass
}

fn block_shifted_8px_fails() -> Outcome {
    let reference = blocks(200, 100, &[(20, 20, 40, 40)]);
    let shifted = blocks(200, 100, &[(28, 20, 40, 40)]);
    let diff = compare(&reference, &shifted).unwrap();
    assert_eq!(diff.differing, 2 * 8 * 40);
    assert!(!diff.passes(), "3.2% of pixels differ");
    Outcome::Pass
}

fn ratio_limit_is_1_5_percent() -> Outcome {
    let white = with_differing(0);
    assert!(compare(&white, &with_differing(150)).unwrap().passes());
    assert!(!compare(&white, &with_differing(151)).unwrap().passes());
    Outcome::Pass
}

fn mask_ignores_its_rectangles() -> Outcome {
    let reference = blocks(200, 100, &[]);
    let drawn = blocks(200, 100, &[(20, 20, 10, 10), (150, 60, 10, 10)]);
    let masks = [(18, 18, 14, 14), (148, 58, 14, 14)];
    let diff = compare_masked(&reference, &drawn, &masks).unwrap();
    assert_eq!(diff.differing, 0, "the blocks are inside the masks");
    assert_eq!(
        diff.total,
        20_000 - 2 * 14 * 14,
        "masked pixels leave the total"
    );
    // A difference outside every mask still counts.
    let outside = blocks(200, 100, &[(20, 20, 10, 10), (100, 0, 10, 10)]);
    assert_eq!(
        compare_masked(&reference, &outside, &masks)
            .unwrap()
            .differing,
        100
    );
    Outcome::Pass
}

fn channel_tolerance_is_24() -> Outcome {
    let base = RgbaImage::from_pixel(4, 4, Rgba([100, 100, 100, 255]));
    let within = RgbaImage::from_pixel(4, 4, Rgba([100, 124, 100, 255]));
    let beyond = RgbaImage::from_pixel(4, 4, Rgba([100, 100, 125, 255]));
    assert_eq!(compare(&base, &within).unwrap().differing, 0);
    assert_eq!(compare(&base, &beyond).unwrap().differing, 16);
    Outcome::Pass
}

fn size_mismatch_fails() -> Outcome {
    let err = compare(&blocks(200, 100, &[]), &blocks(201, 100, &[]))
        .err()
        .unwrap();
    assert!(err.contains("200x100") && err.contains("201x100"), "{err}");
    Outcome::Pass
}

fn crop_compares_only_its_rectangle() -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let refs = dir.path().join("refs");
    std::fs::create_dir_all(refs.join("Board")).unwrap();
    blocks(200, 100, &[(150, 0, 50, 100)])
        .save(refs.join("Board/view.png"))
        .unwrap();
    let actual = blocks(200, 100, &[]);
    let out = dir.path().join("out");
    assert_eq!(
        check(
            &refs,
            &out,
            "Board",
            "view",
            &actual,
            Some((0, 0, 100, 100)),
            MAX_DIFF_RATIO
        ),
        Ok(Outcome::Pass)
    );
    assert!(check(&refs, &out, "Board", "view", &actual, None, MAX_DIFF_RATIO).is_err());
    Outcome::Pass
}

fn missing_reference_skips_with_shoot_command() -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let outcome = check(
        dir.path(),
        dir.path(),
        "Workspace",
        "dark-default",
        &blocks(4, 4, &[]),
        None,
        MAX_DIFF_RATIO,
    );
    match outcome {
        Ok(Outcome::Skip(message)) => assert!(
            message.contains("node design/tools/shoot.mjs Workspace"),
            "{message}"
        ),
        other => panic!("expected a skip, got {other:?}"),
    }
    Outcome::Pass
}

fn failure_writes_diff_and_app_images() -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let refs = dir.path().join("refs");
    std::fs::create_dir_all(refs.join("Board")).unwrap();
    blocks(200, 100, &[(20, 20, 40, 40)])
        .save(refs.join("Board/view.png"))
        .unwrap();
    let out = dir.path().join("out");
    let err = check(
        &refs,
        &out,
        "Board",
        "view",
        &blocks(200, 100, &[(28, 20, 40, 40)]),
        None,
        MAX_DIFF_RATIO,
    )
    .err()
    .unwrap();
    let diff = out.join("Board/view.diff.png");
    let app = out.join("Board/view.app.png");
    assert!(diff.is_file() && app.is_file(), "{err}");
    assert!(err.contains(&diff.display().to_string()), "{err}");
    Outcome::Pass
}

fn assert_matches_board_skips_without_reference() -> Outcome {
    match assert_matches_board("NoSuchBoard", "dark-default", &blocks(4, 4, &[]), None) {
        Outcome::Skip(message) => assert!(
            message.contains("design/out/NoSuchBoard/dark-default.png")
                && message.contains("node design/tools/shoot.mjs NoSuchBoard"),
            "{message}"
        ),
        Outcome::Pass => panic!("expected a skip"),
    }
    Outcome::Pass
}

/// A GPUI view drawn with the real Metal renderer, captured off-screen.
#[cfg(target_os = "macos")]
mod capture {
    use super::support::dialogs::{anatomy, anatomy_request};
    use super::support::review::BoardCore;
    use aval_desktop::assets::Assets;
    use aval_desktop::brand::{Brand, Tone, mark};
    use aval_desktop::features::agents::panel::PanelView;
    use aval_desktop::features::decisions::queue::QueueView;
    use aval_desktop::features::dialogs::view::DialogView;
    use aval_desktop::features::inbox::menu::MenuPanel;
    use aval_desktop::features::keys::island::island_of;
    use aval_desktop::features::keys::palette::PaletteView;
    use aval_desktop::features::keys::state::Keys;
    use aval_desktop::features::review::view::ReviewView;
    use aval_desktop::features::settings::dialog::SettingsDialog;
    use aval_desktop::features::settings::sections::Section;
    use aval_desktop::features::settings::store::Store;
    use aval_desktop::features::workspace::sidebar::{SidebarModel, SidebarView};
    use aval_desktop::theme::colors::{Colors, DARK, LIGHT};
    use aval_desktop::theme::led::{LedSize, LedState, led};
    use aval_desktop::theme::motion::MOTION;
    use aval_desktop_core::conversation::chips::{Chip, Level};
    use aval_desktop_core::keys::{Context as KeysContext, Leader, LeaderKey};
    use aval_desktop_core::settings::{Settings, Theme};
    use gpui::{
        Context, Entity, Focusable, VisualTestAppContext, Window, WindowHandle, div, prelude::*,
        px, rgb, size,
    };
    use image::RgbaImage;
    use std::path::Path;

    pub type Rect = (u32, u32, u32, u32);

    struct Blocks(Vec<Rect>);

    impl Render for Blocks {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(rgb(0xffffff))
                .children(self.0.iter().map(|&(x, y, w, h)| {
                    div()
                        .absolute()
                        .left(px(x as f32))
                        .top(px(y as f32))
                        .w(px(w as f32))
                        .h(px(h as f32))
                        .bg(rgb(0x1a1a1a))
                }))
        }
    }

    pub fn shoot(width: u32, height: u32, rects: &[Rect]) -> RgbaImage {
        shoot_view(width, height, Blocks(rects.to_vec()))
    }

    /// Renders `view` in an off-screen window of `width` x `height` px and captures it.
    pub fn shoot_view<V: Render>(width: u32, height: u32, view: V) -> RgbaImage {
        let (mut cx, window) = open(width, height, view);
        cx.capture_screenshot(window.into()).unwrap()
    }

    /// [`shoot_view`] with the pointer at `at`.
    pub fn shoot_hovered<V: Render>(width: u32, height: u32, at: (f32, f32), view: V) -> RgbaImage {
        let (mut cx, window) = open(width, height, view);
        let at = gpui::point(px(at.0), px(at.1));
        cx.simulate_mouse_move(window.into(), at, None, Default::default());
        cx.run_until_parked();
        cx.capture_screenshot(window.into()).unwrap()
    }

    /// A `width` x `height` view shot in tiles of at most 960 x 360 and
    /// stitched: the macOS CI runner clips a window past 1024 x ~645 px.
    pub fn shoot_tiled<V: Render>(width: u32, height: u32, make_view: impl Fn() -> V) -> RgbaImage {
        shoot_tiled_with(width, height, make_view, |_| {})
    }

    /// [`shoot_tiled`] after `prepare` has set up each tile's app.
    pub fn shoot_tiled_with<V: Render>(
        width: u32,
        height: u32,
        make_view: impl Fn() -> V,
        prepare: impl Fn(&mut VisualTestAppContext),
    ) -> RgbaImage {
        let mut image = RgbaImage::new(width, height);
        for top in (0..height).step_by(360) {
            for left in (0..width).step_by(960) {
                let (w, h) = (960.min(width - left), 360.min(height - top));
                let view = Shifted {
                    view: Some(make_view()),
                    entity: None,
                    at: (left as f32, top as f32),
                    size: (width as f32, height as f32),
                };
                let (mut cx, window) = open_with(w, h, view, &prepare);
                let tile = cx.capture_screenshot(window.into()).unwrap();
                assert_eq!(tile.dimensions(), (w, h), "the screen clipped the tile");
                image::imageops::replace(&mut image, &tile, i64::from(left), i64::from(top));
            }
        }
        image
    }

    /// `view` laid out at `size`, drawn from `at`: a tile shows part of it.
    struct Shifted<V: 'static> {
        view: Option<V>,
        entity: Option<Entity<V>>,
        at: (f32, f32),
        size: (f32, f32),
    }

    impl<V: Render> Render for Shifted<V> {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let view = &mut self.view;
            let entity = self
                .entity
                .get_or_insert_with(|| {
                    let view = view.take().unwrap();
                    cx.new(|_| view)
                })
                .clone();
            div()
                .flex_none()
                .ml(px(-self.at.0))
                .mt(px(-self.at.1))
                .w(px(self.size.0))
                .h(px(self.size.1))
                .child(entity)
        }
    }

    /// `view` laid out in an off-screen window of `width` x `height` px, fonts loaded.
    pub fn open<V: Render>(
        width: u32,
        height: u32,
        view: V,
    ) -> (VisualTestAppContext, WindowHandle<V>) {
        open_with(width, height, view, |_| {})
    }

    fn open_with<V: Render>(
        width: u32,
        height: u32,
        view: V,
        prepare: impl Fn(&mut VisualTestAppContext),
    ) -> (VisualTestAppContext, WindowHandle<V>) {
        let mut cx = VisualTestAppContext::with_asset_source(
            gpui_platform::current_platform(false),
            std::sync::Arc::new(Assets),
        );
        cx.update(|cx| aval_desktop::fonts::load(cx).unwrap());
        prepare(&mut cx);
        let window = cx
            .open_offscreen_window(size(px(width as f32), px(height as f32)), |_, cx| {
                cx.new(|_| view)
            })
            .unwrap();
        cx.run_until_parked();
        (cx, window)
    }

    /// `make_view` shot in tiles with motion pinned to reduced: an intro draws its last frame.
    pub fn shoot_still<V: Render>(width: u32, height: u32, make_view: impl Fn() -> V) -> RgbaImage {
        use aval_desktop::theme::motion::Prefs;
        use aval_desktop_core::settings::{Motion, ReduceMotion};
        let still = Motion {
            reduce: ReduceMotion::Always,
            ..Motion::default()
        };
        shoot_tiled_with(width, height, make_view, |cx| {
            cx.update(|cx| Prefs::apply(&still, cx));
        })
    }

    /// The Settings dialog over a store holding `settings`.
    pub struct SettingsScene {
        section: Section,
        store: Option<Store>,
        pub dialog: Option<Entity<SettingsDialog>>,
    }

    impl SettingsScene {
        /// The dialog over a store at `path` holding `settings`.
        pub fn new(section: Section, settings: Settings, path: &Path) -> Self {
            let mut store = Store::open(path).unwrap();
            store.save(settings).unwrap();
            SettingsScene {
                section,
                store: Some(store),
                dialog: None,
            }
        }
    }

    impl Render for SettingsScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (section, store) = (self.section, &mut self.store);
            self.dialog
                .get_or_insert_with(|| {
                    let store = store.take().unwrap();
                    cx.new(|cx| SettingsDialog::new(section, store, cx))
                })
                .clone()
        }
    }

    /// The actions behind the Palette board's seven rows, in the board's order.
    const BOARD_ROWS: [&str; 7] = [
        "pane.split_right",
        "pane.split_down",
        "pane.close",
        "pane.zoom",
        "agent.stop",
        "agent.next_waiting",
        "review.open",
    ];

    /// The Palette board's view: the palette over the registry, typed `panel`, on a black page.
    pub struct PaletteScene(pub Option<Entity<PaletteView>>);

    impl Render for PaletteScene {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let palette = self
                .0
                .get_or_insert_with(|| {
                    // The board's seven rows, all enabled (the real gates would grey some).
                    let mut entries = Keys::default().entries(&KeysContext {
                        agent_in_pane: true,
                        can_reopen: false,
                        model: false,
                    });
                    entries.retain(|e| BOARD_ROWS.contains(&e.id));
                    for entry in &mut entries {
                        entry.enabled = true;
                    }
                    let palette = cx.new(|cx| {
                        let mut view =
                            PaletteView::new(entries, Vec::new(), Vec::new(), Theme::Dark, cx);
                        view.state.query = "panel".into();
                        view
                    });
                    window.focus(&palette.read(cx).focus_handle(cx), cx);
                    palette
                })
                .clone();
            div().size_full().bg(rgb(0x000000)).child(palette)
        }
    }

    /// The Leader board's view: the island at the root or inside the `a` level, on a black page.
    pub struct LeaderScene(pub bool);

    impl Render for LeaderScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let ctx = KeysContext {
                agent_in_pane: true,
                can_reopen: false,
                model: false,
            };
            let mut leader = Leader::default();
            leader.open();
            if self.0 {
                leader.press(LeaderKey::Char('a'), &ctx);
            }
            // The board draws every cell enabled; the gates would grey the unbuilt ones.
            let mut cells = leader.cells(&ctx);
            for cell in &mut cells {
                cell.enabled = true;
            }
            let keys = Keys::default();
            let lead = keys
                .keymap
                .chord_of("leader.open")
                .map(|c| c.glyphs(keys.keymap.mac))
                .unwrap_or_default();
            div()
                .size_full()
                .bg(rgb(0x000000))
                .child(island_of(&leader, &cells, &lead, &DARK))
        }
    }

    /// The sidebar on the white page the board is shot on.
    pub struct SidebarScene {
        pub model: SidebarModel,
        pub theme: Theme,
    }

    impl Render for SidebarScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (model, theme) = (self.model.clone(), self.theme);
            let view = cx.new(|_| SidebarView { model, theme });
            div().size_full().bg(LIGHT.panel).child(view)
        }
    }

    /// The agents panel of the Agents board, on its own.
    pub struct AgentsScene {
        pub roster: aval_desktop_core::agents::Roster,
        pub theme: Theme,
        pub view: Option<Entity<PanelView>>,
    }

    impl Render for AgentsScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (roster, theme) = (self.roster.clone(), self.theme);
            let view = self.view.get_or_insert_with(|| {
                cx.new(|cx| PanelView {
                    roster,
                    theme,
                    now: super::support::agents::NOW,
                    names: Box::new(|id| id.to_string()),
                    sounds: Some(false),
                    current: None,
                    cursor: None,
                    focus: cx.focus_handle(),
                })
            });
            div().size_full().child(view.clone())
        }
    }

    /// The DecisionQueue board's open queue panel on its own.
    pub struct QueueScene(pub bool, pub Option<Entity<QueueView>>);

    impl Render for QueueScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = if self.0 { Theme::Light } else { Theme::Dark };
            self.1
                .get_or_insert_with(|| {
                    let items = super::support::decisions::queue_items();
                    cx.new(|cx| QueueView::new(items, 360, "⌘J".into(), theme, cx))
                })
                .clone()
        }
    }

    /// The Inbox board's open bell menu on its own.
    pub struct InboxScene(pub Option<Entity<MenuPanel>>);

    impl Render for InboxScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.0
                .get_or_insert_with(|| {
                    let view = super::support::inbox::board_menu();
                    cx.new(|cx| MenuPanel::new(view, Theme::Dark, cx))
                })
                .clone()
        }
    }

    /// The Transcript board's edit card, on the board's panel.
    pub struct EditCardScene;

    impl Render for EditCardScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let t = super::support::conversation::edit_card();
            div().size_full().bg(DARK.panel).child(
                aval_desktop::features::conversation::transcript::view(
                    &t,
                    0,
                    |_| None,
                    true,
                    &DARK,
                ),
            )
        }
    }

    /// A Transcript board answer, on the board's panel.
    pub struct AnswerScene(pub bool);

    impl Render for AnswerScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let t = match self.0 {
                true => super::support::conversation::finished_answer(),
                false => super::support::conversation::streaming_answer(),
            };
            div().size_full().bg(DARK.panel).child(
                aval_desktop::features::conversation::transcript::view(
                    &t,
                    0,
                    |_| None,
                    true,
                    &DARK,
                ),
            )
        }
    }

    /// The picker of a History board scene, over the scrim: the dialog is 680 x 560, 120 px down.
    pub struct HistoryScene(
        pub &'static str,
        pub bool,
        pub Option<Entity<aval_desktop::features::history::picker::PickerView>>,
    );

    impl Render for HistoryScene {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (scene, light) = (self.0, self.1);
            let view = self.2.get_or_insert_with(|| {
                let view = cx.new(|cx| super::support::history::board_picker(scene, light, cx));
                window.focus(&view.focus_handle(cx), cx);
                view
            });
            div().relative().size_full().child(view.clone())
        }
    }

    /// One scene of the Composer board: the box alone, 680 x 112.
    pub struct ComposerScene(pub &'static str, pub bool);

    impl Render for ComposerScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::composer::input::{Handlers, State, view};
            use aval_desktop_core::composer::Composer;
            let mut c = Composer::default();
            let typed = "Haz también que el tope se pueda cambiar en Ajustes";
            let colors: &'static Colors = if self.1 { &LIGHT } else { &DARK };
            let focused = matches!(
                self.0,
                "typing" | "running" | "slash" | "mention" | "offline"
            );
            match self.0 {
                "typing" => {
                    c.insert(typed);
                }
                "slash" => {
                    use aval_desktop_core::conversation::SlashCommand;
                    let cmd = |n: &str, d: &str| SlashCommand {
                        name: n.into(),
                        description: d.into(),
                    };
                    c.set_commands(vec![
                        cmd("review", "Revisa el diff"),
                        cmd("refactor", "Limpia"),
                    ]);
                    c.insert("/re");
                }
                "mention" => {
                    c.set_files(vec!["src/link.rs".into(), "docs/link.md".into()]);
                    c.insert("Revisa @link");
                }
                "model" => c.open_agents("claude"),
                "offline" => {
                    c.set_offline(true);
                    c.insert(typed);
                }
                "running" => {
                    for text in ["uno", "dos", "Añade también un poco de jitter"] {
                        c.insert(text);
                        if text != "Añade también un poco de jitter" {
                            c.enter();
                        }
                    }
                }
                _ => {}
            }
            let on = Handlers {
                send: Box::new(|_, _, _| {}),
                stop: Box::new(|_, _, _| {}),
                unqueue: Box::new(|_, _, _| {}),
                chips: aval_desktop::features::composer::chips::On {
                    context: Box::new(|_, _, _| {}),
                    agent: Box::new(|_, _, _| {}),
                    mode: Box::new(|_, _, _| {}),
                },
            };
            let state = State {
                running: c.running(),
                locked: self.0 == "permission",
                refused: false,
                caret: focused,
                reduce: true,
                menu: Default::default(),
                chips: aval_desktop::features::composer::chips::Chips {
                    agent: "Claude Code".into(),
                    agent_id: "claude".into(),
                    mode: Some("Preguntar antes".into()),
                    context: Some((38, aval_desktop_core::conversation::chips::Level::Normal)),
                    context_open: false,
                    cost: Some("0,42 $".into()),
                    light: self.1,
                },
            };
            // The board dims the box over its window colour, not the panel.
            div()
                .size_full()
                .bg(colors.win)
                .child(view(&c, state, colors, on))
        }
    }

    /// An open menu of the ComposerStates board, alone: "Comandos" or "Archivos".
    pub struct ComposerMenuScene(pub &'static str, pub bool);

    impl Render for ComposerMenuScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::composer::{mention_menu, slash_menu};
            let colors: &'static Colors = if self.1 { &LIGHT } else { &DARK };
            let scroll = Default::default();
            let menu = match self.0 {
                "slash" => {
                    let rows = [
                        ("review", "Revisar los cambios de esta conversación"),
                        (
                            "relay",
                            "Seguir en una conversación nueva. Se lleva un resumen.",
                        ),
                        ("rename", "Cambiar el nombre de esta conversación"),
                        ("resume", "Abrir una conversación anterior"),
                    ];
                    slash_menu::view(&rows, 0, &scroll, colors).into_any_element()
                }
                _ => {
                    let paths = [
                        "crates/protocol/src/link.rs",
                        "crates/app/src/core_link.rs",
                        "docs/adr/0008-process-boundary-core-memory-desktop.md",
                    ];
                    mention_menu::view(&paths, 0, &scroll, colors).into_any_element()
                }
            };
            div().size_full().bg(colors.win).child(menu)
        }
    }

    /// One chip of the SessionChips board, with its card open or not, the helpers' pulse at
    /// its lowest, as the sheet was shot.
    pub struct ChipScene {
        pub chip: Chip,
        pub open: bool,
        pub light: bool,
    }

    impl Render for ChipScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::conversation::chips::row;
            let colors: &'static Colors = if self.light { &LIGHT } else { &DARK };
            let low = Some(MOTION.pulse.ms / 2);
            let card = (self.open).then(|| (self.chip.kind, div().into_any_element()));
            div()
                .size_full()
                .bg(colors.win)
                .font_family("Inter")
                .child(row(
                    std::slice::from_ref(&self.chip),
                    card,
                    low,
                    true,
                    colors,
                    |_| None,
                ))
        }
    }

    /// The context ring on its own, in the colour of its level.
    pub struct RingScene(pub u32, pub Level, pub bool);

    impl Render for RingScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::composer::ring::view;
            let colors: &'static Colors = if self.2 { &LIGHT } else { &DARK };
            let on = Box::new(|_: &_, _: &mut _, _: &mut _| {});
            div()
                .size_full()
                .bg(colors.win)
                .font_family("JetBrains Mono")
                .child(view(self.0, self.1, false, colors, on))
        }
    }

    /// The SessionChips board's processes card, on its own.
    pub struct ProcessesCardScene(pub bool);

    impl Render for ProcessesCardScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::conversation::chip_cards::{Process, processes};
            use aval_desktop_core::conversation::command::Command;
            let c: &'static Colors = if self.0 { &LIGHT } else { &DARK };
            let rows = [
                ("pnpm dev", "14:31", None, 61),
                ("cargo build", "14:20", Some(0), 41),
                ("pnpm lint", "14:12", Some(2), 8),
            ];
            let rows = rows.into_iter().map(|(name, at, code, secs)| {
                let mut command = Command::new("t", name, "/w", 0);
                if let Some(code) = code {
                    command.finish(code, secs * 1000);
                }
                Process {
                    job: command.job(secs * 1000),
                    at: at.into(),
                    open: Some(Box::new(|_, _, _| {})),
                }
            });
            // The card floats 36 px over the bottom of its chip.
            let chip = div().absolute().left_0().bottom(px(-36.));
            div()
                .relative()
                .size_full()
                .bg(c.win)
                .font_family("Inter")
                .child(chip.child(processes(rows.collect(), true, c)))
        }
    }

    /// The SessionChips board's changes card, on its own.
    pub struct ChangesCardScene(pub bool);

    impl Render for ChangesCardScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::conversation::chip_cards::changes;
            use aval_desktop_core::conversation::changed::{Group, Row};
            let c: &'static Colors = if self.0 { &LIGHT } else { &DARK };
            let row = |dir: &str, name: &str, added, removed| Row {
                file: name.into(),
                dir: dir.into(),
                name: name.into(),
                added,
                removed,
            };
            let group = |(name, place): (&str, &str), rows| Group {
                name: name.into(),
                place: place.into(),
                rows,
            };
            let groups = [
                group(
                    ("aval-desktop", "este proyecto"),
                    vec![
                        row("crates/app/src/session/", "chips.rs", 54, 12),
                        row("crates/app/src/session/", "composer.rs", 11, 6),
                        row("crates/protocol/src/", "acp.rs", 3, 0),
                    ],
                ),
                group(
                    ("Explore", "su propia copia del proyecto"),
                    vec![row("docs/notes/", "core-link-callers.md", 18, 5)],
                ),
            ];
            let card = changes(&groups, Some("14:32".into()), true, c, |_| {
                Box::new(|_, _, _| {})
            });
            // The card floats 36 px over the bottom of its chip.
            let chip = div().absolute().left_0().bottom(px(-36.));
            div()
                .relative()
                .size_full()
                .bg(c.win)
                .font_family("Inter")
                .child(chip.child(card))
        }
    }

    /// The SessionChips board's ring card, on its own.
    pub struct ContextCardScene(pub bool);

    impl Render for ContextCardScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::conversation::context_card::{self, On};
            use aval_desktop_core::conversation::chips::Level;
            let c: &'static Colors = if self.0 { &LIGHT } else { &DARK };
            let card = context_card::Context {
                used: 76_000,
                size: 200_000,
                pct: 38,
                level: Level::Normal,
                relay: Some(aval_desktop_core::hub_relay::State::Active),
            };
            let on = On {
                compact: Some(Box::new(|_, _, _| {})),
                relay: Box::new(|_, _, _| {}),
            };
            // The card floats 8 px over its parent.
            let over = div().absolute().left_0().bottom(px(-8.));
            div()
                .relative()
                .size_full()
                .bg(c.win)
                .font_family("Inter")
                .child(over.child(context_card::view(&card, on, true, c)))
        }
    }

    /// The panel of the Subagents board's `activity` scene, on its own. Its steps have only
    /// the verb: the board sets what they act on in mono, and the agent sends one title.
    pub struct HelperActivityScene(pub bool);

    impl Render for HelperActivityScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::conversation::activity::view;
            use aval_desktop_core::conversation::helpers::{Activity, Helper, HelperState};
            use aval_desktop_core::conversation::{Step, StepKind, StepState, ToolCall};
            let c: &'static Colors = if self.0 { &LIGHT } else { &DARK };
            let steps: Vec<Step> = [
                (StepKind::Search, "Buscando archivos"),
                (StepKind::Read, "Leyendo"),
                (StepKind::Search, "Buscando"),
                (StepKind::Read, "Leyendo"),
                (StepKind::Search, "Buscando"),
                (StepKind::Read, "Leyendo"),
            ]
            .into_iter()
            .enumerate()
            .map(|(i, (kind, title))| Step {
                call: ToolCall {
                    id: format!("s{i}"),
                    title: title.into(),
                    kind,
                    state: if i == 5 {
                        StepState::Working
                    } else {
                        StepState::Done
                    },
                    diff: None,
                    parent: None,
                    prompt: None,
                    result: None,
                },
                edit: None,
                started: 0,
                ended: None,
            })
            .collect();
            let activity = Activity {
                helper: Helper {
                    id: "h".into(),
                    name: "a11y-auditor".into(),
                    state: HelperState::Working,
                    step: None,
                    steps: steps.len(),
                },
                prompt: Some(
                    "Revisa el teclado en el cuadro de mensaje: el orden del tabulador, el \
                     anillo de foco, qué hace Esc y qué dice un lector de pantalla.",
                ),
                steps: steps.iter().collect(),
                started: 0,
                ended: None,
                result: None,
            };
            let back = Box::new(|_: &_, _: &mut _, _: &mut _| {});
            div()
                .size_full()
                .bg(c.panel)
                .text_color(c.fg)
                .font_family("Inter")
                .child(view(&activity, 67_000, None, back, true, c))
        }
    }

    /// The Toasts board's top two toasts, with the stack's 20 px margin around.
    pub struct ToastsScene;

    impl Render for ToastsScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::inbox::toast::{Handlers, stack};
            let on = Handlers::<ToastsScene> {
                hover: |_, _, _, _| {},
                close: |_, _, _| {},
                act: |_, _, _| {},
            };
            let items = super::support::toasts::board_toasts();
            div()
                .relative()
                .size_full()
                .bg(gpui::black())
                .children(stack(&items, &DARK, true, &on, cx))
        }
    }

    /// The Review board's diff panel and aside.
    pub struct ReviewScene(pub bool, pub Option<Entity<ReviewView<BoardCore>>>);

    impl Render for ReviewScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let theme = if self.0 { Theme::Light } else { Theme::Dark };
            self.1
                .get_or_insert_with(|| {
                    let session = super::support::review::board_session();
                    cx.new(|cx| ReviewView::new(session, theme, cx))
                })
                .clone()
        }
    }

    /// The DecisionQueue board's pending card on the pane's own background.
    pub struct CardScene(pub bool);

    impl Render for CardScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let c: &'static Colors = if self.0 { &LIGHT } else { &DARK };
            let view = aval_desktop::features::decisions::card::card(
                &super::support::decisions::pending_card(),
                true,
                c,
                |_| Box::new(|_, _, _| {}),
            );
            div().size_full().bg(c.panel).child(view)
        }
    }

    /// The Modals board's anatomy dialog, destructive, on its own.
    pub struct DialogScene(pub Option<Entity<DialogView>>);

    impl Render for DialogScene {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (request, content) = (anatomy_request(), anatomy());
            self.0
                .get_or_insert_with(|| {
                    cx.new(|cx| DialogView::new(request, content, Theme::Dark, cx))
                })
                .clone()
        }
    }

    /// The AppLife board's title-bar button on the bar's own background: the
    /// button sits `PILL_PAD` px from the left and top of the shot.
    pub struct PillScene(pub aval_desktop_core::update::Update, pub bool);

    pub const PILL_PAD: (f32, f32) = (5., 4.);

    impl Render for PillScene {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            use aval_desktop::features::workspace::titlebar::{update_button, update_pill};
            let c: &'static Colors = if self.1 { &LIGHT } else { &DARK };
            let pill = update_pill(&self.0).unwrap();
            div()
                .size_full()
                .bg(c.win)
                .text_color(c.fg)
                .font_family("Inter")
                .text_size(px(12.))
                .pl(px(PILL_PAD.0))
                .pt(px(PILL_PAD.1))
                .child(update_button(&pill, c))
        }
    }

    pub struct BrandView(pub Brand, pub bool);

    impl Render for BrandView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(LIGHT.panel)
                .child(mark(self.0, Tone::Brand, self.1, 16.0))
        }
    }

    /// The Led board's view: the `lg` LED on the white page the board is shot on.
    pub struct LedView(pub LedState, pub &'static Colors);

    /// An LED on its own theme's panel, as the Motion board's cards show it.
    pub struct LedCard(pub LedState, pub &'static Colors);

    impl Render for LedCard {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(self.1.panel)
                .child(led(self.0, LedSize::Lg, self.1, true))
        }
    }

    impl Render for LedView {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .bg(LIGHT.panel)
                .child(led(self.0, LedSize::Lg, self.1, true))
        }
    }
}

/// The Brand board's view: one mark, tone `brand`, 16 px, at the top left of a white 64 px page.
#[cfg(target_os = "macos")]
fn brand_cases(light: bool) -> Outcome {
    let theme = if light { "light" } else { "dark" };
    let failures: Vec<String> = Brand::ALL
        .into_iter()
        .filter_map(|brand| {
            let actual = capture::shoot_view(64, 64, capture::BrandView(brand, light));
            let view = format!("{theme}-{}", brand.id());
            let limit = if brand == Brand::MacOs {
                WORDMARK_DIFF_RATIO
            } else {
                MAX_DIFF_RATIO
            };
            catch_unwind(AssertUnwindSafe(|| {
                assert_matches_board_within("Brand", &view, &actual, None, limit)
            }))
            .err()
            .map(|e| {
                e.downcast_ref::<String>()
                    .cloned()
                    .unwrap_or_else(|| view.clone())
            })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Outcome::Pass
}

#[cfg(target_os = "macos")]
fn brand_dark() -> Outcome {
    brand_cases(false)
}

#[cfg(target_os = "macos")]
fn brand_light() -> Outcome {
    brand_cases(true)
}

#[cfg(not(target_os = "macos"))]
fn brand_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn brand_light() -> Outcome {
    macos_only()
}

/// The Modals board's anatomy dialog, 520x330 at (74, 505) of the dark sheet.
#[cfg(target_os = "macos")]
fn dialogs_destructive_dark() -> Outcome {
    let dialog = capture::shoot_view(520, 330, capture::DialogScene(None));
    let mut actual = image::RgbaImage::new(1440, 2178);
    image::imageops::replace(&mut actual, &dialog, 74, 505);
    // The board draws ten numbered badges (18 px circles, centred on the
    // dialog's corners and rows) over this dialog; they are masked. The rest
    // is compared at the standard limit.
    // Calibrated on 2026-12-10: with the badges masked 8.29% still differs,
    // all of it text: Metal sets each line 1-2 px above Chrome (the title 2 px)
    // and the shifted glyph edges count. A wrong size or colour differs on far
    // more, and no crop holds 1.5% (the buttons row alone: 22.5%).
    const DIALOG_DIFF_RATIO: f64 = 0.09;
    const BADGES: [(i32, i32); 10] = [
        (86, 518),
        (386, 530),
        (332, 551),
        (564, 518),
        (66, 584),
        (65, 655),
        (65, 730),
        (126, 809),
        (384, 801),
        (499, 801),
    ];
    const BADGE: i32 = 18;
    const PAD: i32 = 2;
    let masks: Vec<_> = BADGES
        .iter()
        .filter_map(|&(x, y)| {
            // Board to crop coordinates, clipped to the 520x330 crop.
            let (x0, y0) = ((x - PAD - 74).max(0), (y - PAD - 505).max(0));
            let (x1, y1) = (
                (x + BADGE + PAD - 74).min(520),
                (y + BADGE + PAD - 505).min(330),
            );
            (x1 > x0 && y1 > y0).then(|| (x0 as u32, y0 as u32, (x1 - x0) as u32, (y1 - y0) as u32))
        })
        .collect();
    assert_matches_board_in(
        "Modals",
        "dark",
        &actual,
        Region {
            crop: Some((74, 505, 520, 330)),
            masks: &masks,
        },
        DIALOG_DIFF_RATIO,
    )
}

#[cfg(not(target_os = "macos"))]
fn dialogs_destructive_dark() -> Outcome {
    macos_only()
}

/// A shifted capture must make `case` panic; a skip (no reference) is forwarded, not read as a match.
#[cfg(target_os = "macos")]
fn shifted_must_fail(what: &str, case: impl FnOnce() -> Outcome) -> Outcome {
    match catch_unwind(AssertUnwindSafe(case)) {
        Err(_) => Outcome::Pass,
        Ok(Outcome::Skip(why)) => Outcome::Skip(why),
        Ok(Outcome::Pass) => panic!("{what} matched the board"),
    }
}

/// The DecisionQueue board's queue panel, 380x246 at (744, 40) of the 1280x820 sheet.
#[cfg(target_os = "macos")]
fn queue_case(light: bool, dx: u32) -> Outcome {
    let panel = capture::shoot_view(380, 246, capture::QueueScene(light, None));
    let mut actual = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut actual, &panel, 744 + i64::from(dx), 40);
    let view = if light { "light" } else { "dark" };
    // Masked, each a gap the queue panel has not closed: the board's time column reads
    // "6 min / sin límite" with a chevron (the PTY MVP shows "hace 6 min"), its rows lead
    // with the pane's logo mark, and its footer adds "Pulsa una para ir a ella".
    let mut masks: Vec<_> = (0..3).map(|i| (252, 41 + 56 * i, 128, 56)).collect();
    masks.extend((0..3).map(|i| (8, 41 + 56 * i, 34, 56)));
    masks.push((200, 210, 180, 36));
    let region = Region {
        crop: Some((744, 40, 380, 246)),
        masks: &masks,
    };
    assert_matches_board_in("DecisionQueue", view, &actual, region, QUEUE_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn queue_dark() -> Outcome {
    queue_case(false, 0)
}

#[cfg(target_os = "macos")]
fn queue_light() -> Outcome {
    queue_case(true, 0)
}

#[cfg(not(target_os = "macos"))]
fn queue_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn queue_light() -> Outcome {
    macos_only()
}

/// The panel 8 px to the right does not pass: the 6% limit hides no anchoring slip.
#[cfg(target_os = "macos")]
fn queue_shift_fails() -> Outcome {
    shifted_must_fail("a queue 8 px off", || queue_case(false, 8))
}

#[cfg(not(target_os = "macos"))]
fn queue_shift_fails() -> Outcome {
    macos_only()
}

/// The Inbox board's bell menu, 380x370 at (892, 40) of the 1280x820 sheet.
#[cfg(target_os = "macos")]
fn inbox_case(dx: u32) -> Outcome {
    let panel = capture::shoot_view(380, 370, capture::InboxScene(None));
    let mut actual = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut actual, &panel, 892 + i64::from(dx), 40);
    // Masked: the board draws a close button on its first row, a gap the menu has not closed.
    let region = Region {
        crop: Some((892, 40, 380, 370)),
        masks: &[(340, 52, 30, 40)],
    };
    assert_matches_board_in("Inbox", "default", &actual, region, INBOX_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn inbox_dark() -> Outcome {
    inbox_case(0)
}

#[cfg(not(target_os = "macos"))]
fn inbox_dark() -> Outcome {
    macos_only()
}

/// The menu 8 px to the right does not pass: the limit hides no anchoring slip.
#[cfg(target_os = "macos")]
fn inbox_shift_fails() -> Outcome {
    shifted_must_fail("an inbox menu 8 px off", || inbox_case(8))
}

#[cfg(not(target_os = "macos"))]
fn inbox_shift_fails() -> Outcome {
    macos_only()
}

/// The Transcript board's edit card, 680x291 at (728, 216) of the 1440x2585 sheet.
#[cfg(target_os = "macos")]
fn edit_card_case(dx: u32) -> Outcome {
    let scene = capture::shoot_view(680, 291, capture::EditCardScene);
    let mut actual = image::RgbaImage::new(1440, 2585);
    image::imageops::replace(&mut actual, &scene, 728 + i64::from(dx), 216);
    let region = Region {
        crop: Some((728, 216, 680, 291)),
        // The board's "−4" (the scene has 2 lines out), its row 12 (context where the
        // reducer has an added line) and its "Plegar" chevron, which is not built.
        masks: &[(264, 8, 32, 18), (0, 238, 680, 18), (640, 4, 36, 26)],
    };
    assert_matches_board_in("Transcript", "dark", &actual, region, TRANSCRIPT_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn transcript_edit_card_dark() -> Outcome {
    edit_card_case(0)
}

#[cfg(not(target_os = "macos"))]
fn transcript_edit_card_dark() -> Outcome {
    macos_only()
}

/// The card 8 px to the right does not pass.
#[cfg(target_os = "macos")]
fn transcript_edit_card_shift_fails() -> Outcome {
    shifted_must_fail("an edit card 8 px off", || edit_card_case(8))
}

#[cfg(not(target_os = "macos"))]
fn transcript_edit_card_shift_fails() -> Outcome {
    macos_only()
}

/// The Transcript board's answers: "llegando" 680x98 at (32, 1728), "terminada" 680x313 at
/// (32, 1864) of the 1440x2585 sheet.
#[cfg(target_os = "macos")]
fn answer_case(finished: bool, dx: u32) -> Outcome {
    let (y, h) = if finished { (1864, 313) } else { (1728, 98) };
    let scene = capture::shoot_view(680, h, capture::AnswerScene(finished));
    let mut actual = image::RgbaImage::new(1440, 2585);
    image::imageops::replace(&mut actual, &scene, 32 + i64::from(dx), i64::from(y));
    // Masked: the paragraphs with inline code (the app sets it at 14 px, the board at 13, so the line
    // breaks elsewhere), the caret the board ends the paragraph with, and in the finished
    // answer the code header (language mark, path, copy) and the row of hover actions.
    let masks: &[(u32, u32, u32, u32)] = if finished {
        &[
            (0, 0, 680, 22),
            (0, 54, 680, 33),
            (0, 259, 680, 22),
            (0, 289, 680, 24),
        ]
    } else {
        &[(0, 0, 680, 44), (560, 66, 120, 22)]
    };
    let region = Region {
        crop: Some((32, y, 680, h)),
        masks,
    };
    assert_matches_board_in("Transcript", "dark", &actual, region, ANSWER_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn transcript_answer_streaming_dark() -> Outcome {
    answer_case(false, 0)
}

#[cfg(target_os = "macos")]
fn transcript_answer_finished_dark() -> Outcome {
    answer_case(true, 0)
}

/// The answer 8 px to the right does not pass.
#[cfg(target_os = "macos")]
fn transcript_answer_shift_fails() -> Outcome {
    shifted_must_fail("an answer 8 px off", || answer_case(true, 8))
}

#[cfg(not(target_os = "macos"))]
fn transcript_answer_streaming_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn transcript_answer_finished_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn transcript_answer_shift_fails() -> Outcome {
    macos_only()
}

/// One state of the Composer board, 680x112. The chips row (attach, model, effort,
/// mode, ring) is masked up to the context's number.
#[cfg(target_os = "macos")]
fn composer_case(state: &'static str, light: bool, dx: u32, limit: f64) -> Outcome {
    let scene = capture::shoot_view(680, 112, capture::ComposerScene(state, light));
    let theme = if light { "light" } else { "dark" };
    let region = Region {
        crop: None,
        masks: &[(0, 66, 570, 46)],
    };
    // The Composer shot of "permission" dims the box over the page's white: the box is
    // taken from the ComposerStates sheet, at (28, 1018), where it dims over the window colour.
    if state == "permission" {
        let mut sheet = image::RgbaImage::from_pixel(1440, 1160, Rgba([0, 0, 0, 255]));
        image::imageops::replace(&mut sheet, &scene, 28 + i64::from(dx), 1018);
        let region = Region {
            crop: Some((28, 1018, 680, 112)),
            ..region
        };
        return assert_matches_board_in("ComposerStates", theme, &sheet, region, limit);
    }
    let mut actual = image::RgbaImage::new(680 + dx, 112);
    image::imageops::replace(&mut actual, &scene, i64::from(dx), 0);
    let actual = image::imageops::crop_imm(&actual, 0, 0, 680, 112).to_image();
    assert_matches_board_in(
        "Composer",
        &format!("{theme}-{state}"),
        &actual,
        region,
        limit,
    )
}

/// Detener with its orbit ring, 36x36: over the whole box a missing ring is about 0.1%.
#[cfg(target_os = "macos")]
fn composer_stop_case(light: bool) -> Outcome {
    let scene = capture::shoot_view(680, 112, capture::ComposerScene("running", light));
    let region = Region {
        crop: Some((631, 67, 36, 36)),
        masks: &[],
    };
    let theme = if light { "light" } else { "dark" };
    let view = format!("{theme}-running");
    assert_matches_board_in("Composer", &view, &scene, region, COMPOSER_STOP)
}

/// A context ring centred on `at`: `ink` from the top clockwise up to `pct`, and the track
/// for the rest. Its edges weigh more than its arc, so a share of pixels says nothing:
/// at 38 %, without the arc it gives 11.75%, drawn right 12.50%.
#[cfg(target_os = "macos")]
fn assert_ring(image: &image::RgbaImage, at: (f32, f32), pct: u32, ink: gpui::Rgba, light: bool) {
    use aval_desktop::theme::colors::{DARK, LIGHT};
    let track = if light { LIGHT.border } else { DARK.border };
    let pixel = |x: f32, y: f32| {
        let p = image.get_pixel((at.0 + x) as u32, (at.1 + y) as u32).0;
        [p[0], p[1], p[2]].map(|v| f32::from(v) / 255.)
    };
    // Green tells every ink from the track in both themes.
    let empty = pixel(0., 0.)[1];
    // The round cap reaches 3 points past the end, so a short arc shows only just before it.
    for p in (4..=96).filter(|p| *p < pct || *p >= pct + 4) {
        let a = std::f32::consts::TAU * p as f32 / 100.;
        let drawn = pixel(6. * a.sin(), -6. * a.cos())[1];
        let near = |x: f32, y: f32| (drawn - x).abs() < (drawn - y).abs();
        assert_eq!(near(ink.g, track.g), p < pct, "at {p} % of {pct} %");
        assert!(near(track.g, empty) || p < pct, "no track at {p} %");
    }
    // At a quarter the stroke covers the whole pixel.
    let solid = pixel(6., 0.);
    let off = [solid[0] - ink.r, solid[1] - ink.g, solid[2] - ink.b];
    assert!(off.iter().all(|d| d.abs() < 0.05), "ink {solid:?}, {ink:?}");
}

#[cfg(target_os = "macos")]
fn composer_context_case(light: bool) -> Outcome {
    use aval_desktop::theme::colors::{DARK, LIGHT};
    let scene = capture::shoot_view(680, 112, capture::ComposerScene("idle", light));
    let ink = if light { LIGHT.fg } else { DARK.fg };
    // 1 px left of the board's: GPUI rounds up the width of the two texts beside it.
    assert_ring(&scene, (530., 85.), 38, ink, light);
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn composer_context_case(_: bool) -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn composer_stop_case(_: bool) -> Outcome {
    macos_only()
}

/// The chip row, each chip where the SessionChips sheet draws it: GPUI rounds the width of
/// a text up, so over the row the chips drift by 4 px and the limit would mean nothing.
#[cfg(target_os = "macos")]
fn session_chips_case(light: bool, dx: i64) -> Outcome {
    use aval_desktop_core::conversation::chips::{Chip, Count, Kind};
    let mut sheet = image::RgbaImage::from_pixel(1440, 1080, Rgba([0, 0, 0, 255]));
    for (kind, n, of, x, w) in [
        (Kind::Helpers, 2, 3, 28, 146),
        (Kind::Processes, 1, 1, 174, 113),
        (Kind::Changes, 4, 4, 287, 110),
        (Kind::Tasks, 2, 7, 397, 108),
    ] {
        let chip = Chip {
            kind,
            count: Count { n, of },
            failed: false,
        };
        let scene = capture::shoot_view(
            w,
            28,
            capture::ChipScene {
                chip,
                open: false,
                light,
            },
        );
        image::imageops::replace(&mut sheet, &scene, x + dx, 154);
    }
    let region = Region {
        crop: Some((28, 154, 477, 28)),
        masks: &[],
    };
    let theme = if light { "light" } else { "dark" };
    assert_matches_board_in("SessionChips", theme, &sheet, region, SESSION_CHIPS)
}

#[cfg(not(target_os = "macos"))]
fn session_chips_case(_: bool, _: i64) -> Outcome {
    macos_only()
}

/// The chips 8 px to the right do not pass.
#[cfg(target_os = "macos")]
fn session_chips_shift_fails() -> Outcome {
    shifted_must_fail("a chip row 8 px off", || session_chips_case(false, 8))
}

#[cfg(not(target_os = "macos"))]
fn session_chips_shift_fails() -> Outcome {
    macos_only()
}

/// The chips the SessionChips sheet draws out of its row: every helper done, a process that
/// failed, and the two with their card open, each with its own limit: the higher measure of
/// both themes (3.72, 4.93, 7.66 and 12.38%) + 1.5 points. `open` false draws those two
/// closed.
#[cfg(target_os = "macos")]
fn chip_states_case(light: bool, open: bool) -> Outcome {
    use aval_desktop_core::conversation::chips::{Chip, Count, Kind};
    let theme = if light { "light" } else { "dark" };
    let mut outcome = Outcome::Pass;
    for (kind, n, of, failed, opens, (x, y, w), limit) in [
        (Kind::Helpers, 0, 3, false, false, (732, 790, 140), 0.052),
        (Kind::Processes, 1, 1, true, false, (964, 790, 150), 0.064),
        (Kind::Changes, 4, 4, false, true, (991, 452, 104), 0.092),
        (Kind::Processes, 1, 1, false, true, (878, 714, 107), 0.139),
    ] {
        let chip = Chip {
            kind,
            count: Count { n, of },
            failed,
        };
        let open = open && opens;
        let scene = capture::shoot_view(w, 28, capture::ChipScene { chip, open, light });
        let mut sheet = image::RgbaImage::from_pixel(1440, 1080, Rgba([0, 0, 0, 255]));
        image::imageops::replace(&mut sheet, &scene, i64::from(x), i64::from(y));
        let region = Region {
            crop: Some((x, y, w, 28)),
            masks: &[],
        };
        outcome = assert_matches_board_in("SessionChips", theme, &sheet, region, limit);
    }
    outcome
}

#[cfg(not(target_os = "macos"))]
fn chip_states_case(_: bool, _: bool) -> Outcome {
    macos_only()
}

/// An open chip drawn as a closed one does not pass.
#[cfg(target_os = "macos")]
fn chip_states_closed_fails() -> Outcome {
    shifted_must_fail("a closed chip", || chip_states_case(false, false))
}

#[cfg(not(target_os = "macos"))]
fn chip_states_closed_fails() -> Outcome {
    macos_only()
}

/// The ring past relay's two thresholds, with the arcs and colours of the SessionChips sheet.
#[cfg(target_os = "macos")]
fn ring_levels_case(light: bool) -> Outcome {
    use aval_desktop::theme::colors::{DARK, LIGHT};
    use aval_desktop_core::conversation::chips::Level;
    let c = if light { &LIGHT } else { &DARK };
    for (pct, level, ink) in [(52, Level::Warn, c.warn), (61, Level::Full, c.fail)] {
        let scene = capture::shoot_view(48, 28, capture::RingScene(pct, level, light));
        assert_ring(&scene, (8., 14.), pct, ink, light);
    }
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn ring_levels_case(_: bool) -> Outcome {
    macos_only()
}

/// The processes card with the pointer on its last row, as the SessionChips sheet draws it.
#[cfg(target_os = "macos")]
fn processes_card_case(light: bool, dx: i64) -> Outcome {
    let (x, y, w, h) = (860, 528, 460, 178);
    let scene = capture::shoot_hovered(w, h, (200., 150.), capture::ProcessesCardScene(light));
    let mut sheet = image::RgbaImage::from_pixel(1440, 1080, Rgba([0, 0, 0, 255]));
    image::imageops::replace(&mut sheet, &scene, i64::from(x) + dx, i64::from(y));
    let region = Region {
        crop: Some((x, y, w, h)),
        masks: &[],
    };
    let theme = if light { "light" } else { "dark" };
    assert_matches_board_in("SessionChips", theme, &sheet, region, PROCESSES_CARD)
}

#[cfg(not(target_os = "macos"))]
fn processes_card_case(_: bool, _: i64) -> Outcome {
    macos_only()
}

/// The changes card with the pointer on its first file, as the SessionChips sheet draws it.
#[cfg(target_os = "macos")]
fn changes_card_case(light: bool, dx: i64) -> Outcome {
    let (x, y, w, h) = (948, 155, 440, 289);
    let scene = capture::shoot_hovered(w, h, (200., 95.), capture::ChangesCardScene(light));
    let mut sheet = image::RgbaImage::from_pixel(1440, 1080, Rgba([0, 0, 0, 255]));
    image::imageops::replace(&mut sheet, &scene, i64::from(x) + dx, i64::from(y));
    let region = Region {
        crop: Some((x, y, w, h)),
        masks: &[],
    };
    let theme = if light { "light" } else { "dark" };
    assert_matches_board_in("SessionChips", theme, &sheet, region, CHANGES_CARD)
}

#[cfg(not(target_os = "macos"))]
fn changes_card_case(_: bool, _: i64) -> Outcome {
    macos_only()
}

/// The ring's card, in the three parts it shares with the SessionChips sheet: the title,
/// "Hacer sitio" and relay. The sheet also draws what no agent or core reports.
#[cfg(target_os = "macos")]
fn context_card_case(light: bool, dx: i64) -> Outcome {
    const X: u32 = 233;
    let scene = capture::shoot_view(372, 322, capture::ContextCardScene(light));
    let mut sheet = image::RgbaImage::from_pixel(1440, 1080, Rgba([0, 0, 0, 255]));
    // Where each part starts in the card and in the sheet, and its height.
    for (from, to, h) in [(0, 362, 47), (67, 507, 79), (158, 658, 105)] {
        let part = image::imageops::crop_imm(&scene, 0, from, 372, h).to_image();
        image::imageops::replace(&mut sheet, &part, i64::from(X) + dx, to);
    }
    let region = Region {
        crop: Some((X, 362, 372, 401)),
        masks: &[(0, 47, 372, 98), (0, 224, 372, 72)],
    };
    let theme = if light { "light" } else { "dark" };
    assert_matches_board_in("SessionChips", theme, &sheet, region, CONTEXT_CARD)
}

#[cfg(not(target_os = "macos"))]
fn context_card_case(_: bool, _: i64) -> Outcome {
    macos_only()
}

#[cfg(target_os = "macos")]
fn context_card_shift_fails() -> Outcome {
    shifted_must_fail("a context card 8 px off", || context_card_case(false, 8))
}

#[cfg(not(target_os = "macos"))]
fn context_card_shift_fails() -> Outcome {
    macos_only()
}

#[cfg(target_os = "macos")]
fn changes_card_shift_fails() -> Outcome {
    shifted_must_fail("a changes card 8 px off", || changes_card_case(false, 8))
}

#[cfg(not(target_os = "macos"))]
fn changes_card_shift_fails() -> Outcome {
    macos_only()
}

#[cfg(target_os = "macos")]
fn processes_card_shift_fails() -> Outcome {
    shifted_must_fail("a processes card 8 px off", || {
        processes_card_case(false, 8)
    })
}

#[cfg(not(target_os = "macos"))]
fn processes_card_shift_fails() -> Outcome {
    macos_only()
}

/// The panel under the tabs of the Subagents sheet's aside, down to the result. Masked,
/// because no agent reports them or the app cannot do them: "Detener" and what each step
/// acts on, which the sheet sets in mono. "Detalles" is under the crop.
#[cfg(target_os = "macos")]
fn helper_activity_case(light: bool, dx: i64) -> Outcome {
    let (x, y, w, h) = (1014, 83, 259, 420);
    let scene = capture::shoot_view(w, h, capture::HelperActivityScene(light));
    let mut sheet = image::RgbaImage::from_pixel(1280, 820, Rgba([0, 0, 0, 255]));
    image::imageops::replace(&mut sheet, &scene, i64::from(x) + dx, i64::from(y));
    let mut masks = vec![(177, 0, w - 177, 36)];
    for (row, from) in (0..).zip([143, 84, 92, 84, 92, 84]) {
        masks.push((from, 198 + 26 * row, w - from, 20));
    }
    let region = Region {
        crop: Some((x, y, w, h)),
        masks: &masks,
    };
    let view = if light {
        "light-activity"
    } else {
        "dark-activity"
    };
    assert_matches_board_in("Subagents", view, &sheet, region, HELPER_ACTIVITY)
}

#[cfg(not(target_os = "macos"))]
fn helper_activity_case(_: bool, _: i64) -> Outcome {
    macos_only()
}

#[cfg(target_os = "macos")]
fn helper_activity_shift_fails() -> Outcome {
    shifted_must_fail("a helper's panel 8 px off", || {
        helper_activity_case(false, 8)
    })
}

#[cfg(not(target_os = "macos"))]
fn helper_activity_shift_fails() -> Outcome {
    macos_only()
}

/// An open menu, where the ComposerStates sheet draws it. The sheet's "modelo" menu covers
/// part of "Archivos" (masked), and its own group headers are broken there, so the agent
/// picker follows `design/canvas/Composer.dc.html` and has no case.
#[cfg(target_os = "macos")]
fn composer_menu_case(menu: &'static str, light: bool, limit: f64) -> Outcome {
    let (x, y, w, h) = match menu {
        "slash" => (28, 480, 680, 210),
        _ => (732, 160, 520, 162),
    };
    let scene = capture::shoot_view(w, h, capture::ComposerMenuScene(menu, light));
    let mut sheet = image::RgbaImage::from_pixel(1440, 1160, Rgba([0, 0, 0, 255]));
    image::imageops::replace(&mut sheet, &scene, i64::from(x), i64::from(y));
    let covered = [(40, 45, 380, 117)];
    let region = Region {
        crop: Some((x, y, w, h)),
        masks: if menu == "slash" { &[] } else { &covered },
    };
    let theme = if light { "light" } else { "dark" };
    assert_matches_board_in("ComposerStates", theme, &sheet, region, limit)
}

macro_rules! composer_menu_cases {
    ($($name:ident: $menu:literal, $light:literal, $limit:expr;)*) => {$(
        #[cfg(target_os = "macos")]
        fn $name() -> Outcome {
            composer_menu_case($menu, $light, $limit)
        }

        #[cfg(not(target_os = "macos"))]
        fn $name() -> Outcome {
            macos_only()
        }
    )*};
}

composer_menu_cases! {
    composer_menu_slash_dark: "slash", false, COMPOSER_MENU_SLASH;
    composer_menu_slash_light: "slash", true, COMPOSER_MENU_SLASH_LIGHT;
    composer_menu_mention_dark: "mention", false, COMPOSER_MENU_MENTION;
    composer_menu_mention_light: "mention", true, COMPOSER_MENU_MENTION_LIGHT;
}

macro_rules! composer_cases {
    ($($name:ident: $state:literal, $light:literal, $limit:expr;)*) => {$(
        #[cfg(target_os = "macos")]
        fn $name() -> Outcome {
            composer_case($state, $light, 0, $limit)
        }

        #[cfg(not(target_os = "macos"))]
        fn $name() -> Outcome {
            macos_only()
        }
    )*};
}

composer_cases! {
    composer_idle_dark: "idle", false, COMPOSER_IDLE;
    composer_typing_dark: "typing", false, COMPOSER_TYPING;
    composer_running_dark: "running", false, COMPOSER_RUNNING;
    composer_permission_dark: "permission", false, COMPOSER_PERMISSION;
    composer_slash_dark: "slash", false, COMPOSER_SLASH;
    composer_mention_dark: "mention", false, COMPOSER_MENTION;
    composer_model_dark: "model", false, COMPOSER_MODEL;
    composer_offline_dark: "offline", false, COMPOSER_OFFLINE;
    composer_idle_light: "idle", true, COMPOSER_IDLE_LIGHT;
    composer_typing_light: "typing", true, COMPOSER_TYPING_LIGHT;
    composer_running_light: "running", true, COMPOSER_RUNNING_LIGHT;
    composer_permission_light: "permission", true, COMPOSER_PERMISSION_LIGHT;
    composer_slash_light: "slash", true, COMPOSER_SLASH_LIGHT;
    composer_mention_light: "mention", true, COMPOSER_MENTION_LIGHT;
    composer_model_light: "model", true, COMPOSER_MODEL_LIGHT;
    composer_offline_light: "offline", true, COMPOSER_OFFLINE_LIGHT;
}

/// The typing box 8 px to the right does not pass.
#[cfg(target_os = "macos")]
fn composer_shift_fails() -> Outcome {
    shifted_must_fail("a composer 8 px off", || {
        composer_case("typing", false, 8, COMPOSER_TYPING)
    })
}

#[cfg(not(target_os = "macos"))]
fn composer_shift_fails() -> Outcome {
    macos_only()
}

/// The picker of a History board scene, 680x560 at (300, 120) of the 1280x820 sheet.
#[cfg(target_os = "macos")]
fn history_case(scene: &'static str, light: bool, dx: u32, limit: f64) -> Outcome {
    let picker = capture::shoot_tiled(680, 680, || capture::HistoryScene(scene, light, None));
    let mut actual = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut actual, &picker, 300 + i64::from(dx), 0);
    let theme = if light { "light" } else { "dark" };
    let region = Region {
        crop: Some((300, 120, 680, 560)),
        masks: &[],
    };
    assert_matches_board_in(
        "History",
        &format!("{theme}-{scene}"),
        &actual,
        region,
        limit,
    )
}

#[cfg(not(target_os = "macos"))]
fn history_case(_: &'static str, _: bool, _: u32, _: f64) -> Outcome {
    macos_only()
}

/// The list 8 px to the right does not pass.
#[cfg(target_os = "macos")]
fn history_shift_fails() -> Outcome {
    shifted_must_fail("a history list 8 px off", || {
        history_case("list", false, 8, HISTORY_LIST)
    })
}

#[cfg(not(target_os = "macos"))]
fn history_shift_fails() -> Outcome {
    macos_only()
}

/// The Toasts board's copy and agent toasts, 360x132 at (900, 598) of the 1280x820 sheet.
#[cfg(target_os = "macos")]
fn toasts_case(dx: u32) -> Outcome {
    // The scene keeps the stack's 20 px margin: 400x172 holds the 360x132 stack.
    let scene = capture::shoot_view(400, 172, capture::ToastsScene);
    let mut actual = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut actual, &scene, 880 + i64::from(dx), 578);
    // Masked: the gap between the toasts, where the board's terminal shows through;
    // "builder", which the board sets in mono inside the title; the copy toast's check mark and both close crosses, which the board draws as
    // strokes and the app as glyphs.
    let region = Region {
        crop: Some((900, 598, 360, 132)),
        masks: &[
            (0, 62, 360, 8),
            (46, 82, 58, 18),
            (12, 18, 26, 26),
            (324, 18, 24, 26),
            (324, 88, 24, 26),
        ],
    };
    assert_matches_board_in("Toasts", "default", &actual, region, TOASTS_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn toasts_dark() -> Outcome {
    toasts_case(0)
}

#[cfg(not(target_os = "macos"))]
fn toasts_dark() -> Outcome {
    macos_only()
}

/// The toasts 8 px to the right do not pass.
#[cfg(target_os = "macos")]
fn toasts_shift_fails() -> Outcome {
    shifted_must_fail("toasts 8 px off", || toasts_case(8))
}

#[cfg(not(target_os = "macos"))]
fn toasts_shift_fails() -> Outcome {
    macos_only()
}

/// The Review board's diff panel and aside, 1002x772 at (272, 42) of the 1280x820 sheet.
#[cfg(target_os = "macos")]
fn review_case(light: bool, dx: i64) -> Outcome {
    let panels = capture::shoot_tiled(1002, 772, || capture::ReviewScene(light, None));
    let mut actual = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut actual, &panels, 272 + dx, 42);
    let view = if light { "light" } else { "dark" };
    let region = Region {
        crop: Some((272, 42, 1002, 772)),
        masks: &REVIEW_MASKS,
    };
    assert_matches_board_in("Review", view, &actual, region, REVIEW_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn review_dark() -> Outcome {
    review_case(false, 0)
}

#[cfg(target_os = "macos")]
fn review_light() -> Outcome {
    review_case(true, 0)
}

/// The sheet 8 px to the right does not pass: the limit hides no layout slip.
#[cfg(target_os = "macos")]
fn review_shift_fails() -> Outcome {
    shifted_must_fail("a review 8 px off", || review_case(false, 8))
}

#[cfg(not(target_os = "macos"))]
fn review_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn review_light() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn review_shift_fails() -> Outcome {
    macos_only()
}

/// The DecisionQueue board's pending card, 464x228 at (289, 475) of the 1280x820 sheet.
#[cfg(target_os = "macos")]
fn card_case(light: bool, dx: i64) -> Outcome {
    let card = capture::shoot_view(464, 228, capture::CardScene(light));
    let mut actual = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut actual, &card, 289 + dx, 475);
    let view = if light { "light" } else { "dark" };
    // The board's header ends in a countdown ring and "4:32"; the PTY MVP has no
    // time limit and shows the age instead (issue #36), so that slot is masked.
    const AGE_SLOT: (u32, u32, u32, u32) = (360, 8, 92, 30);
    let region = Region {
        crop: Some((289, 475, 464, 228)),
        masks: &[AGE_SLOT],
    };
    assert_matches_board_in("DecisionQueue", view, &actual, region, CARD_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn card_dark() -> Outcome {
    card_case(false, 0)
}

#[cfg(target_os = "macos")]
fn card_light() -> Outcome {
    card_case(true, 0)
}

/// The card drawn 8 px to the right does not pass: the limit is not so loose that it hides a layout slip.
#[cfg(target_os = "macos")]
fn card_shift_fails() -> Outcome {
    shifted_must_fail("a card 8 px off", || card_case(false, 8))
}

#[cfg(not(target_os = "macos"))]
fn card_shift_fails() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn card_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn card_light() -> Outcome {
    macos_only()
}

/// The Settings board's five scenes, dark, the dialog cropped at (160, 50, 960, 720).
#[cfg(target_os = "macos")]
fn settings_dark() -> Outcome {
    let failures: Vec<String> = support::scenes::scenes()
        .into_iter()
        .filter_map(|(view, section, settings)| {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("desktop.toml");
            let dialog = capture::shoot_tiled(960, 720, || {
                capture::SettingsScene::new(section, settings.clone(), &path)
            });
            let mut actual = image::RgbaImage::new(1280, 820);
            image::imageops::replace(&mut actual, &dialog, 160, 50);
            catch_unwind(AssertUnwindSafe(|| {
                assert_matches_board("Settings", view, &actual, Some((160, 50, 960, 720)))
            }))
            .err()
            .map(|e| {
                e.downcast_ref::<String>()
                    .cloned()
                    .unwrap_or_else(|| view.to_string())
            })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Outcome::Pass
}

/// A click on Claro saves `theme = light` and says so; Esc dismisses the dialog.
#[cfg(target_os = "macos")]
fn settings_click_saves_and_esc_dismisses() -> Outcome {
    use aval_desktop::features::settings::dialog::SettingsEvent;
    use aval_desktop::features::settings::sections::Section;
    use aval_desktop::features::settings::store::Store;
    use aval_desktop_core::settings::{Settings, Theme};
    use gpui::{Focusable, point, px};
    use std::{cell::RefCell, rc::Rc};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    let scene = capture::SettingsScene::new(Section::Appearance, Settings::default(), &path);
    let (mut cx, window) = capture::open(960, 720, scene);
    let dialog = window
        .read_with(&cx, |scene, _| scene.dialog.clone().unwrap())
        .unwrap();
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    cx.update(|cx| {
        cx.subscribe(&dialog, move |_, event: &SettingsEvent, _| {
            seen.borrow_mut().push(match event {
                SettingsEvent::Changed(s) => format!("changed {:?}", s.appearance.theme),
                SettingsEvent::Dismissed => "dismissed".to_string(),
                SettingsEvent::Update(_) => "update".to_string(),
                SettingsEvent::Sounds(_) => "sounds".to_string(),
                SettingsEvent::WaterPreview => "water preview".to_string(),
            })
        })
        .detach()
    });

    // Claro, in the Tema row of the Settings board's Appearance scene.
    cx.simulate_click(window.into(), point(px(840.), px(228.)), Default::default());
    cx.run_until_parked();
    let saved = Store::open(&path).unwrap().settings().appearance.theme;
    assert_eq!(saved, Theme::Light);

    cx.update_window(window.into(), |_, window, cx| {
        window.focus(&dialog.focus_handle(cx), cx)
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "escape");
    cx.run_until_parked();
    assert_eq!(*events.borrow(), ["changed Light", "dismissed"]);
    Outcome::Pass
}

/// A click on the search box and typing fill the query; Backspace takes one character off.
#[cfg(target_os = "macos")]
fn settings_typing_searches() -> Outcome {
    use aval_desktop::features::settings::sections::Section;
    use aval_desktop_core::settings::Settings;
    use gpui::{point, px};

    let dir = tempfile::tempdir().unwrap();
    let scene = capture::SettingsScene::new(
        Section::Appearance,
        Settings::default(),
        &dir.path().join("desktop.toml"),
    );
    let (mut cx, window) = capture::open(960, 720, scene);
    let dialog = window
        .read_with(&cx, |scene, _| scene.dialog.clone().unwrap())
        .unwrap();
    // The search box of the Settings board's header.
    cx.simulate_click(window.into(), point(px(780.), px(26.)), Default::default());
    cx.simulate_input(window.into(), "tamanoo");
    cx.simulate_keystrokes(window.into(), "backspace");
    let query = cx.update(|cx| dialog.read(cx).query().to_string());
    assert_eq!(query, "tamano");
    Outcome::Pass
}

/// Down walks the rows from the first and enter shows that agent's terminal; esc gives the keys back.
#[cfg(target_os = "macos")]
fn agents_keys_show_the_row() -> Outcome {
    use aval_desktop::features::agents::panel::PanelEvent;
    use gpui::Focusable;
    use std::cell::RefCell;
    use std::rc::Rc;

    let scene = capture::AgentsScene {
        roster: support::agents::roster(),
        theme: aval_desktop_core::settings::Theme::Dark,
        view: None,
    };
    let (mut cx, window) = capture::open(260, 772, scene);
    let view = window
        .read_with(&cx, |scene, _| scene.view.clone().unwrap())
        .unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, ev: &PanelEvent, _| {
            log.borrow_mut().push(ev.clone())
        })
        .detach()
    });
    cx.update_window(window.into(), |_, window, cx| {
        window.focus(&view.focus_handle(cx), cx)
    })
    .unwrap();
    cx.simulate_keystrokes(window.into(), "enter");
    assert!(seen.borrow().is_empty(), "no row is under the keys yet");
    cx.simulate_keystrokes(window.into(), "down down enter");
    cx.simulate_keystrokes(window.into(), "up enter");
    cx.simulate_keystrokes(window.into(), "escape");
    assert_eq!(
        *seen.borrow(),
        [
            PanelEvent::Show("core-link".into()),
            PanelEvent::Show("light-theme".into()),
            PanelEvent::Leave
        ]
    );
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn agents_keys_show_the_row() -> Outcome {
    macos_only()
}

/// Typing in Programa aval saves `core.aval_path` at each key.
#[cfg(target_os = "macos")]
fn settings_aval_path_field_saves() -> Outcome {
    use aval_desktop::features::settings::sections::Section;
    use aval_desktop::features::settings::store::Store;
    use aval_desktop_core::settings::Settings;
    use gpui::{point, px};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("desktop.toml");
    let scene = capture::SettingsScene::new(Section::Connection, Settings::default(), &path);
    let (mut cx, window) = capture::open(960, 720, scene);
    // The field of the third Conexión row.
    cx.simulate_click(window.into(), point(px(815.), px(271.)), Default::default());
    cx.simulate_input(window.into(), "/bin/avall");
    cx.simulate_keystrokes(window.into(), "backspace");
    let saved = Store::open(&path)
        .unwrap()
        .settings()
        .core
        .aval_path
        .clone();
    assert_eq!(saved, "/bin/aval");
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn settings_aval_path_field_saves() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn settings_typing_searches() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn settings_click_saves_and_esc_dismisses() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn settings_dark() -> Outcome {
    macos_only()
}

/// The title bar of scene `scene` ("ok", "connecting", ...) in `theme`, 1280x36.
#[cfg(target_os = "macos")]
fn titlebar_shot(theme: aval_desktop_core::settings::Theme, scene: &str) -> image::RgbaImage {
    use aval_desktop::features::workspace::titlebar::TitleBarView;
    let (_, link) = support::titlebar::links()
        .into_iter()
        .find(|(name, _)| *name == scene)
        .unwrap();
    let model = support::titlebar::model(&link);
    capture::shoot_tiled(1280, 36, || TitleBarView {
        model: model.clone(),
        theme,
    })
}

/// One TitleBar board scene, in the theme its name starts with.
#[cfg(target_os = "macos")]
fn titlebar_case(view: &str) -> Outcome {
    use aval_desktop_core::settings::Theme;
    let (theme, scene) = view.split_once('-').unwrap();
    // Pinned: System would follow the host, and a CI runner is light.
    let theme = if theme == "dark" {
        Theme::Dark
    } else {
        Theme::Light
    };
    let actual = titlebar_shot(theme, scene);
    assert_matches_board_within("TitleBar", view, &actual, None, TITLEBAR_DIFF_RATIO)
}

/// A tab title is cut at the tab's width: a longer title with the same start
/// draws the same bar, and a tab never reaches its neighbour.
#[cfg(target_os = "macos")]
fn titlebar_long_title_truncates() -> Outcome {
    use aval_desktop::assets::Icon;
    use aval_desktop::features::workspace::titlebar::{Space, Tab, TitleBarModel, TitleBarView};
    use aval_desktop_core::settings::Theme;
    let bar = |title: String| {
        let tab = |title: String| Tab {
            title,
            icon: Icon::SquareTerminal,
            needs_you: false,
        };
        let space = Space {
            name: "aval".to_string(),
            needs_you: false,
        };
        let link = aval_desktop_protocol::link::LinkState::Ready;
        let model = TitleBarModel::new(&link, space, vec![tab(title), tab("zsh".into())], 0);
        capture::shoot_tiled(1280, 36, || TitleBarView {
            model: model.clone(),
            theme: Theme::Dark,
        })
    };
    let start = "cat /var/folders/xx/yyyy/T/".to_string();
    let long = bar(format!("{start}{}", "a".repeat(60)));
    let longer = bar(format!("{start}{}", "a".repeat(120)));
    assert!(long == longer, "a long title is not cut at the tab's width");
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn titlebar_long_title_truncates() -> Outcome {
    macos_only()
}

/// The calibrated limit still fails a bar drawn 8 px to the right.
#[cfg(target_os = "macos")]
fn titlebar_shift_fails() -> Outcome {
    use aval_desktop_core::settings::Theme;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bar = titlebar_shot(Theme::Dark, "ok");
    let mut shifted = image::RgbaImage::new(1280, 36);
    image::imageops::replace(&mut shifted, &bar, 8, 0);
    let outcome = check(
        &root.join("design/out"),
        &root.join("target/visual"),
        "TitleBar",
        "dark-ok",
        &shifted,
        None,
        TITLEBAR_DIFF_RATIO,
    );
    match outcome {
        Ok(Outcome::Skip(why)) => Outcome::Skip(why),
        Ok(Outcome::Pass) => panic!("a bar 8 px to the right passes"),
        Err(_) => Outcome::Pass,
    }
}

#[cfg(not(target_os = "macos"))]
fn titlebar_shift_fails() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn titlebar_case(_: &str) -> Outcome {
    macos_only()
}

macro_rules! titlebar_cases {
    ($($name:ident => $view:literal),*) => {
        $(fn $name() -> Outcome { titlebar_case($view) })*
    };
}

titlebar_cases!(
    titlebar_dark_ok => "dark-ok",
    titlebar_dark_connecting => "dark-connecting",
    titlebar_dark_reconnecting => "dark-reconnecting",
    titlebar_dark_mismatch => "dark-mismatch",
    titlebar_light_ok => "light-ok",
    titlebar_light_connecting => "light-connecting",
    titlebar_light_reconnecting => "light-reconnecting",
    titlebar_light_mismatch => "light-mismatch"
);
/// The sidebar of `model`, 260x772, on the board's white page.
#[cfg(target_os = "macos")]
fn shoot_sidebar(
    model: &aval_desktop::features::workspace::sidebar::SidebarModel,
    theme: aval_desktop_core::settings::Theme,
) -> image::RgbaImage {
    capture::shoot_tiled(260, 772, || capture::SidebarScene {
        model: model.clone(),
        theme,
    })
}

/// The Sidebar board's `active` values, 260x772, shot in tiles.
#[cfg(target_os = "macos")]
fn sidebar_cases(theme: aval_desktop_core::settings::Theme, name: &str) -> Outcome {
    let failures: Vec<String> = support::sidebar::ACTIVE
        .into_iter()
        .filter_map(|(active, tab)| {
            let actual = shoot_sidebar(&support::sidebar::sample(tab), theme);
            let view = format!("{name}-{active}");
            catch_unwind(AssertUnwindSafe(|| {
                assert_matches_board_within("Sidebar", &view, &actual, None, SIDEBAR_DIFF_RATIO)
            }))
            .err()
            .map(|e| e.downcast_ref::<String>().cloned().unwrap_or(view))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Outcome::Pass
}

/// A wrong active row, or the sidebar 8 px down, fails against the dark `main` board.
#[cfg(target_os = "macos")]
fn sidebar_mistakes_fail() -> Outcome {
    use aval_desktop_core::settings::Theme;
    let wrong_row = shoot_sidebar(&support::sidebar::sample("spike"), Theme::Dark);
    let mut shifted = image::RgbaImage::new(260, 772);
    let sidebar = shoot_sidebar(&support::sidebar::sample("main"), Theme::Dark);
    image::imageops::replace(&mut shifted, &sidebar, 0, 8);
    for (what, image) in [("wrong active row", wrong_row), ("8 px shift", shifted)] {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            assert_matches_board_within("Sidebar", "dark-main", &image, None, SIDEBAR_DIFF_RATIO)
        }));
        match outcome {
            Err(_) => {}
            Ok(Outcome::Skip(why)) => return Outcome::Skip(why),
            Ok(Outcome::Pass) => panic!("{what} matched the board"),
        }
    }
    Outcome::Pass
}

#[cfg(target_os = "macos")]
fn sidebar_dark() -> Outcome {
    sidebar_cases(aval_desktop_core::settings::Theme::Dark, "dark")
}

#[cfg(target_os = "macos")]
fn sidebar_light() -> Outcome {
    sidebar_cases(aval_desktop_core::settings::Theme::Light, "light")
}

#[cfg(not(target_os = "macos"))]
fn sidebar_mistakes_fail() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn sidebar_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn sidebar_light() -> Outcome {
    macos_only()
}

/// The agents panel of the Agents board in a 1280x820 window, `down` px lower than it sits.
#[cfg(target_os = "macos")]
fn agents_window(theme: aval_desktop_core::settings::Theme, down: i64) -> image::RgbaImage {
    let panel = capture::shoot_tiled(260, 772, || capture::AgentsScene {
        roster: support::agents::roster(),
        theme,
        view: None,
    });
    let mut window = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut window, &panel, 1014, 42 + down);
    window
}

/// The panel's top 182 px against the board. The tab strip (five tabs are not built) and the
/// first row's meta line (core describes no model or effort) are masked.
#[cfg(target_os = "macos")]
fn agents_check(window: &image::RgbaImage, view: &str) -> Outcome {
    let masks = [(0, 6, 200, 28), (0, 137, 260, 16)];
    assert_matches_board_in(
        "Agents",
        view,
        window,
        Region {
            crop: Some((1014, 42, 260, 182)),
            masks: &masks,
        },
        AGENTS_DIFF_RATIO,
    )
}

#[cfg(target_os = "macos")]
fn agents_cases(theme: aval_desktop_core::settings::Theme, name: &str) -> Outcome {
    agents_check(&agents_window(theme, 0), &format!("{name}-confirm"))
}

/// The panel 8 px down fails against the dark board.
#[cfg(target_os = "macos")]
fn agents_shift_fails() -> Outcome {
    use aval_desktop_core::settings::Theme;
    let shifted = agents_window(Theme::Dark, 8);
    match catch_unwind(AssertUnwindSafe(|| agents_check(&shifted, "dark-confirm"))) {
        Err(_) => Outcome::Pass,
        Ok(Outcome::Skip(why)) => Outcome::Skip(why),
        Ok(Outcome::Pass) => panic!("an 8 px shift matched the board"),
    }
}

#[cfg(target_os = "macos")]
fn agents_dark() -> Outcome {
    agents_cases(aval_desktop_core::settings::Theme::Dark, "dark")
}

#[cfg(target_os = "macos")]
fn agents_light() -> Outcome {
    agents_cases(aval_desktop_core::settings::Theme::Light, "light")
}

#[cfg(not(target_os = "macos"))]
fn agents_shift_fails() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn agents_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn agents_light() -> Outcome {
    macos_only()
}

/// The window of `model` at 1280x820, shot in tiles.
#[cfg(target_os = "macos")]
fn shoot_frame(
    model: &aval_desktop::features::workspace::frame::FrameModel,
    theme: aval_desktop_core::settings::Theme,
) -> image::RgbaImage {
    use aval_desktop::features::workspace::frame::FrameView;
    capture::shoot_tiled(1280, 820, || FrameView::new(model.clone(), theme))
}

/// `image` against `board/view` on each of `parts` (a crop and its limit): terminal text
/// is not drawn yet, so the panes are compared on their edges.
#[cfg(target_os = "macos")]
fn frame_check(
    board: &str,
    view: &str,
    image: &image::RgbaImage,
    parts: &[(support::visual::Crop, f64)],
) -> Outcome {
    let mut failures = Vec::new();
    for &(crop, limit) in parts {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            assert_matches_board_within(board, view, image, Some(crop), limit)
        }));
        match outcome {
            Ok(Outcome::Skip(why)) => return Outcome::Skip(why),
            Ok(Outcome::Pass) => {}
            Err(e) => failures.push(e.downcast_ref::<String>().cloned().unwrap_or_default()),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Outcome::Pass
}

/// The parts of the window a board scene is compared on.
#[cfg(target_os = "macos")]
fn frame_parts(banner: bool) -> Vec<(support::visual::Crop, f64)> {
    use support::frame::{BANNER, SIDEBAR, TITLE, edges};
    let mut parts = vec![(TITLE, TITLEBAR_DIFF_RATIO), (SIDEBAR, SIDEBAR_DIFF_RATIO)];
    parts.extend(edges(!banner).into_iter().map(|e| (e, FRAME_EDGE_RATIO)));
    if banner {
        parts.push((BANNER, BANNER_DIFF_RATIO));
    }
    parts
}

/// A Workspace board scene ("dark-ok", "light-reconnecting", ...): the board draws no banner.
#[cfg(target_os = "macos")]
fn workspace_case(view: &str) -> Outcome {
    use aval_desktop_core::settings::Theme;
    let (theme, scene) = view.split_once('-').unwrap();
    let theme = if theme == "dark" {
        Theme::Dark
    } else {
        Theme::Light
    };
    let (_, link) = support::titlebar::links()
        .into_iter()
        .find(|(name, _)| *name == scene)
        .unwrap();
    let mut model = support::frame::model(&link, None);
    model.banner = None;
    frame_check(
        "Workspace",
        view,
        &shoot_frame(&model, theme),
        &frame_parts(false),
    )
}

/// A CoreStates board scene: the dark window under the scrim, with its banner.
#[cfg(target_os = "macos")]
fn core_states_case(scene: &str) -> Outcome {
    use aval_desktop_core::settings::Theme;
    let (_, link) = support::titlebar::links()
        .into_iter()
        .find(|(name, _)| *name == scene)
        .unwrap();
    let image = shoot_frame(&support::frame::model(&link, None), Theme::Dark);
    frame_check("CoreStates", scene, &image, &frame_parts(true))
}

/// The wrong focused pane, a window 8 px down, or no banner fails against the board.
#[cfg(target_os = "macos")]
fn frame_mistakes_fail() -> Outcome {
    use aval_desktop_core::settings::Theme;
    let (ok, _) = (support::titlebar::links()[0].1.clone(), ());
    let mut model = support::frame::model(&ok, Some("main.p1"));
    model.banner = None;
    let wrong_focus = shoot_frame(&model, Theme::Dark);
    let mut model = support::frame::model(&ok, None);
    model.banner = None;
    let mut shifted = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut shifted, &shoot_frame(&model, Theme::Dark), 0, 8);
    let reconnecting = support::titlebar::links()[2].1.clone();
    let mut model = support::frame::model(&reconnecting, None);
    model.banner = None;
    let no_banner = shoot_frame(&model, Theme::Dark);
    let cases = [
        (
            "wrong focused pane",
            "Workspace",
            "dark-ok",
            wrong_focus,
            false,
        ),
        ("8 px shift", "Workspace", "dark-ok", shifted, false),
        (
            "missing banner",
            "CoreStates",
            "reconnecting",
            no_banner,
            true,
        ),
    ];
    for (what, board, view, image, banner) in cases {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            frame_check(board, view, &image, &frame_parts(banner))
        }));
        match outcome {
            Err(_) => {}
            Ok(Outcome::Skip(why)) => return Outcome::Skip(why),
            Ok(Outcome::Pass) => panic!("{what} matched the board"),
        }
    }
    Outcome::Pass
}

/// The link thread's updates reach the window: Ready clears the banner and the tree fills
/// the title bar, a lost link brings the banner back.
#[cfg(target_os = "macos")]
fn window_follows_the_link() -> Outcome {
    use aval_desktop::features::workspace::frame::{FrameModel, FrameView};
    use aval_desktop::features::workspace::link::{Update, Workspace};
    use aval_desktop::features::workspace::window::follow;
    use aval_desktop_core::settings::Theme;
    use aval_desktop_protocol::link::LinkState;
    let first = FrameModel::new(&Workspace::default(), None, None);
    assert!(first.banner.is_some(), "a window starts connecting");
    let (mut cx, window) = capture::open(1280, 820, FrameView::new(first, Theme::Dark));
    let (tx, rx) = futures::channel::mpsc::unbounded();
    let weak = window
        .update(&mut cx, |_, _, cx| cx.entity().downgrade())
        .unwrap();
    cx.update(|app| follow(weak, rx, app));
    let model = |cx: &mut gpui::VisualTestAppContext| {
        cx.run_until_parked();
        window.update(cx, |view, _, _| view.model.clone()).unwrap()
    };
    tx.unbounded_send(Update::Link(LinkState::Ready)).unwrap();
    tx.unbounded_send(Update::Tree(support::sidebar::tree()))
        .unwrap();
    let ready = model(&mut cx);
    assert_eq!(ready.banner, None);
    assert_eq!(ready.titlebar.space.name, "aval");
    assert_eq!(ready.titlebar.chip, None);
    tx.unbounded_send(Update::Link(LinkState::Mismatch))
        .unwrap();
    let lost = model(&mut cx);
    assert!(lost.banner.is_some());
    assert_eq!(lost.titlebar.space.name, "aval", "the last tree stays");
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn window_follows_the_link() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn frame_mistakes_fail() -> Outcome {
    macos_only()
}

macro_rules! frame_cases {
    ($($name:ident => $case:ident($view:literal)),*) => {
        $(
            #[cfg(target_os = "macos")]
            fn $name() -> Outcome { $case($view) }
            #[cfg(not(target_os = "macos"))]
            fn $name() -> Outcome { macos_only() }
        )*
    };
}

frame_cases!(
    frame_dark_ok => workspace_case("dark-ok"),
    frame_dark_connecting => workspace_case("dark-connecting"),
    frame_dark_reconnecting => workspace_case("dark-reconnecting"),
    frame_dark_mismatch => workspace_case("dark-mismatch"),
    frame_light_ok => workspace_case("light-ok"),
    frame_light_connecting => workspace_case("light-connecting"),
    frame_light_reconnecting => workspace_case("light-reconnecting"),
    frame_light_mismatch => workspace_case("light-mismatch"),
    core_states_reconnecting => core_states_case("reconnecting"),
    core_states_connecting => core_states_case("connecting"),
    core_states_mismatch => core_states_case("mismatch")
);

#[cfg(target_os = "macos")]
fn led_case(view: &str, state: LedState, colors: &'static Colors) -> Outcome {
    let (w, h) = LedSize::Lg.px();
    let actual = capture::shoot_view(w as u32, h as u32, capture::LedView(state, colors));
    assert_matches_board("Led", view, &actual, None)
}

#[cfg(target_os = "macos")]
fn led_dark_done() -> Outcome {
    led_case("dark-done", LedState::Done, &DARK)
}

#[cfg(target_os = "macos")]
fn led_dark_error() -> Outcome {
    led_case("dark-error", LedState::Error, &DARK)
}

#[cfg(target_os = "macos")]
fn led_light_done() -> Outcome {
    led_case("light-done", LedState::Done, &LIGHT)
}

#[cfg(target_os = "macos")]
fn led_light_error() -> Outcome {
    led_case("light-error", LedState::Error, &LIGHT)
}

#[cfg(not(target_os = "macos"))]
fn led_dark_done() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn led_dark_error() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn led_light_done() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn led_light_error() -> Outcome {
    macos_only()
}

/// The Motion board's two static LED cards, `done` at (1012, 216) and `error` at (1236, 216) of the
/// 1440x1240 sheet. The four other LED cards, the token loops and the dot field move, so they are not shot.
#[cfg(target_os = "macos")]
fn motion_leds(view: &str, colors: &'static Colors, dx: u32) -> Outcome {
    let (w, h) = LedSize::Lg.px();
    let mut actual = image::RgbaImage::new(1440, 1240);
    for (state, x) in [(LedState::Done, 1012), (LedState::Error, 1236)] {
        let led = capture::shoot_view(w as u32, h as u32, capture::LedCard(state, colors));
        image::imageops::replace(&mut actual, &led, i64::from(x + dx), 216);
    }
    // Masked: the board between the two cards.
    let region = Region {
        crop: Some((1012, 216, 312, h as u32)),
        masks: &[(w as u32, 0, 136, h as u32)],
    };
    assert_matches_board_in("Motion", view, &actual, region, MAX_DIFF_RATIO)
}

#[cfg(target_os = "macos")]
fn motion_dark() -> Outcome {
    motion_leds("dark", &DARK, 0)
}

#[cfg(target_os = "macos")]
fn motion_light() -> Outcome {
    motion_leds("light", &LIGHT, 0)
}

/// The LEDs 8 px to the right do not pass.
#[cfg(target_os = "macos")]
fn motion_shift_fails() -> Outcome {
    shifted_must_fail("motion leds 8 px off", || motion_leds("dark", &DARK, 8))
}

#[cfg(not(target_os = "macos"))]
fn motion_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn motion_light() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn motion_shift_fails() -> Outcome {
    macos_only()
}

#[cfg(target_os = "macos")]
fn captured_view_matches_and_shift_fails() -> Outcome {
    let actual = capture::shoot(200, 100, &[(20, 20, 40, 40)]);
    let dir = tempfile::tempdir().unwrap();
    let (refs, out) = (dir.path().join("refs"), dir.path().join("out"));
    std::fs::create_dir_all(refs.join("Blocks")).unwrap();
    blocks(200, 100, &[(20, 20, 40, 40)])
        .save(refs.join("Blocks/same.png"))
        .unwrap();
    blocks(200, 100, &[(28, 20, 40, 40)])
        .save(refs.join("Blocks/shifted.png"))
        .unwrap();
    assert_eq!(
        check(&refs, &out, "Blocks", "same", &actual, None, MAX_DIFF_RATIO),
        Ok(Outcome::Pass)
    );
    assert!(
        check(
            &refs,
            &out,
            "Blocks",
            "shifted",
            &actual,
            None,
            MAX_DIFF_RATIO
        )
        .is_err()
    );
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn captured_view_matches_and_shift_fails() -> Outcome {
    macos_only()
}

/// One hub page of one board view: `$page`'s data from `support::hub`, shot in `$theme`, set
/// against the sheet of `$board`'s `$view` (docs/build.md, Visual check, Hub pages).
macro_rules! hub_cases {
    ($($name:ident => ($board:literal, $view:literal, $light:literal, $page:ident, $fill:ident, $limit:expr)),* $(,)?) => {
        $(
            #[cfg(target_os = "macos")]
            fn $name() -> Outcome {
                use aval_desktop_core::hub::Page;
                let app = support::hub::shoot($light, Page::$page, support::hub::$fill);
                support::hub::check($board, $view, &app, &[], $limit)
            }
            #[cfg(not(target_os = "macos"))]
            fn $name() -> Outcome { macos_only() }
        )*
    };
}

/// Memoria has no hub board: the `Memory` board draws the sidebar panel, so its results are only
/// shot, to be looked at beside it.
macro_rules! hub_observed {
    ($($name:ident => ($view:literal, $light:literal)),* $(,)?) => {
        $(
            #[cfg(target_os = "macos")]
            fn $name() -> Outcome {
                use aval_desktop_core::hub::Page;
                let app = support::hub::shoot($light, Page::Memory, support::hub::memory);
                support::hub::observe("Memory", $view, &app)
            }
            #[cfg(not(target_os = "macos"))]
            fn $name() -> Outcome { macos_only() }
        )*
    };
}

/// The Memory board's results column, one case per filter, in dark. The board has no light
/// scene, so light has no reference and is not compared.
macro_rules! memory_cases {
    ($($name:ident => ($view:literal, $chip:ident, $limit:expr)),* $(,)?) => {
        $(
            #[cfg(target_os = "macos")]
            fn $name() -> Outcome {
                use aval_desktop_core::hub_memory::Chip;
                let app = support::hub::shoot_memory(Chip::$chip);
                support::hub::check_crop("Memory", $view, &app, support::hub::MEMORY_COLUMN, &[], $limit)
            }
            #[cfg(not(target_os = "macos"))]
            fn $name() -> Outcome { macos_only() }
        )*
    };
}

memory_cases!(
    memory_all => ("all", All, 0.131),
    memory_decision => ("decision", Decision, 0.100),
    memory_bug => ("bug", Bug, 0.082),
    memory_pattern => ("pattern", Pattern, 0.076),
    memory_discovery => ("discovery", Discovery, 0.075),
);

/// A filter drawn against another's board is not a pass.
#[cfg(target_os = "macos")]
fn memory_wrong_filter_fails() -> Outcome {
    use aval_desktop_core::hub_memory::Chip;
    shifted_must_fail("the error filter against the all board", || {
        let app = support::hub::shoot_memory(Chip::Bug);
        support::hub::check_crop(
            "Memory",
            "all",
            &app,
            support::hub::MEMORY_COLUMN,
            &[],
            0.131,
        )
    })
}

#[cfg(not(target_os = "macos"))]
fn memory_wrong_filter_fails() -> Outcome {
    macos_only()
}

hub_observed!(
    hub_memory_dark => ("hub-dark", false),
    hub_memory_light => ("hub-light", true),
);

/// The wrong theme is not a pass: a light sheet against the dark board differs on most of it.
#[cfg(target_os = "macos")]
fn hub_wrong_theme_fails() -> Outcome {
    use aval_desktop_core::hub::Page;
    shifted_must_fail("a light Guard sheet", || {
        let app = support::hub::shoot(true, Page::Guard, support::hub::guard);
        support::hub::check("HubGuard", "dark-table", &app, &[], 0.5)
    })
}

#[cfg(not(target_os = "macos"))]
fn hub_wrong_theme_fails() -> Outcome {
    macos_only()
}

/// The scene without its dialog is not a pass: the board's preview dims and covers the page.
#[cfg(target_os = "macos")]
fn hub_preview_missing_fails() -> Outcome {
    use aval_desktop_core::hub::Page;
    shifted_must_fail("a preview scene with no dialog", || {
        let app = support::hub::shoot(true, Page::Skills, support::hub::skills);
        support::hub::check("HubSkills", "light-preview-used", &app, &[], 0.167)
    })
}

#[cfg(not(target_os = "macos"))]
fn hub_preview_missing_fails() -> Outcome {
    macos_only()
}

/// A dialog of ModalsDestructive against its place on the board.
macro_rules! asked_cases {
    ($($name:ident => ($light:literal, $asked:ident, $limit:expr)),* $(,)?) => {
        $(
            #[cfg(target_os = "macos")]
            fn $name() -> Outcome {
                let asked = &support::hub::$asked;
                support::hub::check_asked($light, asked.fill, asked, $limit)
            }
            #[cfg(not(target_os = "macos"))]
            fn $name() -> Outcome { macos_only() }
        )*
    };
}

asked_cases!(
    ask_secret_dark => (false, ASK_SECRET, 0.092),
    ask_secret_light => (true, ASK_SECRET, 0.092),
    ask_reset_dark => (false, ASK_RESET, 0.095),
    ask_reset_light => (true, ASK_RESET, 0.096),
    ask_remove_dark => (false, ASK_REMOVE, 0.091),
    ask_remove_light => (true, ASK_REMOVE, 0.092),
    ask_uninstall_dark => (false, ASK_UNINSTALL, 0.112),
    ask_uninstall_light => (true, ASK_UNINSTALL, 0.114),
    ask_task_dark => (false, ASK_TASK, 0.074),
    ask_task_light => (true, ASK_TASK, 0.073),
    ask_dirty_dark => (false, ASK_DIRTY, 0.076),
    ask_dirty_light => (true, ASK_DIRTY, 0.078),
    ask_running_dark => (false, ASK_RUNNING, 0.085),
    ask_running_light => (true, ASK_RUNNING, 0.088),
);

/// Another dialog in the same place is not a pass.
#[cfg(target_os = "macos")]
fn ask_wrong_dialog_fails() -> Outcome {
    use support::hub::{ASK_REMOVE, ASK_SECRET, check_asked};
    shifted_must_fail("the secret dialog against the remove one", || {
        check_asked(false, ASK_SECRET.fill, &ASK_REMOVE, 0.091)
    })
}

#[cfg(not(target_os = "macos"))]
fn ask_wrong_dialog_fails() -> Outcome {
    macos_only()
}

hub_cases!(
    hub_guard_dark => ("HubGuard", "dark-table", false, Guard, guard, 0.17),
    hub_guard_light => ("HubGuard", "light-table", true, Guard, guard, 0.17),
    hub_secrets_dark => ("HubSecrets", "dark", false, Secrets, secrets, 0.130),
    hub_secrets_light => ("HubSecrets", "light", true, Secrets, secrets, 0.125),
    hub_relay_dark => ("HubRelay", "dark", false, Relay, relay, 0.138),
    hub_relay_light => ("HubRelay", "light", true, Relay, relay, 0.155),
    hub_backups_dark => ("HubBackups", "dark", false, Backups, backups, 0.092),
    hub_backups_light => ("HubBackups", "light", true, Backups, backups, 0.135),
    hub_decks_dark => ("Decks", "dark", false, Decks, decks, 0.12),
    hub_decks_light => ("Decks", "light", true, Decks, decks, 0.12),
    hub_notes_dark => ("HubNotes", "dark", false, Notes, notes, 0.178),
    hub_notes_light => ("HubNotes", "light", true, Notes, notes, 0.171),
    hub_skills_dark => ("HubSkills", "dark-skills", false, Skills, skills, 0.135),
    hub_skills_light => ("HubSkills", "light-skills", true, Skills, skills, 0.136),
    hub_tools_dark => ("HubSkills", "dark-mcp", false, Skills, tools, 0.126),
    hub_tools_light => ("HubSkills", "light-mcp", true, Skills, tools, 0.122),
    hub_probed_dark => ("HubSkills", "dark-probed", false, Skills, tools_probed, 0.127),
    hub_probed_light => ("HubSkills", "light-probed", true, Skills, tools_probed, 0.123),
    hub_preview_dark => ("HubSkills", "dark-preview", false, Skills, preview, 0.089),
    hub_preview_light => ("HubSkills", "light-preview", true, Skills, preview, 0.109),
    hub_preview_used_dark => ("HubSkills", "dark-preview-used", false, Skills, preview_used, 0.097),
    hub_preview_used_light => ("HubSkills", "light-preview-used", true, Skills, preview_used, 0.114),
);

#[cfg(not(target_os = "macos"))]
fn macos_only() -> Outcome {
    Outcome::Skip("visual capture runs on macOS only (docs/build.md, Visual check)".into())
}

/// The Palette board: the 680x560 palette at (300, 120) of the 1280x820 page. The board lists
/// its rows in a hand-made order that the fuzzy ranking does not give (it puts "Cerrar panel"
/// before "Dividir panel abajo"), so the middle rows are left out: the check covers the search
/// row, chips, the first group and its selected row, and the last group with the footer.
#[cfg(target_os = "macos")]
fn palette_parts(dx: i64) -> Outcome {
    let image = capture::shoot_tiled(1280, 820, || capture::PaletteScene(None));
    let mut moved = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut moved, &image, dx, 0);
    frame_check(
        "Palette",
        "default",
        &moved,
        &[
            ((300, 120, 680, 178), PALETTE_DIFF_RATIO),
            ((300, 548, 680, 132), PALETTE_DIFF_RATIO),
        ],
    )
}

#[cfg(target_os = "macos")]
fn palette_dark() -> Outcome {
    palette_parts(0)
}

/// The palette 24 px to the right of its board.
#[cfg(target_os = "macos")]
fn palette_mistakes_fail() -> Outcome {
    match catch_unwind(AssertUnwindSafe(|| palette_parts(24))) {
        Ok(Outcome::Skip(why)) => Outcome::Skip(why),
        Ok(Outcome::Pass) => panic!("a palette 24 px to the right passes"),
        Err(_) => Outcome::Pass,
    }
}

/// The Leader board's island, 682 px wide with 20 px under it: the root level is 186 px high,
/// the `agents` level 118.
#[cfg(target_os = "macos")]
fn leader_case(view: &str, agents: bool, height: u32) -> Outcome {
    let image = capture::shoot_tiled(1280, 820, || capture::LeaderScene(agents));
    assert_matches_board_within(
        "Leader",
        view,
        &image,
        Some((299, 800 - height, 682, height)),
        LEADER_DIFF_RATIO,
    )
}

/// The `agents` level against the `root` board, and the root level 8 px to the right of its board.
#[cfg(target_os = "macos")]
fn leader_mistakes_fail() -> Outcome {
    let level = catch_unwind(AssertUnwindSafe(|| leader_case("root", true, 186)));
    match level {
        Ok(Outcome::Skip(why)) => return Outcome::Skip(why),
        Ok(Outcome::Pass) => panic!("the agents level passes as the root"),
        Err(_) => {}
    }
    let image = capture::shoot_tiled(1280, 820, || capture::LeaderScene(false));
    let mut shifted = image::RgbaImage::new(1280, 820);
    image::imageops::replace(&mut shifted, &image, 8, 0);
    let moved = catch_unwind(AssertUnwindSafe(|| {
        assert_matches_board_within(
            "Leader",
            "root",
            &shifted,
            Some((299, 614, 682, 186)),
            LEADER_DIFF_RATIO,
        )
    }));
    assert!(moved.is_err(), "an island 8 px to the right passes");
    Outcome::Pass
}

#[cfg(target_os = "macos")]
fn leader_root() -> Outcome {
    leader_case("root", false, 186)
}

#[cfg(target_os = "macos")]
fn leader_agents() -> Outcome {
    leader_case("agents", true, 118)
}

#[cfg(not(target_os = "macos"))]
fn palette_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn palette_mistakes_fail() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn leader_mistakes_fail() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn leader_root() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn leader_agents() -> Outcome {
    macos_only()
}

type Case = (&'static str, fn() -> Outcome);

#[cfg(target_os = "macos")]
fn fonts_load_registers_both_families() -> Outcome {
    let mut cx = gpui::VisualTestAppContext::new(gpui_platform::current_platform(false));
    let names = cx.update(|cx| {
        aval_desktop::fonts::load(cx).unwrap();
        cx.text_system().all_font_names()
    });
    for family in ["Inter", "JetBrains Mono"] {
        assert!(names.iter().any(|n| n == family), "{family} not registered");
    }
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn fonts_load_registers_both_families() -> Outcome {
    macos_only()
}

/// Calibrated on the AppLife board (2026-12-13): the three title-bar button
/// states differ on 10.3-13.2% of their small crops, all of it the text and
/// the 1 px ring edges; see docs/build.md, Visual check.
const PILL_DIFF_RATIO: f64 = 0.15;

/// The AppLife board's three title-bar button states: view name, machine
/// state and the crop (x, y, width, height) on the 1440x2532 sheet. The crop
/// is the `PillScene` shot, found by sliding it over the board (best offset).
#[cfg(target_os = "macos")]
type PillCase = (
    &'static str,
    aval_desktop_core::update::Update,
    (u32, u32, u32, u32),
);

#[cfg(target_os = "macos")]
fn pill_states() -> [PillCase; 3] {
    use aval_desktop_core::update::Update;
    [
        (
            "available",
            Update::Available("0.6.0".into()),
            (490, 235, 108, 30),
        ),
        (
            "updating",
            Update::Downloading {
                version: "0.6.0".into(),
                percent: 62,
            },
            (796, 235, 150, 30),
        ),
        (
            "restart",
            Update::Ready("0.6.0".into()),
            (1110, 235, 190, 30),
        ),
    ]
}

/// `update` drawn by the real button, placed on a sheet-sized image at `crop`.
#[cfg(target_os = "macos")]
fn pill_sheet(
    update: aval_desktop_core::update::Update,
    light: bool,
    crop: (u32, u32, u32, u32),
) -> image::RgbaImage {
    let shot = capture::shoot_view(crop.2, crop.3, capture::PillScene(update, light));
    let mut actual = image::RgbaImage::new(1440, 2532);
    image::imageops::replace(&mut actual, &shot, crop.0 as i64, crop.1 as i64);
    actual
}

/// The title-bar button in each state, dark and light, against the AppLife board.
#[cfg(target_os = "macos")]
fn applife_pills(light: bool) -> Outcome {
    let view = if light { "light" } else { "dark" };
    let failures: Vec<String> = pill_states()
        .into_iter()
        .filter_map(|(name, update, crop)| {
            let actual = pill_sheet(update, light, crop);
            catch_unwind(AssertUnwindSafe(|| {
                assert_matches_board_within("AppLife", view, &actual, Some(crop), PILL_DIFF_RATIO)
            }))
            .err()
            .map(|e| {
                e.downcast_ref::<String>()
                    .cloned()
                    .unwrap_or_else(|| name.to_string())
            })
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Outcome::Pass
}

#[cfg(target_os = "macos")]
fn applife_pills_dark() -> Outcome {
    applife_pills(false)
}

#[cfg(target_os = "macos")]
fn applife_pills_light() -> Outcome {
    applife_pills(true)
}

/// A button drawn in the wrong state does not pass for the board's: the
/// "Actualizar" button against the restart crop's board region fails.
#[cfg(target_os = "macos")]
fn applife_wrong_state_fails() -> Outcome {
    let states = pill_states();
    let (_, available, _) = states[0].clone();
    let (_, _, restart) = states[2];
    let actual = pill_sheet(available, false, restart);
    shifted_must_fail("a wrong-state button", || {
        assert_matches_board_within("AppLife", "dark", &actual, Some(restart), PILL_DIFF_RATIO)
    })
}

#[cfg(not(target_os = "macos"))]
fn applife_pills_dark() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn applife_pills_light() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn applife_wrong_state_fails() -> Outcome {
    macos_only()
}

const CASES: &[Case] = &[
    ("hub::wrong_theme_fails", hub_wrong_theme_fails),
    ("hub::guard_dark", hub_guard_dark),
    ("hub::guard_light", hub_guard_light),
    ("hub::secrets_dark", hub_secrets_dark),
    ("hub::secrets_light", hub_secrets_light),
    ("hub::relay_dark", hub_relay_dark),
    ("hub::relay_light", hub_relay_light),
    ("hub::backups_dark", hub_backups_dark),
    ("hub::backups_light", hub_backups_light),
    ("hub::decks_dark", hub_decks_dark),
    ("hub::decks_light", hub_decks_light),
    ("hub::notes_dark", hub_notes_dark),
    ("hub::notes_light", hub_notes_light),
    ("hub::memory_dark", hub_memory_dark),
    ("hub::memory_light", hub_memory_light),
    ("hub::skills_dark", hub_skills_dark),
    ("hub::skills_light", hub_skills_light),
    ("hub::tools_dark", hub_tools_dark),
    ("hub::tools_light", hub_tools_light),
    ("hub::probed_dark", hub_probed_dark),
    ("hub::probed_light", hub_probed_light),
    ("hub::preview_dark", hub_preview_dark),
    ("hub::preview_light", hub_preview_light),
    ("hub::preview_used_dark", hub_preview_used_dark),
    ("hub::preview_used_light", hub_preview_used_light),
    ("hub::preview_missing_fails", hub_preview_missing_fails),
    ("ask::secret_dark", ask_secret_dark),
    ("ask::secret_light", ask_secret_light),
    ("ask::reset_dark", ask_reset_dark),
    ("ask::reset_light", ask_reset_light),
    ("ask::remove_dark", ask_remove_dark),
    ("ask::remove_light", ask_remove_light),
    ("ask::uninstall_dark", ask_uninstall_dark),
    ("ask::uninstall_light", ask_uninstall_light),
    ("ask::task_dark", ask_task_dark),
    ("ask::task_light", ask_task_light),
    ("ask::dirty_dark", ask_dirty_dark),
    ("ask::dirty_light", ask_dirty_light),
    ("ask::running_dark", ask_running_dark),
    ("ask::running_light", ask_running_light),
    ("ask::wrong_dialog_fails", ask_wrong_dialog_fails),
    ("memory::all", memory_all),
    ("memory::decision", memory_decision),
    ("memory::bug", memory_bug),
    ("memory::pattern", memory_pattern),
    ("memory::discovery", memory_discovery),
    ("memory::wrong_filter_fails", memory_wrong_filter_fails),
    ("applife::pills_dark", applife_pills_dark),
    ("applife::pills_light", applife_pills_light),
    ("applife::wrong_state_fails", applife_wrong_state_fails),
    ("compare::equal_images_pass", equal_images_pass),
    ("compare::block_shifted_8px_fails", block_shifted_8px_fails),
    (
        "compare::ratio_limit_is_1_5_percent",
        ratio_limit_is_1_5_percent,
    ),
    (
        "compare::mask_ignores_its_rectangles",
        mask_ignores_its_rectangles,
    ),
    ("compare::channel_tolerance_is_24", channel_tolerance_is_24),
    ("compare::size_mismatch_fails", size_mismatch_fails),
    (
        "check::crop_compares_only_its_rectangle",
        crop_compares_only_its_rectangle,
    ),
    (
        "check::missing_reference_skips_with_shoot_command",
        missing_reference_skips_with_shoot_command,
    ),
    (
        "check::failure_writes_diff_and_app_images",
        failure_writes_diff_and_app_images,
    ),
    (
        "check::assert_matches_board_skips_without_reference",
        assert_matches_board_skips_without_reference,
    ),
    (
        "capture::captured_view_matches_and_shift_fails",
        captured_view_matches_and_shift_fails,
    ),
    (
        "fonts::load_registers_both_families",
        fonts_load_registers_both_families,
    ),
    ("brand::dark", brand_dark),
    ("brand::light", brand_light),
    ("led::dark-done", led_dark_done),
    ("led::dark-error", led_dark_error),
    ("led::light-done", led_light_done),
    ("led::light-error", led_light_error),
    ("motion::dark", motion_dark),
    ("motion::light", motion_light),
    ("motion::shift_fails", motion_shift_fails),
    ("titlebar::dark-ok", titlebar_dark_ok),
    ("titlebar::dark-connecting", titlebar_dark_connecting),
    ("titlebar::dark-reconnecting", titlebar_dark_reconnecting),
    ("titlebar::dark-mismatch", titlebar_dark_mismatch),
    ("titlebar::light-ok", titlebar_light_ok),
    ("titlebar::light-connecting", titlebar_light_connecting),
    ("titlebar::light-reconnecting", titlebar_light_reconnecting),
    ("titlebar::light-mismatch", titlebar_light_mismatch),
    ("titlebar::shift_fails", titlebar_shift_fails),
    (
        "titlebar::long_title_truncates",
        titlebar_long_title_truncates,
    ),
    ("sidebar::dark", sidebar_dark),
    ("sidebar::light", sidebar_light),
    ("sidebar::mistakes_fail", sidebar_mistakes_fail),
    ("agents::dark", agents_dark),
    ("agents::light", agents_light),
    ("agents::shift_fails", agents_shift_fails),
    ("frame::dark-ok", frame_dark_ok),
    ("frame::dark-connecting", frame_dark_connecting),
    ("frame::dark-reconnecting", frame_dark_reconnecting),
    ("frame::dark-mismatch", frame_dark_mismatch),
    ("frame::light-ok", frame_light_ok),
    ("frame::light-connecting", frame_light_connecting),
    ("frame::light-reconnecting", frame_light_reconnecting),
    ("frame::light-mismatch", frame_light_mismatch),
    ("frame::mistakes_fail", frame_mistakes_fail),
    ("window::follows_the_link", window_follows_the_link),
    ("core_states::reconnecting", core_states_reconnecting),
    ("core_states::connecting", core_states_connecting),
    ("core_states::mismatch", core_states_mismatch),
    ("palette::dark", palette_dark),
    ("leader::root", leader_root),
    ("leader::agents", leader_agents),
    ("palette::mistakes_fail", palette_mistakes_fail),
    ("leader::mistakes_fail", leader_mistakes_fail),
    ("settings::dark", settings_dark),
    ("dialogs::destructive_dark", dialogs_destructive_dark),
    ("decisions::card-dark", card_dark),
    ("decisions::card-light", card_light),
    ("decisions::queue-dark", queue_dark),
    ("decisions::queue-light", queue_light),
    ("inbox::dark", inbox_dark),
    ("inbox::shift_fails", inbox_shift_fails),
    ("transcript::edit_card_dark", transcript_edit_card_dark),
    (
        "transcript::edit_card_shift_fails",
        transcript_edit_card_shift_fails,
    ),
    (
        "transcript::answer_streaming_dark",
        transcript_answer_streaming_dark,
    ),
    (
        "transcript::answer_finished_dark",
        transcript_answer_finished_dark,
    ),
    (
        "transcript::answer_shift_fails",
        transcript_answer_shift_fails,
    ),
    ("composer::menu_slash_dark", composer_menu_slash_dark),
    ("composer::menu_slash_light", composer_menu_slash_light),
    ("composer::menu_mention_dark", composer_menu_mention_dark),
    ("composer::menu_mention_light", composer_menu_mention_light),
    ("composer::idle_dark", composer_idle_dark),
    ("composer::typing_dark", composer_typing_dark),
    ("composer::running_dark", composer_running_dark),
    ("composer::permission_dark", composer_permission_dark),
    ("composer::slash_dark", composer_slash_dark),
    ("composer::mention_dark", composer_mention_dark),
    ("composer::model_dark", composer_model_dark),
    ("composer::offline_dark", composer_offline_dark),
    ("composer::idle_light", composer_idle_light),
    ("composer::typing_light", composer_typing_light),
    ("composer::running_light", composer_running_light),
    ("composer::permission_light", composer_permission_light),
    ("composer::slash_light", composer_slash_light),
    ("composer::mention_light", composer_mention_light),
    ("composer::model_light", composer_model_light),
    ("composer::offline_light", composer_offline_light),
    ("composer::stop_ring_dark", || composer_stop_case(false)),
    ("composer::stop_ring_light", || composer_stop_case(true)),
    ("composer::context_ring_dark", || {
        composer_context_case(false)
    }),
    ("composer::context_ring_light", || {
        composer_context_case(true)
    }),
    ("composer::shift_fails", composer_shift_fails),
    ("session_chips::row_dark", || session_chips_case(false, 0)),
    ("session_chips::row_light", || session_chips_case(true, 0)),
    ("session_chips::shift_fails", session_chips_shift_fails),
    ("session_chips::states_dark", || {
        chip_states_case(false, true)
    }),
    ("session_chips::states_light", || {
        chip_states_case(true, true)
    }),
    (
        "session_chips::states_closed_fails",
        chip_states_closed_fails,
    ),
    ("session_chips::ring_dark", || ring_levels_case(false)),
    ("session_chips::ring_light", || ring_levels_case(true)),
    ("session_chips::processes_dark", || {
        processes_card_case(false, 0)
    }),
    ("session_chips::processes_light", || {
        processes_card_case(true, 0)
    }),
    (
        "session_chips::processes_shift_fails",
        processes_card_shift_fails,
    ),
    ("session_chips::changes_dark", || {
        changes_card_case(false, 0)
    }),
    ("session_chips::changes_light", || {
        changes_card_case(true, 0)
    }),
    (
        "session_chips::changes_shift_fails",
        changes_card_shift_fails,
    ),
    ("session_chips::context_dark", || {
        context_card_case(false, 0)
    }),
    ("session_chips::context_light", || {
        context_card_case(true, 0)
    }),
    (
        "session_chips::context_shift_fails",
        context_card_shift_fails,
    ),
    ("helper_activity::dark", || helper_activity_case(false, 0)),
    ("helper_activity::light", || helper_activity_case(true, 0)),
    ("helper_activity::shift_fails", helper_activity_shift_fails),
    ("history::list_dark", || {
        history_case("list", false, 0, HISTORY_LIST)
    }),
    ("history::search_dark", || {
        history_case("search", false, 0, HISTORY_SEARCH)
    }),
    ("history::rename_dark", || {
        history_case("rename", false, 0, HISTORY_RENAME)
    }),
    ("history::delete_dark", || {
        history_case("delete", false, 0, HISTORY_DELETE)
    }),
    ("history::empty_dark", || {
        history_case("empty", false, 0, HISTORY_EMPTY)
    }),
    ("history::list_light", || {
        history_case("list", true, 0, HISTORY_LIST_LIGHT)
    }),
    ("history::search_light", || {
        history_case("search", true, 0, HISTORY_SEARCH_LIGHT)
    }),
    ("history::rename_light", || {
        history_case("rename", true, 0, HISTORY_RENAME_LIGHT)
    }),
    ("history::delete_light", || {
        history_case("delete", true, 0, HISTORY_DELETE_LIGHT)
    }),
    ("history::empty_light", || {
        history_case("empty", true, 0, HISTORY_EMPTY_LIGHT)
    }),
    ("history::shift_fails", history_shift_fails),
    ("toasts::dark", toasts_dark),
    ("toasts::shift_fails", toasts_shift_fails),
    ("review::dark", review_dark),
    ("review::light", review_light),
    ("review::shift_fails", review_shift_fails),
    ("decisions::card_shift_fails", card_shift_fails),
    ("decisions::queue_shift_fails", queue_shift_fails),
    (
        "settings::click_saves_and_esc_dismisses",
        settings_click_saves_and_esc_dismisses,
    ),
    ("settings::typing_searches", settings_typing_searches),
    ("agents::keys_show_the_row", agents_keys_show_the_row),
    (
        "settings::aval_path_field_saves",
        settings_aval_path_field_saves,
    ),
    (
        "onboarding::intro_rests_clean",
        onboarding_intro_rests_clean,
    ),
    (
        "onboarding::theme_cards_preview",
        onboarding_theme_cards_preview,
    ),
    ("onboarding::space_scrolls", onboarding_space_scrolls),
];

/// The welcome view at `width` x `height` on a `theme` page, at rest.
#[cfg(target_os = "macos")]
fn onboarding_shot(
    width: u32,
    height: u32,
    setup: aval_desktop_core::onboarding::Setup,
) -> image::RgbaImage {
    use aval_desktop::features::onboarding::view::OnboardingView;
    let img = capture::shoot_still(width, height, || {
        OnboardingView::new(setup.clone()).with_viewport(width as f32, height as f32)
    });
    if let Some(dir) = std::env::var_os("ONBOARDING_SHOTS") {
        let name = format!("{:?}-{width}x{height}.png", setup.flow.step);
        img.save(std::path::Path::new(&dir).join(name)).unwrap();
    }
    img
}

#[cfg(target_os = "macos")]
fn onboarding_setup(
    theme: aval_desktop_core::settings::Theme,
    step: aval_desktop_core::onboarding::Step,
) -> aval_desktop_core::onboarding::Setup {
    use aval_desktop_core::settings::KeyStyle;
    let mut setup = aval_desktop_core::onboarding::Setup::new(theme, KeyStyle::Standard);
    setup.flow.step = step;
    setup
}

/// The intro at rest: the mark and the name sit on the centred grid, and the tagline and the
/// buttons stay in their column, clear of both.
#[cfg(target_os = "macos")]
fn onboarding_intro_rests_clean() -> Outcome {
    use aval_desktop_core::settings::Theme;
    use support::onboarding::{bbox, count};
    for (w, h) in [(1000_u32, 700_u32), (1290, 800)] {
        let setup = onboarding_setup(Theme::Dark, aval_desktop_core::onboarding::Step::Connect)
            .with_intro(true);
        let img = onboarding_shot(w, h, setup);
        // The grid is 1280 x 820 and centred; a smaller window crops at most 80 px a side.
        let ox = ((w as f32 - 1280.) / 2.).max(-80.) as i64;
        let oy = ((h as f32 - 820.) / 2.) as i64;
        let white = |p: [u8; 3]| p.iter().all(|&c| c >= 200);
        // A lit cell of the settled mark: (8, 0) of the crop, at cell (14, 16).
        let (cx, cy) = (ox + 14 * 20 + 10, oy + 16 * 20 + 10);
        assert!(
            count(&img, (cx - 2, cy - 2, cx + 3, cy + 3), [255, 255, 255], 8) >= 20,
            "{w}x{h}: the mark is not on the centred grid at ({cx}, {cy})"
        );
        // The whole name is typed: its last letters are on screen.
        let name = (ox + 120 + 110, oy + 520, ox + 120 + 150, oy + 552);
        assert!(
            bbox(&img, name, white).is_some(),
            "{w}x{h}: the name is cut short"
        );
        // Nothing but the lockup is left of the column: no tagline or button reaches into the gutter.
        let gutter = (ox + 360, 0, ox + 470, i64::from(h));
        assert!(
            bbox(&img, gutter, white).is_none(),
            "{w}x{h}: text over the gutter"
        );
        // The tagline and the buttons are drawn, right of the gutter.
        let column = (ox + 480, 0, i64::from(w), i64::from(h));
        assert!(bbox(&img, column, white).is_some(), "{w}x{h}: no column");
    }
    Outcome::Pass
}

/// Each theme card shows a window in its own colours, and the chosen one a check.
#[cfg(target_os = "macos")]
fn onboarding_theme_cards_preview() -> Outcome {
    use aval_desktop_core::onboarding::Step;
    use aval_desktop_core::settings::Theme;
    use support::onboarding::{count, extent_y};
    let img = onboarding_shot(1000, 700, onboarding_setup(Theme::Dark, Step::Theme));
    let (x0, y0) = (140_i64, 120_i64);
    // Three cards share the 670 px body, 12 px apart.
    let card = |k: i64| {
        let w = (670 - 24) as f64 / 3.;
        let left = x0 + 25 + (k as f64 * (w + 12.)) as i64;
        (left, left + w as i64)
    };
    let body = (y0 + 57, y0 + 515);
    let dark_win = [0, 0, 0];
    let light_win = [0xf0, 0xf0, 0xf0];
    let area = |k: i64| (card(k).0, body.0, card(k).1, body.1);
    assert!(
        count(&img, area(0), dark_win, 2) > 1000,
        "Oscuro shows no dark preview"
    );
    // Antialiased white text lands on f0f0f0 now and then; a light preview is thousands.
    assert!(
        count(&img, area(0), light_win, 2) < 100,
        "Oscuro shows light colours"
    );
    assert!(
        count(&img, area(1), light_win, 2) > 1000,
        "Claro shows no light preview"
    );
    assert!(
        count(&img, area(2), dark_win, 2) > 300 && count(&img, area(2), light_win, 2) > 300,
        "Sistema is not split"
    );
    // The chosen card (Oscuro) ends its label row with a white check.
    let mid = (card(0).0 + card(0).1) / 2;
    let (_, preview_end) = extent_y(&img, mid, body, dark_win).expect("no dark preview to measure");
    let check = (
        card(0).1 - 26,
        preview_end + 4,
        card(0).1 - 8,
        preview_end + 40,
    );
    assert!(
        count(&img, check, [255, 255, 255], 8) >= 6,
        "no check on the chosen card"
    );
    Outcome::Pass
}

/// 12 projects with long paths: the list scrolls inside the card, so the footer stays clear, and
/// the radio keeps its 14 px.
#[cfg(target_os = "macos")]
fn onboarding_space_scrolls() -> Outcome {
    use aval_desktop_core::onboarding::Step;
    use aval_desktop_core::settings::Theme;
    use support::onboarding::{bbox, is, projects};
    let mut setup = onboarding_setup(Theme::Dark, Step::Space);
    setup.set_projects(projects(12));
    let img = onboarding_shot(1000, 700, setup);
    let (x0, y0) = (140_i64, 120_i64);
    // The footer is the card's last 64 px; between its text and its buttons nothing is drawn.
    let raised = [0x14, 0x14, 0x14];
    for y in (y0 + 520)..(y0 + 575) {
        for x in (x0 + 260)..(x0 + 450) {
            assert!(
                is(&img, x, y, raised, 2),
                "something covers the footer at ({x}, {y})"
            );
        }
    }
    // The selected row's band is `sel`; only its radio sits left of its text.
    let sel = [0x26, 0x26, 0x26];
    let rows: Vec<i64> = ((y0 + 57)..(y0 + 515))
        .filter(|&y| is(&img, x0 + 29, y, sel, 2))
        .collect();
    let (top, bottom) = (
        *rows.first().expect("no selected row"),
        *rows.last().unwrap(),
    );
    let radio = bbox(&img, (x0 + 33, top, x0 + 60, bottom + 1), |p| {
        p.iter().all(|&c| c >= 190)
    })
    .expect("no radio");
    assert!(
        radio.2 - radio.0 + 1 >= 13,
        "the radio is squashed to {radio:?}"
    );
    Outcome::Pass
}

#[cfg(not(target_os = "macos"))]
fn onboarding_intro_rests_clean() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn onboarding_theme_cards_preview() -> Outcome {
    macos_only()
}

#[cfg(not(target_os = "macos"))]
fn onboarding_space_scrolls() -> Outcome {
    macos_only()
}

fn main() {
    let filter = std::env::args().skip(1).find(|arg| !arg.starts_with('-'));
    let (mut passed, mut failed, mut skipped) = (0, 0, 0);
    for (name, case) in CASES
        .iter()
        .filter(|(name, _)| filter.as_deref().is_none_or(|f| name.contains(f)))
    {
        match catch_unwind(AssertUnwindSafe(case)) {
            Ok(Outcome::Pass) => {
                passed += 1;
                println!("test {name} ... ok");
            }
            Ok(Outcome::Skip(why)) => {
                skipped += 1;
                println!("test {name} ... skipped: {why}");
            }
            Err(_) => {
                failed += 1;
                println!("test {name} ... FAILED");
            }
        }
    }
    println!("\nvisual: {passed} passed; {failed} failed; {skipped} skipped");
    if failed > 0 {
        std::process::exit(1);
    }
}
