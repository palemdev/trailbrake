//! Where a car that waits may stand again.

use super::field::Field;
use super::race::{speed_along, Race};
use super::MOST_CARS;

/// The race looks back from where the car was last on the road by steps of so many m, up to so far.
const STEP: f64 = 5.0;
const STEPS: usize = 60;
/// No other car's middle is nearer than this in m, and none gets that near within this time in s.
const ROOM: f64 = 8.0;
const TIME: f64 = 4.0;
/// Who has waited for so many ticks takes a place that others come to. There always is one: 15 others each block 4 of
/// the 61 places at most.
const PATIENCE: u64 = 5_000;

impl Race {
    /// The nearest free place, in m since the line at the start of the race.
    pub(super) fn free_place(&self, field: &Field, place: usize, waited: u64) -> Option<f64> {
        let mut others = [(0.0, 0.0); MOST_CARS];
        let mut count = 0;
        for (other, runner) in field.runners.iter().enumerate() {
            if let (true, Some(at)) = (runner.is_on_road && other != place, runner.snapshot.place) {
                others[count] = (at.distance, speed_along(&self.track, &runner.snapshot, at.distance));
                count += 1;
            }
        }
        let is_free = |at: f64| {
            others[..count].iter().all(|&(distance, speed)| {
                let away = self.gates.between(at, distance);
                // From behind it comes with its speed, and from ahead if it goes the wrong way.
                let closing = if away < 0.0 { speed } else { -speed };
                let near = if waited < PATIENCE { closing.max(0.0) * TIME } else { 0.0 };
                away.abs() >= ROOM + near
            })
        };
        let runner = &field.runners[place];
        // Before a gate that it missed, so that it can drive through it.
        let first = runner.good.min(runner.progress.gate_at() - 1.0);
        (0..STEPS + 1).map(|step| first - step as f64 * STEP).find(|&at| is_free(at))
    }
}
