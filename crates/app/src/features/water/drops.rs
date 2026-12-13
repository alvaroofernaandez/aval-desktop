//! The shower of the card: 28 drops, each a pure function of the show's
//! progress, so the same time gives the same picture. Reduced motion has none.

pub const COUNT: usize = 28;
/// Part of the show a drop takes to fall.
const FALL: f32 = 0.3;
/// The last drop starts here, so every one has landed by the end.
const SPREAD: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    /// Fractions of the window: 0 left/top to 1 right/bottom.
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
}

/// The drops in flight at `t` (0 to 1 of the show).
pub fn at(reduce: bool, t: f32) -> Vec<Drop> {
    if reduce {
        return Vec::new();
    }
    let t = t.clamp(0., 1.);
    (0..COUNT)
        .filter_map(|i| {
            let start = SPREAD * i as f32 / COUNT as f32;
            let p = (t - start) / FALL;
            (0.0..=1.0).contains(&p).then(|| Drop {
                x: ((i * 37 + 11) % 100) as f32 / 100.,
                y: p * p,
                alpha: 1. - p * 0.5,
            })
        })
        .collect()
}
