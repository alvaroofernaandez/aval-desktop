//! Motion tokens: `motion` of design/tokens.json. Under reduced motion every
//! duration is zero: loops stop and the LED keeps its state colour.

use std::time::{Duration, Instant};

use aval_desktop_core::settings;
use gpui::{App, AppContext, Entity, Global, Task};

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

/// The opacity of a pulsing element at `t_ms`; whole without a clock (reduced motion).
pub fn pulse(t_ms: Option<u64>) -> f32 {
    let Some(t) = t_ms else {
        return PULSE_TO;
    };
    let turn = (t % MOTION.pulse.ms) as f32 / MOTION.pulse.ms as f32;
    let wave = (1.0 + (turn * std::f32::consts::TAU).cos()) / 2.0;
    PULSE_FROM + (PULSE_TO - PULSE_FROM) * wave
}

/// Whether a blinking caret is lit at `t_ms`.
/// The `caret` token's `steps(1, end)`: lit for the first half of each period.
pub fn caret_on(t_ms: u64) -> bool {
    t_ms % MOTION.caret.ms < MOTION.caret.ms / 2
}

/// The shared clock ticks about every 33 ms.
pub const TICK_MS: u64 = 33;

/// Toasts and docked panels fade in 120 ms and rise 8 px (Toasts and Settings
/// boards). The Motion board's `appear` is 220 ms and 6 px; the boards disagree
/// and the Toasts board wins (#25). A `fade` token in #9 would replace this.
pub const FADE: Token = token(120, Easing::Linear);
pub const FADE_RISE: f32 = 8.0;

/// An element that stopped being drawn stops the clock after this many ticks.
const IDLE_TICKS: u64 = 2;

/// When the shared clock runs. Time is passed in, so a test needs no timer.
#[derive(Debug, Default)]
pub struct ClockState {
    running: bool,
    t_ms: u64,
    last_touch: u64,
}

impl ClockState {
    /// An animated element was drawn at `now`. True when the caller must start
    /// the tick loop: the clock was stopped and motion is not reduced.
    pub fn touch(&mut self, now: u64, reduce: bool) -> bool {
        if reduce {
            return false;
        }
        self.last_touch = now;
        if self.running {
            return false;
        }
        self.running = true;
        self.t_ms = now;
        true
    }

    /// One tick at `now`. False once nothing was drawn for two ticks: the loop
    /// must end. A stopped clock stays stopped.
    pub fn tick(&mut self, now: u64) -> bool {
        if !self.running {
            return false;
        }
        if now.saturating_sub(self.last_touch) > IDLE_TICKS * TICK_MS {
            self.running = false;
            return false;
        }
        self.t_ms = now;
        true
    }

    pub fn running(&self) -> bool {
        self.running
    }

    /// Milliseconds since the clock's origin, as of the last tick.
    pub fn t_ms(&self) -> u64 {
        self.t_ms
    }
}

/// What the motion settings come to once the OS flag is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Prefs {
    /// `motion.reduce` resolved: nothing animates.
    pub reduce: bool,
    fades: bool,
    cursor_blink: bool,
    logo_animation: bool,
}

impl Prefs {
    pub fn from_settings(m: &settings::Motion, os_flag: bool) -> Self {
        Prefs {
            reduce: settings::reduce_motion(m.reduce, os_flag),
            fades: m.fades,
            cursor_blink: m.cursor_blink,
            logo_animation: m.logo_animation,
        }
    }

    /// How long a toast or panel fades in; zero shows it at once.
    pub fn fade(&self) -> Duration {
        FADE.duration(self.reduce || !self.fades)
    }

    pub fn caret_blinks(&self) -> bool {
        self.cursor_blink && !self.reduce
    }

    pub fn logo_animates(&self) -> bool {
        self.logo_animation && !self.reduce
    }

    /// Applies `m` to the app: the prefs every view reads, and GPUI's own
    /// reduce flag. Called at start and on every change in Settings.
    pub fn apply(m: &settings::Motion, cx: &mut App) {
        let prefs = Prefs::from_settings(m, os_reduce_motion());
        cx.set_reduce_motion(prefs.reduce);
        cx.set_global(prefs);
        cx.refresh_windows();
    }

    /// The prefs in force; the defaults before `apply`.
    pub fn get(cx: &App) -> Prefs {
        cx.try_global::<Prefs>()
            .copied()
            .unwrap_or_else(|| Prefs::from_settings(&settings::Motion::default(), false))
    }
}

impl Global for Prefs {}

/// The one clock the animated elements share. A view that draws something
/// moving calls [`Clock::sample`] each time it draws; the clock ticks only
/// while that goes on.
pub struct Clock {
    state: ClockState,
    origin: Instant,
    task: Option<Task<()>>,
}

struct ClockHandle(Entity<Clock>);

impl Global for ClockHandle {}

impl Clock {
    /// Milliseconds since the clock began, by the executor's clock so a test
    /// can move it.
    fn now_ms(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.origin).as_millis() as u64
    }

    /// The time to draw at, for an element that is being drawn now; `None`
    /// under reduced motion, when the element draws its still frame.
    pub fn sample(cx: &mut App) -> Option<u64> {
        let prefs = Prefs::get(cx);
        if prefs.reduce {
            return None;
        }
        if cx.try_global::<ClockHandle>().is_none() {
            let origin = cx.background_executor().now();
            let clock = cx.new(|_| Clock {
                state: ClockState::default(),
                origin,
                task: None,
            });
            cx.set_global(ClockHandle(clock));
        }
        let clock = cx.global::<ClockHandle>().0.clone();
        let at = cx.background_executor().now();
        clock.update(cx, |clock, cx| {
            let now = clock.now_ms(at);
            if clock.state.touch(now, false) {
                clock.task = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(TICK_MS))
                            .await;
                        let at = cx.background_executor().now();
                        let go = this.update(cx, |clock, cx| {
                            let now = clock.now_ms(at);
                            let go = clock.state.tick(now);
                            if go {
                                cx.refresh_windows();
                            }
                            go
                        });
                        if !go.unwrap_or(false) {
                            break;
                        }
                    }
                }));
            }
        });
        Some(clock.read(cx).state.t_ms())
    }

    /// Whether the tick loop is alive: for tests and the bench.
    pub fn running(cx: &App) -> bool {
        cx.try_global::<ClockHandle>()
            .is_some_and(|h| h.0.read(cx).state.running())
    }
}
