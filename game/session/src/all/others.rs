//! The cars besides the player's. This is plain data, which doesn't say who drives them or where they are worked out.

use std::collections::VecDeque;

use tb_types::{LapTimes, Snapshot};
use timing::Details;

use super::clock::KEPT;

/// Another car, for the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OtherCar {
    /// It stays the same as long as the car is there. The place in the list means nothing, since cars come and go.
    pub number: usize,
    /// From the same ticks as the player's, so the same share goes with them. Its epochs are its own: across two of them,
    /// the car is at `latest`.
    pub previous: Snapshot,
    pub latest: Snapshot,
    /// From 0, where one doesn't see it, to 1.
    pub solid: f64,
    /// `None` if nobody times it here.
    pub laps: Option<LapTimes>,
    /// The same for its sectors.
    pub details: Option<Details>,
}

/// The same after one tick.
#[derive(Clone, Copy)]
pub(super) struct Seen {
    pub(super) number: usize,
    /// Off the road, nobody sees it.
    pub(super) is_there: bool,
    pub(super) snapshot: Snapshot,
    /// As in `OtherCar`.
    pub(super) solid: f64,
    pub(super) laps: Option<LapTimes>,
    pub(super) details: Option<Details>,
}

/// Of the last ticks, the latest one first. Each turn overwrites the oldest one, so that this takes no memory while cars drive.
pub(super) struct Others {
    ticks: VecDeque<Vec<Seen>>,
}

impl Others {
    /// With room for this many.
    pub(super) fn new(most: usize) -> Others {
        Others { ticks: (0..KEPT).map(|_| Vec::with_capacity(most)).collect() }
    }

    /// `see` puts the cars of the next tick in place of what is in the list.
    pub(super) fn publish(&mut self, see: impl FnOnce(&mut Vec<Seen>)) {
        let mut next = self.ticks.pop_back().unwrap_or_default();
        see(&mut next);
        self.ticks.push_front(next);
    }

    /// Those that were there `back` ticks ago, in place of what is in `cars`. All their epochs count from `epochs` on.
    pub(super) fn give(&self, back: usize, cars: &mut Vec<OtherCar>, epochs: u64) {
        cars.clear();
        let Some(latest) = self.ticks.get(back) else { return };
        for seen in latest {
            if !seen.is_there {
                continue;
            }
            // One that was away has nothing to come from.
            let before = self.ticks.get(back + 1).and_then(|ticks| ticks.iter().find(|before| before.number == seen.number && before.is_there));
            let from = |snapshot: &Snapshot| Snapshot { epoch: snapshot.epoch.wrapping_add(epochs), ..*snapshot };
            cars.push(OtherCar {
                number: seen.number,
                previous: from(&before.unwrap_or(seen).snapshot),
                latest: from(&seen.snapshot),
                solid: seen.solid,
                laps: seen.laps,
                details: seen.details,
            });
        }
    }
}
