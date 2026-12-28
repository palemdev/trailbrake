//! The clock for laps and sectors.
//!
//! # The rules
//!
//! The clock is in one of three states. In each tick, the first row that fits counts. "Off" is explained below.
//!
//! | In a tick | `Lap::None` | `Lap::Out` | `Lap::Timed` |
//! |---|---|---|---|
//! | The snapshot has a fault | - | - | The lap is invalid, and its clock stands |
//! | A new epoch, or a tick below the last | - | None | None, without a time |
//! | The car isn't on a place of the track | - | - | The clock goes on |
//! | It is within 0.5 m of where it began | - | | |
//! | It jumps: more than 5 m in the tick | Out | - | Invalid. If it got ahead into a sector where it hadn't been, or over the line, no time either |
//! | It crosses the line forward | A new lap | A new lap | The lap ends, and a new one begins |
//! | It crosses the line backward | Out | - | Invalid, and no time |
//! | It crosses the start of the next sector | Out | - | The next sector |
//! | Anything else | Out | - | The clock goes on |
//!
//! Off spoils a lap in every row but the first two: it is invalid from then on. A new lap is valid, unless the car is
//! off in the tick in which it begins. A hard hit against a wall spoils a lap in the same way.
//!
//! **A time.** A lap that ends is `last`, valid or not, if the car went through every sector in order and never back
//! over the line. Otherwise the lap ends without a trace, and `last` stays. `best` is the least time of a valid lap. A
//! reset, a recovery and a reload keep both. Make a new `Timer` to forget them.
//!
//! # What the rules mean
//!
//! - **The place is the centre of mass,** and the line goes across the whole world: the car may cross it beside the
//!   asphalt, but then it is off.
//! - **Parts of a tick aren't counted.** A lap begins and ends with the first tick at whose end the car is past the
//!   line. So a time is off by less than one tick to either side, laps in a row add up without a gap, and equal places
//!   always give equal times.
//! - **Rolling back counts after 0.5 m,** and going forward at once. A car that rocks on the line, or stands on it
//!   while its place jitters, neither spoils its lap nor begins another.
//! - **Back over the line and forward again** begins a new, valid lap at the last crossing. The short one leaves no
//!   time.
//! - **The wrong way round** is allowed until the car crosses the line backward. It then is before the line, and the
//!   next crossing forward begins a valid lap, however many laps it went backward.
//! - **Going back over the start of a sector** does no harm, since it only costs time. The sector stays the furthest
//!   one, and its time was taken when the car first got there.
//! - **Cutting across the infield** makes the place jump, once the car is nearer to another stretch of the track. A jump
//!   is taken the short way round. Over the line it is no crossing, so no lap begins or ends there. After a lap has lost
//!   its time, `sector` is where the car is.
//! - **Off** is a car that touches the ground, but with no wheel over asphalt or a kerb. One wheel is enough to be on
//!   the track, as in real racing. Wheels in the air count by what is below them, so that lifting one in a corner makes
//!   no difference, and a car that flies isn't judged before it lands. Run-off areas of asphalt are off, since they are
//!   a surface of their own, `SurfaceKind::RunOff`.
//! - **A hard hit** is one in which the body closes on a wall by `HARD_HIT` or more. Nothing on the car breaks, so without
//!   this a wall would be a brake that costs nothing. Brushing one is free, and so is being hit by a car. A car that
//!   another one pushes into a wall loses its lap too, since the clock doesn't know whose fault it was.
//! - **No place for a while,** as on a road without a centreline, stops nothing. When it comes back, the car has either
//!   moved by up to 5 m since, which counts as driven, or has jumped.
//! - **At the start,** the car usually stands before the line and drives its way there as `Lap::Out`. If it stands less
//!   than 0.5 m before the line, the lap begins once it has moved by 0.5 m. If it stands on the line or after it, it
//!   first goes round once.
//! - **Short tracks:** 5 m is at most a quarter of the track, and 0.5 m at most an eighth. A track that is shorter than
//!   8 micrometres, longer than 1,000 km or not a number has no laps, and the state stays `Lap::None`.
//! - **Any number of hours:** ticks are whole and nothing is summed up, so nothing drifts. The same tick twice does
//!   nothing, and ticks that were left out count as time. Whoever leaves some out also misses the hits in them.
//!
//! Distances are rounded to micrometres. The states are in `clock`, which calculates in whole numbers and is proved to
//! keep to the table: see its `specs/Lib.antt`. What this crate adds isn't proved correct: which place a distance is,
//! what is off, what a hard hit is, the sector times and `Pace`.

mod details;
mod pace;
#[cfg(test)]
mod tests;

use crate::clock::{Clock, Course, Sight, Stage};
use details::Record;
use tb_types::{Lap, LapTime, LapTimes, Snapshot, SurfaceKind, TrackInfo};

pub use details::{Details, Splits, SPLITS};
pub use pace::Pace;

/// Distances in the clock are counted in this part of a metre.
const UNITS: f64 = 1e6;
/// In m.
const LONGEST: f64 = 1e6;
/// How far the car may roll back, or move at the start, before it counts, in units.
const SLACK: u64 = 500_000;
/// The most that the car's place can move in a tick, in units. At 100 m/s the car goes 0.1 m. On the inside of a corner
/// its place goes faster than it does, but 50 times only next to the corner's centre.
const REACH: u64 = 5_000_000;

/// How fast the body may close on a wall in m/s without spoiling the lap: 15 km/h.
pub const HARD_HIT: f64 = 15.0 / 3.6;

/// Goes by the ticks and places of snapshots alone, so a replay gives the same times.
#[derive(Clone, Debug)]
pub struct Timer {
    /// `None` on a track that has no laps.
    laps: Option<Laps>,
}

#[derive(Clone, Debug)]
struct Laps {
    clock: Clock,
    record: Record,
    /// Of the track, in m.
    length: f64,
}

impl Timer {
    /// Takes any numbers. It leaves out sector starts that aren't above the one before and inside the lap.
    pub fn new(track: &TrackInfo) -> Timer {
        let length = track.length;
        let units = if length <= LONGEST { units_of(length) } else { 0 };
        let starts: Vec<u64> = track.sector_starts.iter().map(|&start| units_of(start)).collect();
        let laps = Course::new(units, &starts, SLACK, REACH).map(|course| {
            Laps { clock: Clock::new(course), record: Record::new(), length }
        });
        Timer { laps }
    }

    /// Call it for each tick, in order.
    pub fn after(&mut self, snapshot: &Snapshot) -> LapTimes {
        if let Some(laps) = &mut self.laps {
            let (is_off, is_hit) = (is_off(snapshot), snapshot.wall_speed >= HARD_HIT);
            let sight = Sight {
                tick: snapshot.tick,
                epoch: snapshot.epoch,
                place: snapshot.place.and_then(|place| place_of(place.distance, laps.length, laps.clock.course())),
                is_off: is_off || is_hit,
                is_faulted: snapshot.fault.is_some(),
            };
            let news = laps.clock.after(&sight);
            laps.record.after(&laps.clock, news, is_hit && !is_off);
        }
        self.times()
    }

    /// What the last call of `after` gave.
    pub fn times(&self) -> LapTimes {
        let Some(laps) = &self.laps else { return LapTimes { lap: Lap::None, last: None, best: None } };
        let clock = &laps.clock;
        let lap = match clock.stage() {
            Stage::Waiting => Lap::None,
            Stage::Out => Lap::Out,
            Stage::Timed(running) => Lap::Timed {
                ticks: clock.tick() - running.start,
                sector: running.sector as u32,
                is_valid: running.is_valid,
            },
        };
        let last = clock.last().map(|lap| LapTime { ticks: lap.ticks, is_valid: lap.is_valid });
        LapTimes { lap, last, best: clock.best() }
    }

    /// Sector times, whether the lap will have a time at all, and what spoiled it.
    pub fn details(&self) -> Details {
        match &self.laps {
            Some(laps) => laps.record.details(),
            None => Details::NONE,
        }
    }
}

/// The nearest whole number of units, or 0 for what is below 0 or not a number.
fn units_of(distance: f64) -> u64 {
    (distance * UNITS + 0.5) as u64
}

/// In units and below the course's length, or `None` if it isn't on the track.
fn place_of(distance: f64, length: f64, course: &Course) -> Option<u64> {
    // A little outside is the same place once round.
    let inside = if distance < 0.0 {
        distance + length
    } else if distance >= length {
        distance - length
    } else {
        distance
    };
    if inside >= 0.0 && inside <= length {
        // Rounding mustn't take the car over the line.
        Some(units_of(inside).min(course.length() - 1))
    } else {
        None
    }
}

/// The car touches the ground, but no wheel is over the track. Exercises go by the same rule.
pub fn is_off(snapshot: &Snapshot) -> bool {
    let mut is_touching = false;
    for wheel in &snapshot.wheels {
        if matches!(wheel.surface, SurfaceKind::Asphalt | SurfaceKind::Kerb) {
            return false;
        }
        is_touching |= wheel.is_touching();
    }
    is_touching
}
