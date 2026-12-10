//! Motion tokens: `motion` of design/tokens.json. Under reduced motion every
//! duration is zero: loops stop and the LED keeps its state colour.

use std::time::Duration;

use aval_desktop_core::settings::ReduceMotion;

/// CSS timing functions used by the Motion board. A token without one gets CSS's default, `ease`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easing {
    Linear,
    Ease,
    CubicBezier(f32, f32, f32, f32),
    /// `steps(1, end)`: holds the start value until the end.
    StepEnd,
}

impl Easing {
    /// Progress at time `t` in 0..=1.
    pub fn apply(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match *self {
            Easing::Linear => t,
            Easing::Ease => cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Easing::CubicBezier(x1, y1, x2, y2) => cubic_bezier(x1, y1, x2, y2, t),
            Easing::StepEnd => {
                if t < 1.0 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }
}

/// CSS `cubic-bezier`: find the curve parameter whose x is `t` by bisection
/// (x is monotonic because x1 and x2 are in 0..=1), then return its y.
fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let at = |p1: f32, p2: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * p1 + 3.0 * u * s * s * p2 + s * s * s
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..32 {
        let mid = (lo + hi) / 2.0;
        if at(x1, x2, mid) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(y1, y2, (lo + hi) / 2.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Token {
    pub ms: u64,
    pub easing: Easing,
}

impl Token {
    pub fn duration(&self, reduce: bool) -> Duration {
        if reduce {
            Duration::ZERO
        } else {
            Duration::from_millis(self.ms)
        }
    }
}

/// The OS's reduce-motion setting: macOS' accessibility display option; other
/// systems have none this app reads, so false.
#[cfg(target_os = "macos")]
pub fn os_reduce_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
pub fn os_reduce_motion() -> bool {
    false
}

/// Whether motion is reduced: `motion.reduce` decides, `system` follows the OS.
pub fn should_reduce(setting: ReduceMotion, os: bool) -> bool {
    match setting {
        ReduceMotion::System => os,
        ReduceMotion::Always => true,
        ReduceMotion::Never => false,
    }
}

pub struct Motion {
    pub appear: Token,
    pub pop: Token,
    pub spinner: Token,
    pub shimmer: Token,
    pub pulse: Token,
    pub orbit: Token,
    pub answer_line_fade: Token,
    pub caret: Token,
    pub dot_sweep: Token,
}

impl Motion {
    pub fn entries(&self) -> Vec<(&'static str, Token)> {
        vec![
            ("appear", self.appear),
            ("pop", self.pop),
            ("spinner", self.spinner),
            ("shimmer", self.shimmer),
            ("pulse", self.pulse),
            ("orbit", self.orbit),
            ("answerLineFade", self.answer_line_fade),
            ("caret", self.caret),
            ("dotSweep", self.dot_sweep),
        ]
    }
}

const fn token(ms: u64, easing: Easing) -> Token {
    Token { ms, easing }
}

pub const MOTION: Motion = Motion {
    appear: token(220, Easing::CubicBezier(0.22, 1.0, 0.36, 1.0)),
    pop: token(340, Easing::CubicBezier(0.34, 1.3, 0.64, 1.0)),
    spinner: token(800, Easing::Linear),
    shimmer: token(2000, Easing::Linear),
    pulse: token(1400, Easing::Ease),
    orbit: token(2400, Easing::Linear),
    answer_line_fade: token(500, Easing::Ease),
    caret: token(1000, Easing::StepEnd),
    dot_sweep: token(4000, Easing::Ease),
};

/// px an `appear` element rises while it fades in.
pub const APPEAR_RISE: f32 = 6.0;
/// px a `pop` element rises.
pub const POP_RISE: f32 = 12.0;
/// The pulse runs between these opacities.
pub const PULSE_FROM: f32 = 0.35;
pub const PULSE_TO: f32 = 1.0;
