//! Compares a captured view with its board reference PNG (docs/build.md, Visual check).

use std::path::Path;

use image::{GenericImageView, Rgba, RgbaImage};

/// Calibrated on the Led board (2026-12-10): dot edges differ by up to 19 between Chrome and Metal.
pub const CHANNEL_TOLERANCE: u8 = 24;
/// Calibrated on the Led board (2026-12-10): edges over 16 were 1.52%, over 24 none.
pub const MAX_DIFF_RATIO: f64 = 0.015;
/// Calibrated on the Brand board (2026-12-10): the macOS wordmark is letters about 5 px high,
/// and Chrome and Metal antialias them differently on 4.32% of the page; a 1 px shift gives more.
pub const WORDMARK_DIFF_RATIO: f64 = 0.05;

/// Calibrated on the Sidebar board (2026-12-10): 10 views, 1.33-1.35% light and 1.48-1.80% dark
/// (white and grey text on near-black edges differs more). Showing the wrong active row or
/// shifting the sidebar 8 px differs on far more (see `sidebar::mistakes_fail`).
pub const SIDEBAR_DIFF_RATIO: f64 = 0.02;

/// Calibrated on the Agents board (2026-12-10): the panel's top 182 px, with the tab strip and the
/// meta line masked, is mostly text, and Chrome and Metal place and antialias it differently on
/// 6.44% (dark) and 6.24% (light). The panel 8 px down differs on 21% (`agents::shift_fails`).
pub const AGENTS_DIFF_RATIO: f64 = 0.075;

/// A rectangle in pixels: x, y, width, height.
pub type Crop = (u32, u32, u32, u32);

pub struct Diff {
    pub differing: u64,
    pub total: u64,
    pub image: RgbaImage,
}

impl Diff {
    pub fn ratio(&self) -> f64 {
        self.differing as f64 / self.total.max(1) as f64
    }

    pub fn passes(&self) -> bool {
        self.ratio() <= MAX_DIFF_RATIO
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Pass,
    Skip(String),
}

const MARK: Rgba<u8> = Rgba([255, 0, 0, 255]);

/// Counts the pixels where any channel differs by more than `CHANNEL_TOLERANCE`; the diff image marks them red over a faded reference.
pub fn compare(reference: &RgbaImage, actual: &RgbaImage) -> Result<Diff, String> {
    compare_masked(reference, actual, &[])
}

/// `compare` ignoring the pixels inside `masks` (rectangles of the compared images): they are neither counted as differing nor in the total.
pub fn compare_masked(
    reference: &RgbaImage,
    actual: &RgbaImage,
    masks: &[Crop],
) -> Result<Diff, String> {
    if reference.dimensions() != actual.dimensions() {
        let ((rw, rh), (aw, ah)) = (reference.dimensions(), actual.dimensions());
        return Err(format!("size differs: reference {rw}x{rh}, app {aw}x{ah}"));
    }
    let mut image = RgbaImage::new(reference.width(), reference.height());
    let masked = |x: u32, y: u32| {
        masks
            .iter()
            .any(|&(mx, my, w, h)| (mx..mx + w).contains(&x) && (my..my + h).contains(&y))
    };
    let (mut differing, mut ignored) = (0, 0);
    for ((x, y, r), a) in reference.enumerate_pixels().zip(actual.pixels()) {
        let faded = Rgba([r[0] / 4 + 191, r[1] / 4 + 191, r[2] / 4 + 191, 255]);
        if masked(x, y) {
            image.put_pixel(x, y, faded);
            ignored += 1;
            continue;
        }
        let differs =
            r.0.iter()
                .zip(a.0)
                .any(|(&r, a)| r.abs_diff(a) > CHANNEL_TOLERANCE);
        image.put_pixel(x, y, if differs { MARK } else { faded });
        differing += u64::from(differs);
    }
    let total = u64::from(reference.width()) * u64::from(reference.height()) - ignored;
    Ok(Diff {
        differing,
        total,
        image,
    })
}

/// What of the images is compared: the `crop` of both (all if none), less the `masks`, which are rectangles of the cropped images.
#[derive(Clone, Copy, Default)]
pub struct Region<'a> {
    pub crop: Option<Crop>,
    pub masks: &'a [Crop],
}

/// Compares `actual` with `<refs>/<board>/<view>.png` and fails above `limit`; on a failure writes the diff and the app image under `<out>/<board>/`.
pub fn check(
    refs: &Path,
    out: &Path,
    board: &str,
    view: &str,
    actual: &RgbaImage,
    crop: Option<Crop>,
    limit: f64,
) -> Result<Outcome, String> {
    let region = Region { crop, masks: &[] };
    check_region(refs, out, board, view, actual, region, limit)
}

/// `check` over a `Region`.
pub fn check_region(
    refs: &Path,
    out: &Path,
    board: &str,
    view: &str,
    actual: &RgbaImage,
    region: Region,
    limit: f64,
) -> Result<Outcome, String> {
    let Region { crop, masks } = region;
    let path = refs.join(board).join(format!("{view}.png"));
    if !path.is_file() {
        return Ok(Outcome::Skip(format!(
            "no reference {}: run node design/tools/shoot.mjs {board}",
            path.display()
        )));
    }
    let reference = image::open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .into_rgba8();
    let cut = |image: &RgbaImage| match crop {
        Some((x, y, w, h)) => image.view(x, y, w, h).to_image(),
        None => image.clone(),
    };
    let diff = compare_masked(&cut(&reference), &cut(actual), masks)?;
    if diff.ratio() <= limit {
        return Ok(Outcome::Pass);
    }
    let dir = out.join(board);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (diff_path, app_path) = (
        dir.join(format!("{view}.diff.png")),
        dir.join(format!("{view}.app.png")),
    );
    diff.image
        .save(&diff_path)
        .map_err(|e| format!("{}: {e}", diff_path.display()))?;
    actual
        .save(&app_path)
        .map_err(|e| format!("{}: {e}", app_path.display()))?;
    Err(format!(
        "{board}/{view}: {:.2}% of pixels differ (limit {:.1}%); diff {}, app {}",
        diff.ratio() * 100.0,
        limit * 100.0,
        diff_path.display(),
        app_path.display()
    ))
}

/// The screen issues' entry point: compares with `design/out/<board>/<view>.png`, writes failures under `target/visual/`, panics on a drift.
pub fn assert_matches_board(
    board: &str,
    view: &str,
    actual: &RgbaImage,
    crop: Option<Crop>,
) -> Outcome {
    assert_matches_board_within(board, view, actual, crop, MAX_DIFF_RATIO)
}

/// `assert_matches_board` with its own ratio limit, for a view whose limit is calibrated apart.
pub fn assert_matches_board_within(
    board: &str,
    view: &str,
    actual: &RgbaImage,
    crop: Option<Crop>,
    limit: f64,
) -> Outcome {
    assert_matches_board_in(board, view, actual, Region { crop, masks: &[] }, limit)
}

/// `assert_matches_board_within` over a `Region`, for a board that draws marks over the view.
pub fn assert_matches_board_in(
    board: &str,
    view: &str,
    actual: &RgbaImage,
    region: Region,
    limit: f64,
) -> Outcome {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let refs = root.join("design/out");
    match check_region(
        &refs,
        &root.join("target/visual"),
        board,
        view,
        actual,
        region,
        limit,
    ) {
        Ok(outcome) => outcome,
        Err(failure) => panic!("{failure}"),
    }
}
