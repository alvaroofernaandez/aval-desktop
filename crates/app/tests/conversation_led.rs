use aval_desktop::features::conversation::led_state;
use aval_desktop::theme::led::LedState;
use aval_desktop_core::conversation::Led;

#[test]
fn every_derived_light_has_its_theme_led() {
    let pairs = [
        (Led::Idle, LedState::Idle),
        (Led::Thinking, LedState::Thinking),
        (Led::Tool, LedState::Tool),
        (Led::Waiting, LedState::Waiting),
        (Led::Done, LedState::Done),
        (Led::Error, LedState::Error),
    ];
    for (led, want) in pairs {
        assert_eq!(led_state(led), want);
    }
}
