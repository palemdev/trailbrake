//! Roughly how fast a car goes round, for the rubber on the road and the boards before the corners.

use track::parts::Line;
use math::clamp;

/// In m/s^2, on level ground. They suit a light sports car, and only the picture goes by them.
const SIDEWAYS: f64 = 9.5;
const BRAKING: f64 = 9.0;
const PULL: f64 = 5.0;
const GRAVITY: f64 = 9.81;
/// Power by mass in W/kg, and drag by mass and speed squared in 1/m.
const POWER: f64 = 130.0;
const DRAG: f64 = 0.0004;
const FASTEST: f64 = 70.0;
/// A corner gets boards if a car loses this much speed for it in m/s.
const HARD: f64 = 16.0;

pub(super) struct Pace {
    /// How hard a car brakes at each of the line's nodes, 0 to 1.
    braking: Vec<f64>,
    /// About how far to the left of the centreline most cars are, for a scene that doesn't say it, by the asphalt's width there. -1 to 1.
    groove: Vec<f64>,
    /// Where a hard braked corner begins to turn, and to which side: 0 left, 1 right.
    pub corners: Vec<(f64, usize)>,
}

impl Pace {
    pub fn new(line: &Line) -> Pace {
        let count = line.pieces.len();
        let bends: Vec<f64> = (0..count).map(|i| line.frame(i, 0.0).curvature).collect();
        let narrow = averaged(&bends, (18.0 / line.step) as usize);
        let wide = averaged(&averaged(&bends, (70.0 / line.step) as usize), (40.0 / line.step) as usize);
        // Outside before and after a corner, and inside in its middle.
        let groove = (0..count).map(|i| clamp(75.0 * (narrow[i] - 1.1 * wide[i]), -0.62, 0.62)).collect();

        let climbs: Vec<f64> = (0..count).map(|i| line.frame(i, 0.0).climb).collect();
        // Uphill a car stops sooner.
        let braking = |i: usize| BRAKING + GRAVITY * climbs[i];

        let limits: Vec<f64> = narrow.iter().map(|bend| (SIDEWAYS / bend.abs().max(1e-4)).sqrt().min(FASTEST)).collect();
        let mut speeds = limits.clone();
        // Twice round, since the lap has no beginning.
        for i in 0..2 * count {
            let (here, next) = (i % count, (i + 1) % count);
            let speed = speeds[here].max(5.0);
            let gain = (POWER / speed).min(PULL) - DRAG * speed * speed - GRAVITY * climbs[here];
            speeds[next] = speeds[next].min((speed * speed + 2.0 * gain * line.step).max(1.0).sqrt());
        }
        for i in 0..2 * count {
            let next = (2 * count - i) % count;
            let here = (next + count - 1) % count;
            speeds[here] = speeds[here].min((speeds[next] * speeds[next] + 2.0 * braking(here) * line.step).sqrt());
        }
        let falls = |i: usize| {
            let next = speeds[(i + 1) % count];
            (speeds[i % count] * speeds[i % count] - next * next) / (2.0 * braking(i % count) * line.step)
        };
        let shares = averaged(&(0..count).map(|i| clamp(falls(i), 0.0, 1.0)).collect::<Vec<f64>>(), 3);

        let mut corners = Vec::new();
        for i in 0..count {
            // The speed is at its highest here.
            if falls(i) > 0.3 && falls(i + count - 1) <= 0.3 {
                let mut end = i;
                while falls(end) > 0.3 && end < i + count {
                    end += 1;
                }
                if speeds[i] - speeds[end % count] < HARD {
                    continue;
                }
                // The car turns in where the bend has reached a third of what it has at the slowest place.
                let slowest = bends[end % count];
                let mut turn = i;
                while turn < end && bends[turn % count] * slowest < slowest * slowest / 3.0 {
                    turn += 1;
                }
                corners.push((line.wrapped(turn as f64 * line.step), if slowest < 0.0 { 1 } else { 0 }));
            }
        }
        Pace { braking: shares, groove, corners }
    }

    pub fn braking(&self, line: &Line, distance: f64) -> f64 {
        self.braking[line.split(distance).0]
    }

    /// From the centreline in m.
    pub fn groove(&self, line: &Line, distance: f64) -> f64 {
        let (segment, past) = line.split(distance);
        let next = self.groove[(segment + 1) % self.groove.len()];
        let share = math::blend(self.groove[segment], next, past / line.step);
        let width = &line.pieces[segment].width;
        share * width[if share < 0.0 { 1 } else { 0 }].value(past)
    }
}

/// Each value becomes the mean of those up to `reach` before and after it.
fn averaged(values: &[f64], reach: usize) -> Vec<f64> {
    let count = values.len();
    let reach = reach.min((count - 1) / 2);
    let mut averages = Vec::with_capacity(count);
    for i in 0..count {
        let mut sum = 0.0;
        for j in 0..2 * reach + 1 {
            sum += values[(i + j + count - reach) % count];
        }
        averages.push(sum / (2 * reach + 1) as f64);
    }
    averages
}
