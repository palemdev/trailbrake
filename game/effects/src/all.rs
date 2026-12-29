//! What driving leaves behind: smoke from tyres that slide, dust and bits of earth from beside the road, and dark marks on
//! the asphalt. Only the picture knows of it, and nothing that drives does.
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
}

/// A car that may leave something behind.
#[derive(Clone, Copy, Debug)]
pub struct Driven<'a> {
    /// It stays the same as long as the car is there.
    pub number: usize,
    pub latest: &'a Snapshot,
    /// Not a ghost, and not somebody who has no place on the road.
    pub is_solid: bool,
}

impl Effects {
    pub fn new() -> Effects {
        Effects { cars: Vec::new(), puffs: Puffs::new(), marks: Marks::new(), round: 0, now: 0.0, clock: None }
    }

    /// Forgets everything, as another track needs.
    pub fn clear(&mut self) {
        *self = Effects::new();
    }

    /// What there would be if these cars had come here at 90 km/h with all wheels locked, for pictures without a drive.
    pub fn as_if_braking<'a>(car: &CarInfo, own: &'a Snapshot, others: impl IntoIterator<Item = (usize, &'a Snapshot)>) -> Effects {
        const TICKS: u64 = 2400;
        const STEP: u64 = 16;
        let cars: Vec<(usize, Snapshot)> = std::iter::once((usize::MAX, own)).chain(others).map(|(number, car)| (number, *car)).collect();
        let mut effects = Effects::new();
        for tick in (0..=TICKS).step_by(STEP as usize) {
            let then: Vec<(usize, Snapshot)> = cars.iter().map(|(number, now)| (*number, locked(car, now, tick, TICKS - tick))).collect();
            effects.go_on(car, then.iter().map(|(number, latest)| Driven { number: *number, latest, is_solid: true }));
        }
        effects
    }

    /// Goes on to these snapshots. The first car is the one whose ticks count as the time, and it says when the drive begins
    /// anew: then the smoke is gone, but the marks stay on the road. All cars are of the kind of `car`.
    pub fn go_on<'a>(&mut self, car: &CarInfo, cars: impl IntoIterator<Item = Driven<'a>>) {
        self.round += 1;
        let mut is_first = true;
        for driven in cars {
            let Snapshot { epoch, tick, .. } = *driven.latest;
            if is_first {
                is_first = false;
                match self.clock {
                    // Somebody else is in the middle of the picture now.
                    Some((number, _, _)) if number != driven.number => {}
                    Some((_, before, last)) if before == epoch && tick >= last => self.now += (tick - last) as f64 * DT,
                    Some(_) => self.puffs.clear(),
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
            self.cars[at].go_on(car, &driven, self.round, self.now, &mut self.puffs, &mut self.marks);
        }
        let round = self.round;
        self.cars.retain(|past| past.round == round);
        self.puffs.forget(self.now);
    }

    /// Smoke and dust as they are now.
    pub fn puffs(&self) -> impl Iterator<Item = Seen> + '_ {
        self.puffs.seen(self.now)
    }

    pub fn marks(&self) -> &[Mark] {
        self.marks.all()
    }
}

/// The car as it was so many ticks `before`, on its way to where it stands now.
fn locked(car: &CarInfo, now: &Snapshot, tick: u64, before: u64) -> Snapshot {
    let mut then = Snapshot { tick, epoch: 0, ..*now };
    then.body.velocity = then.body.orientation.rotate(FORWARD) * 25.0;
    then.body.position = then.body.position - then.body.velocity * (before as f64 * DT);
    for i in 0..4 {
        let load = car.axle_of(i).load_at_rest;
        let wheel = &mut then.wheels[i];
        (wheel.spin, wheel.slip_ratio, wheel.slip_tangent, wheel.grip_used, wheel.load) = (0.0, -1.0, 0.0, 8.0, load);
    }
    then
}
