//! The shower of the water card (#26): 28 drops, none under reduced motion.

use aval_desktop::features::water::drops::{COUNT, at};

#[test]
fn reduced_motion_has_no_drops() {
    for t in [0., 0.25, 0.5, 1.] {
        assert!(at(true, t).is_empty(), "t={t}");
    }
}

#[test]
fn the_shower_has_28_drops_that_all_fall() {
    assert_eq!(COUNT, 28);
    let mut starts = std::collections::BTreeSet::new();
    for step in 0..=1000 {
        for d in at(false, step as f32 / 1000.) {
            assert!((0. ..=1.).contains(&d.x) && (0. ..=1.).contains(&d.y));
            starts.insert((d.x * 100.) as u32);
        }
    }
    assert!(at(false, 0.).len() <= 1);
    assert!(!at(false, 0.5).is_empty());
    assert!(at(false, 1.).is_empty(), "all landed");
    assert!(starts.len() > 10, "drops spread across the width");
}

#[test]
fn the_same_time_gives_the_same_drops() {
    assert_eq!(at(false, 0.4), at(false, 0.4));
}
