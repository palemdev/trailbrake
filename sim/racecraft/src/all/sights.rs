//! What the opponents know of the other cars: where each was a moment ago.

use race::{Digest, Field};
use tb_types::DT;
use track::Track;

/// How late a person notices what another car does, in ticks.
const LATE: usize = 200;

/// Another car, as it was `LATE` ago and moved on by its speed then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sight {
    /// Along the track in m, not brought into the lap.
    pub(super) distance: f64,
    pub(super) offset: f64,
    /// Along the track in m/s, below 0 the wrong way.
    pub(super) speed: f64,
}

/// The last `LATE` ticks of all cars.
#[derive(Clone, Debug)]
pub(super) struct Sights {
    count: usize,
    /// For each tick, one for each car. `None` is a car that wasn't on the road.
    past: Vec<Option<Sight>>,
    tick: usize,
}

impl Sights {
    /// All have stood there for a while.
    pub(super) fn new(field: &Field, track: &Track) -> Sights {
        let count = field.runners().len();
        let mut sights = Sights { count, past: vec![None; count * LATE], tick: 0 };
        for _ in 0..LATE {
            sights.keep(field, track);
        }
        sights
    }

    /// After each tick.
    pub(super) fn keep(&mut self, field: &Field, track: &Track) {
        for (place, runner) in field.runners().iter().enumerate() {
            let now = match runner.place() {
                Some(at) if runner.is_on_road() => {
                    let speed = runner.snapshot().body.velocity.dot(track.centre(at.distance).forward);
                    Some(Sight { distance: at.distance, offset: at.offset, speed })
                }
                _ => None,
            };
            self.past[self.tick * self.count + place] = now;
        }
        self.tick = (self.tick + 1) % LATE;
    }

    /// `None` if it wasn't on the road then. Whoever has left the road since is still seen for a moment.
    pub(super) fn of(&self, place: usize) -> Option<Sight> {
        let then = self.past[self.tick * self.count + place]?;
        Some(Sight { distance: then.distance + then.speed * LATE as f64 * DT, ..then })
    }

    pub(super) fn add_to(&self, digest: &mut Digest) {
        digest.add(self.tick as u64);
        for sight in &self.past {
            match sight {
                Some(Sight { distance, offset, speed }) => {
                    [distance, offset, speed].iter().for_each(|number| digest.add_float(**number));
                }
                None => digest.add(1),
            }
        }
    }
}
