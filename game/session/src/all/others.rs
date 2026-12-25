//! The cars besides the player's. This is plain data, which doesn't say who drives them or where they are worked out.

use tb_types::Snapshot;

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
}

/// Of the last two ticks. Each turn overwrites the older one, so that this takes no memory while cars drive.
pub(super) struct Others {
    previous: Vec<Seen>,
    latest: Vec<Seen>,
}

impl Others {
    /// With room for this many.
    pub(super) fn new(most: usize) -> Others {
        Others { previous: Vec::with_capacity(most), latest: Vec::with_capacity(most) }
    }

    /// `see` puts the cars of the next tick in place of what is in the list.
    pub(super) fn publish(&mut self, see: impl FnOnce(&mut Vec<Seen>)) {
        std::mem::swap(&mut self.previous, &mut self.latest);
        see(&mut self.latest);
    }

    /// Those that are there now, in place of what is in `cars`. All their epochs count from `epochs` on.
    pub(super) fn give(&self, cars: &mut Vec<OtherCar>, epochs: u64) {
        cars.clear();
        for seen in &self.latest {
            if !seen.is_there {
                continue;
            }
            // One that was away has nothing to come from.
            let before = self.previous.iter().find(|before| before.number == seen.number && before.is_there);
            let from = |snapshot: &Snapshot| Snapshot { epoch: snapshot.epoch.wrapping_add(epochs), ..*snapshot };
            cars.push(OtherCar {
                number: seen.number,
                previous: from(&before.unwrap_or(seen).snapshot),
                latest: from(&seen.snapshot),
                solid: seen.solid,
            });
        }
    }
}
