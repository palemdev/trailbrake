//! Who the opponents of a race are.

use math::clamp;
use race::Dice;

/// The shares of the grip that strengths of 0 and 100 stand for.
pub(super) const LEAST_SHARE: f64 = 0.60;
pub(super) const MOST_SHARE: f64 = 1.0;
/// The quickest and the slowest opponent are so much above and below the strength.
pub(super) const SPREAD: f64 = 0.04;

/// The share of the grip of each opponent, for a strength from 0 to 100. They are spread evenly around it, so that there
/// is always somebody to fight, and the seed decides who gets which.
pub fn field_of(strength: f64, count: usize, seed: u64) -> Vec<f64> {
    // A number that isn't one counts as 0.
    let strength = if strength.is_finite() { clamp(strength / 100.0, 0.0, 1.0) } else { 0.0 };
    let middle = math::blend(LEAST_SHARE, MOST_SHARE, strength);
    let last = count.saturating_sub(1).max(1) as f64;
    let mut shares = Vec::with_capacity(count);
    for i in 0..count {
        let place = if count == 1 { 0.0 } else { 1.0 - 2.0 * i as f64 / last };
        shares.push((middle + SPREAD * place).min(MOST_SHARE));
    }
    Dice::new(seed).shuffle(&mut shares);
    shares
}
