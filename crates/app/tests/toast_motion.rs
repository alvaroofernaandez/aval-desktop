use aval_desktop::features::inbox::toast::{ENTER_MS, ENTER_RISE, enter};

#[test]
fn a_toast_fades_in_and_rises_eight_pixels() {
    assert_eq!(ENTER_MS, 120);
    assert_eq!(enter(false, 0.), (0., ENTER_RISE));
    assert_eq!(enter(false, 1.), (1., 0.));
    let (opacity, rise) = enter(false, 0.5);
    assert!(opacity > 0. && opacity < 1. && rise > 0. && rise < ENTER_RISE);
}

#[test]
fn with_reduced_motion_a_toast_shows_at_once() {
    for t in [0., 0.3, 1.] {
        assert_eq!(enter(true, t), (1., 0.));
    }
}
