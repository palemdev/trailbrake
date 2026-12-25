//! What the opponents know of the other cars: where each was a moment ago.

use math::{clamp, FORWARD};
use race::{Digest, Field};
use tb_types::DT;
use track::Track;

/// How late a person notices what another car does, in ticks.
const LATE: usize = 200;
/// Over so many ticks one sees whether it slows down.
const SPAN: usize = 50;
/// No car slows down more than this in m/s^2, only one that hits something.
const HARDEST: f64 = 11.0;

/// Another car, as it was `LATE` ago and moved on by its speed then, and by how much slower it got.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sight {
    /// Along the track in m, not brought into the lap.
    pub(super) distance: f64,
    pub(super) offset: f64,
    /// Along the track in m/s, below 0 the wrong way.
    pub(super) speed: f64,
    /// Across it in m/s, positive to the left.
    pub(super) aside: f64,
    /// How much slower it gets, in m/s^2, and 0 if it doesn't.
    pub(super) slows: f64,
    /// It doesn't go where it points, so what its driver wants means nothing.
    pub(super) slides: bool,
}

/// Above this speed in m/s, a car slides if its nose points further away from where it goes than by 25 degrees, whose
/// cosine this is.
const SLOWEST: f64 = 3.0;
const POINTS: f64 = 0.906;

/// The last `LATE + SPAN` ticks of all cars.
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
        let mut sights = Sights { count, past: vec![None; count * (LATE + SPAN)], tick: 0 };
        for _ in 0..LATE + SPAN {
            sights.keep(field, track);
        }
        sights
    }

    /// After each tick.
    pub(super) fn keep(&mut self, field: &Field, track: &Track) {
        for (place, runner) in field.runners().iter().enumerate() {
            let now = match runner.place() {
                Some(at) if runner.is_on_road() => {
                    let (centre, velocity) = (track.centre(at.distance), runner.snapshot().body.velocity);
                    let (speed, aside) = (velocity.dot(centre.forward), velocity.dot(centre.left));
                    let nose = runner.snapshot().body.orientation.rotate(FORWARD);
                    let slides = velocity.length() > SLOWEST && nose.dot(velocity) < POINTS * velocity.length();
                    Some(Sight { distance: at.distance, offset: at.offset, speed, aside, slows: 0.0, slides })
                }
                _ => None,
            };
            self.past[self.tick * self.count + place] = now;
        }
        self.tick = (self.tick + 1) % (LATE + SPAN);
    }

    /// `None` if it wasn't on the road then. Whoever has left the road since is still seen for a moment.
    pub(super) fn of(&self, place: usize) -> Option<Sight> {
        let at = |tick: usize| self.past[(self.tick + tick) % (LATE + SPAN) * self.count + place];
        let then = at(SPAN)?;
        let before = at(0).unwrap_or(then);
        let slows = clamp((before.speed - then.speed) / (SPAN as f64 * DT), 0.0, HARDEST);
        let late = LATE as f64 * DT;
        // It has gone on like that since, but nobody brakes until they go backwards.
        let speed = if then.speed > 0.0 { (then.speed - slows * late).max(0.0) } else { then.speed };
        let distance = then.distance + 0.5 * (then.speed + speed) * late;
        Some(Sight { distance, offset: then.offset + then.aside * late, speed, slows, ..then })
    }

    pub(super) fn add_to(&self, digest: &mut Digest) {
        digest.add(self.tick as u64);
        for sight in &self.past {
            match sight {
                Some(Sight { distance, offset, speed, aside, slides, .. }) => {
                    digest.add(2 + *slides as u64);
                    [distance, offset, speed, aside].iter().for_each(|number| digest.add_float(**number));
                }
                None => digest.add(1),
            }
        }
    }
}
