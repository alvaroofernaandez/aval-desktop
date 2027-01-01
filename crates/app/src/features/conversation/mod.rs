//! The native conversation over `aval acp` (issue #39): views over
//! `aval_desktop_core::conversation`, and the driver that runs the agent. Not
//! built yet: the shell view, helpers.

pub mod activity;
pub mod chip_cards;
pub mod chips;
pub mod command_card;
pub mod context_card;
pub mod driver;
pub mod edit_card;
pub mod markdown;
pub mod new_session;
pub mod notice;
pub mod permission;
pub mod repo;
pub mod session;
pub mod transcript;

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
