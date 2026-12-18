//! The native conversation over `aval acp` (issue #39): views over
//! `aval_desktop_core::conversation`. The wiring to a live agent, the new
//! conversation screen and the shell view are not built yet.

pub mod driver;
pub mod notice;
pub mod permission;

use aval_desktop_core::conversation::Led;

use crate::theme::led::LedState;

/// The conversation's derived light as the theme's LED.
pub fn led_state(led: Led) -> LedState {
    match led {
        Led::Idle => LedState::Idle,
        Led::Thinking => LedState::Thinking,
        Led::Tool => LedState::Tool,
        Led::Waiting => LedState::Waiting,
        Led::Done => LedState::Done,
        Led::Error => LedState::Error,
    }
}
