//! What driving leaves behind: smoke from tyres that slide, dust and bits of earth from beside the road, and dark marks on
//! the asphalt. On a wet road, it is the spray behind each car and nothing else. Only the picture knows of it, and nothing that drives does.
//!
//! It goes by the ticks of the simulation, so that a slow computer and a fast one show the same, and a pause stops it.

mod marks;
mod past;
mod puffs;
#[cfg(test)]
mod tests;

pub use marks::Mark;
pub use puffs::{Kind, Puff, Seen};

use marks::Marks;
use math::FORWARD;
use past::Past;
use puffs::Puffs;
use tb_types::{CarInfo, Snapshot, DT};

/// All that the cars of a drive have left behind.
#[derive(Clone, Debug)]
pub struct Effects {
    /// Of each car that is there, by its number.
    cars: Vec<Past>,
    puffs: Puffs,
    marks: Marks,
    /// Counts the pictures, to notice which cars are gone.
    round: u64,
    /// In seconds of the simulation.
    now: f64,
    /// The first car's number, epoch and tick.
    clock: Option<(usize, u64, u64)>,
    /// They are of a recording, in which somebody goes back and forth and drives over the same places again.
    are_recorded: bool,
}

/// More time than this between two pictures is a leap, in ticks. No smoke lives as long. A server says what the ticks are,
/// so they may be anything.
const LONGEST: u64 = 3000;
/// Nor does any drive ever get here.
const LAST: u64 = u64::MAX / 4;

/// Whether a drive has gone on from one tick to the other.
fn goes_on(last: u64, tick: u64) -> bool {
    tick >= last && tick - last <= LONGEST && tick <= LAST
}

/// A car that may leave something behind.
#[derive(Clone, Copy, Debug)]
pub struct Driven<'a> {
    /// It stays the same as long as the car is there.
    pub number: usize,
    pub car: &'a CarInfo,
    pub latest: &'a Snapshot,
    /// Not a ghost, and not somebody who has no place on the road.
    pub is_solid: bool,
    /// The depth of the water that it drives through, in mm. Water cools the tyres, washes the rubber away and lays the dust.
    pub water: f64,
}

impl Effects {
    pub fn new() -> Effects {
        Effects { cars: Vec::new(), puffs: Puffs::new(), marks: Marks::new(), round: 0, now: 0.0, clock: None, are_recorded: false }
    }

    /// Of a kept drive. A leap in it takes the marks away too, or else they would get darker with each time that it plays.
    pub fn of_recording() -> Effects {
        Effects { are_recorded: true, ..Effects::new() }
    }

    /// Forgets everything, as another track needs.
    pub fn clear(&mut self) {
        *self = Effects { are_recorded: self.are_recorded, ..Effects::new() };
    }

    /// No car has ever been here.
    pub fn is_new(&self) -> bool {
        self.clock.is_none()
    }

    /// What there would be if these cars had come here at 90 km/h with all wheels locked, for pictures without a drive. All are
    /// of the kind of `car`.
    pub fn as_if_braking<'a>(car: &CarInfo, own: &'a Snapshot, others: impl IntoIterator<Item = (usize, &'a Snapshot)>) -> Effects {
        Effects::as_if(|now, tick, before| locked(car, now, tick, before), 0.0, car, own, others)
    }

    /// The same, or if there is water of this depth in mm, what there would be if they had come through it at 180 km/h.
    pub fn as_if_driven<'a>(water: f64, car: &CarInfo, own: &'a Snapshot, others: impl IntoIterator<Item = (usize, &'a Snapshot)>) -> Effects {
        if !(water > 0.0) {
            return Effects::as_if_braking(car, own, others);
        }
        Effects::as_if(|now, tick, before| coming(now, 50.0, tick, before), water, car, own, others)
    }

    fn as_if<'a>(
        then: impl Fn(&Snapshot, u64, u64) -> Snapshot,
        water: f64,
        car: &CarInfo,
        own: &'a Snapshot,
        others: impl IntoIterator<Item = (usize, &'a Snapshot)>,
    ) -> Effects {
        const TICKS: u64 = 2400;
        const STEP: u64 = 16;
        let cars: Vec<(usize, Snapshot)> = std::iter::once((usize::MAX, own)).chain(others).map(|(number, car)| (number, *car)).collect();
        let mut effects = Effects::new();
        for tick in (0..=TICKS).step_by(STEP as usize) {
            let then: Vec<(usize, Snapshot)> = cars.iter().map(|(number, now)| (*number, then(now, tick, TICKS - tick))).collect();
            effects.go_on(then.iter().map(|(number, latest)| Driven { number: *number, car, latest, is_solid: true, water }));
        }
        effects
    }

    /// Goes on to these snapshots. The first car is the one whose ticks count as the time, and it says when the drive begins
    /// anew: then the smoke is gone, but the marks stay on the road, unless
    /// they are of a recording.
    pub fn go_on<'a>(&mut self, cars: impl IntoIterator<Item = Driven<'a>>) {
        self.round += 1;
        let mut is_first = true;
        for driven in cars {
            let Snapshot { epoch, tick, .. } = *driven.latest;
            if is_first {
                is_first = false;
                match self.clock {
                    // Somebody else is in the middle of the picture now.
                    Some((number, _, _)) if number != driven.number => {}
                    Some((_, before, last)) if before == epoch && goes_on(last, tick) => self.now += (tick - last) as f64 * DT,
                    Some(_) => {
                        self.puffs.clear();
                        if self.are_recorded {
                            self.marks = Marks::new();
                        }
                    }
                    None => {}
                }
                self.clock = Some((driven.number, epoch, tick));
            }
            let at = match self.cars.iter().position(|past| past.number == driven.number) {
                Some(at) => at,
                None => {
                    self.cars.push(Past::new(driven.number));
                    self.cars.len() - 1
                }
            };
            self.cars[at].go_on(&driven, self.round, self.now, &mut self.puffs, &mut self.marks);
        }
        let round = self.round;
        self.cars.retain(|past| past.round == round);
        self.puffs.forget(self.now);
    }

    /// Smoke, dust and spray as they are now.
    pub fn puffs(&self) -> impl Iterator<Item = Seen> + '_ {
        self.puffs.seen(self.now)
    }

    pub fn marks(&self) -> &[Mark] {
        self.marks.all()
    }
}

/// The car as it was so many ticks `before`, on its way at this speed to where it stands now.
fn coming(now: &Snapshot, speed: f64, tick: u64, before: u64) -> Snapshot {
    let mut then = Snapshot { tick, epoch: 0, ..*now };
    then.body.velocity = then.body.orientation.rotate(FORWARD) * speed;
    then.body.position = then.body.position - then.body.velocity * (before as f64 * DT);
    then
}

fn locked(car: &CarInfo, now: &Snapshot, tick: u64, before: u64) -> Snapshot {
    let mut then = coming(now, 25.0, tick, before);
    for i in 0..4 {
        let load = car.axle_of(i).load_at_rest;
        let wheel = &mut then.wheels[i];
        (wheel.spin, wheel.slip_ratio, wheel.slip_tangent, wheel.grip_used, wheel.load) = (0.0, -1.0, 0.0, 8.0, load);
    }
    then
}
