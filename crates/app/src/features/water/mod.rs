// board-colours: Water
//! The water reminder's view side (#26): the card with its light drops, the
//! held pill, and the state the window keeps. The schedule itself is
//! `aval_desktop_core::water`.

pub mod drops;
pub mod view;

use std::time::Duration;

use aval_desktop_core::settings;
use aval_desktop_core::water::Scheduler;
use gpui::Rgba;

/// The card plays this long, then it becomes the toast (Water board).
pub const SHOW_MS: u64 = 6_000;

pub fn show_duration() -> Duration {
    Duration::from_millis(SHOW_MS)
}

/// Water colour. Not a token: the Water board draws #7fb4ca on dark and
/// #4d699b on light, so the feature holds them.
pub fn water_color(dark: bool) -> Rgba {
    gpui::rgb(if dark { 0x7fb4ca } else { 0x4d699b })
}

/// What the window keeps for the reminder.
pub struct Water {
    pub settings: settings::Water,
    pub sched: Scheduler,
    /// Quiet hours as minutes since midnight, from `notify.toml`.
    pub dnd: Option<(u16, u16)>,
    /// Minutes since local midnight now; tests replace it.
    pub local_minutes: fn() -> u16,
    /// The card is on screen; `true` for a "Verlo ahora" preview.
    pub card: Option<bool>,
    /// The water toast on screen: its id, and whether it is a preview.
    pub toast: Option<(u64, bool)>,
    /// Counts re-arms and cards, so only the latest timer acts.
    pub epoch: u64,
    /// The executor's time at the first call; the schedule counts from it.
    pub origin: Option<std::time::Instant>,
}

impl Default for Water {
    fn default() -> Self {
        let settings = settings::Water::default();
        Water {
            sched: Scheduler::new(0, settings.interval_min.get()),
            settings,
            dnd: None,
            local_minutes,
            card: None,
            toast: None,
            epoch: 0,
            origin: None,
        }
    }
}

/// Minutes since midnight in the local time zone.
pub fn local_minutes() -> u16 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as libc::time_t;
    // SAFETY: `tm` is plain data that `localtime_r` fills; `secs` outlives the call.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&secs, &mut tm);
        tm
    };
    (tm.tm_hour * 60 + tm.tm_min) as u16
}
