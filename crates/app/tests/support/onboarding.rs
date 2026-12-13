//! Samples and pixel probes for the onboarding composition cases (no board exists for them).

use aval_desktop_core::onboarding::Project;
use image::RgbaImage;

/// `n` projects whose paths are far longer than the row.
pub fn projects(n: usize) -> Vec<Project> {
    (0..n)
        .map(|i| Project {
            name: format!("project-{i}"),
            path: format!(
                "/Users/someone/Projects/clients/2026/a-very-long-directory-name-{i}/packages/application/src"
            ),
            days: 7,
            dots: [true, false, true, true, false, true, true],
        })
        .collect()
}

/// Whether the pixel at (`x`, `y`) is within `tol` of `rgb` on every channel; off the image is no.
pub fn is(img: &RgbaImage, x: i64, y: i64, rgb: [u8; 3], tol: u8) -> bool {
    if x < 0 || y < 0 || x >= i64::from(img.width()) || y >= i64::from(img.height()) {
        return false;
    }
    let p = img.get_pixel(x as u32, y as u32);
    (0..3).all(|k| p[k].abs_diff(rgb[k]) <= tol)
}

/// Pixels of `rgb` inside the rectangle `x0..x1` by `y0..y1`.
pub fn count(
    img: &RgbaImage,
    (x0, y0, x1, y1): (i64, i64, i64, i64),
    rgb: [u8; 3],
    tol: u8,
) -> usize {
    (y0..y1)
        .flat_map(|y| (x0..x1).map(move |x| (x, y)))
        .filter(|&(x, y)| is(img, x, y, rgb, tol))
        .count()
}

/// The rows of column `x` between `y0` and `y1` whose pixel is `rgb`: first and last.
pub fn extent_y(img: &RgbaImage, x: i64, (y0, y1): (i64, i64), rgb: [u8; 3]) -> Option<(i64, i64)> {
    let hits: Vec<i64> = (y0..y1).filter(|&y| is(img, x, y, rgb, 2)).collect();
    Some((*hits.first()?, *hits.last()?))
}

/// The bounding box (x0, y0, x1, y1, inclusive) of the pixels in the rectangle that `pred` accepts.
pub fn bbox(
    img: &RgbaImage,
    (x0, y0, x1, y1): (i64, i64, i64, i64),
    pred: impl Fn([u8; 3]) -> bool,
) -> Option<(i64, i64, i64, i64)> {
    let mut found: Option<(i64, i64, i64, i64)> = None;
    for y in y0..y1 {
        for x in x0..x1 {
            if x < 0 || y < 0 || x >= i64::from(img.width()) || y >= i64::from(img.height()) {
                continue;
            }
            let p = img.get_pixel(x as u32, y as u32);
            if pred([p[0], p[1], p[2]]) {
                found = Some(match found {
                    None => (x, y, x, y),
                    Some((a, b, c, d)) => (a.min(x), b.min(y), c.max(x), d.max(y)),
                });
            }
        }
    }
    found
}
