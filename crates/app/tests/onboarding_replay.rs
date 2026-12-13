#![cfg(target_os = "macos")]
//! The intro plays from its own start, rests on its last frame, and "Repetir" plays it again.

use std::time::Duration;

use aval_desktop::features::onboarding::view::OnboardingView;
use aval_desktop_core::onboarding::Setup;
use aval_desktop_core::settings::{KeyStyle, Theme};
use gpui::TestAppContext;

#[gpui::test]
fn replay_plays_the_intro_again(cx: &mut TestAppContext) {
    let (view, vcx) = cx.add_window_view(|_, _| {
        OnboardingView::new(Setup::new(Theme::Dark, KeyStyle::Standard).with_intro(true))
    });
    vcx.run_until_parked();
    assert!(!view.read_with(vcx, |v, _| v.intro_resting()));

    vcx.executor().advance_clock(Duration::from_secs(10));
    view.update(vcx, |_, cx| cx.notify());
    vcx.run_until_parked();
    assert!(
        view.read_with(vcx, |v, _| v.intro_resting()),
        "rests after the timeline"
    );

    view.update(vcx, |v, cx| v.replay(cx));
    vcx.run_until_parked();
    assert!(view.read_with(vcx, |v, _| v.setup.intro));
    assert!(
        !view.read_with(vcx, |v, _| v.intro_resting()),
        "plays from the start again"
    );
}
