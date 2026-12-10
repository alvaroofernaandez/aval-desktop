//! Visual check: `cargo test -p aval-desktop --test visual [-- <filter>]`.
//! A runner of its own, because GPUI's Mac platform needs the main thread.

mod support {
    pub mod visual;
}

use std::panic::{AssertUnwindSafe, catch_unwind};

use image::{Rgba, RgbaImage};
use support::visual::{Outcome, check, compare};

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

fn channel_tolerance_is_16() -> Outcome {
    let base = RgbaImage::from_pixel(4, 4, Rgba([100, 100, 100, 255]));
    let within = RgbaImage::from_pixel(4, 4, Rgba([100, 116, 100, 255]));
    let beyond = RgbaImage::from_pixel(4, 4, Rgba([100, 100, 117, 255]));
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
            Some((0, 0, 100, 100))
        ),
        Ok(Outcome::Pass)
    );
    assert!(check(&refs, &out, "Board", "view", &actual, None).is_err());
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
    )
    .err()
    .unwrap();
    let diff = out.join("Board/view.diff.png");
    let app = out.join("Board/view.app.png");
    assert!(diff.is_file() && app.is_file(), "{err}");
    assert!(err.contains(&diff.display().to_string()), "{err}");
    Outcome::Pass
}

type Case = (&'static str, fn() -> Outcome);

const CASES: &[Case] = &[
    ("compare::equal_images_pass", equal_images_pass),
    ("compare::block_shifted_8px_fails", block_shifted_8px_fails),
    (
        "compare::ratio_limit_is_1_5_percent",
        ratio_limit_is_1_5_percent,
    ),
    ("compare::channel_tolerance_is_16", channel_tolerance_is_16),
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
];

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
