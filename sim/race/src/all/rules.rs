//! The race's judge, and what it gets to see.

use sim::{Car, Touch};
use stewards::{Build, Ground, Points, Reference, Ride, Seen, Stewards};
use tb_types::{Blow, Snapshot, SurfaceKind, TrackPoint};
use track::Track;

use super::field::{Fate, Runner};
use super::race::{speed_along, Race};

/// How strict a race is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// There is no judge.
    Off,
    /// The judge shows flags, makes cars see-through and says who gained time off the road. Incident points are counted.
    Warnings,
    /// That time also costs seconds in the result, and too many points bring the black flag.
    Penalties,
}

/// What time gained off the road costs, in s: twice as much, rounded up, but at most 5 s more than the gain. It goes by
/// the tenths that the driver is told, so that they can work it out themselves.
pub fn penalty_for(gain: f64) -> u32 {
    let tenths = (gain * 10.0).round().clamp(0.0, 1e6) as u32;
    (2 * tenths).min(tenths + 50).div_ceil(10)
}

/// Slower than this forwards in m/s, a car doesn't slide.
const SLIDES_FROM: f64 = 3.0;

/// Shows each tick of a race to a judge.
pub struct Judged {
    stewards: Stewards,
    /// Who raced before the tick.
    raced: Vec<bool>,
    /// The last blow of each car, against a wall or another car alike.
    last_blows: Vec<Option<Blow>>,
    // Made anew in each tick.
    cars: Vec<Seen>,
    blows: Vec<stewards::Blow>,
}

impl Judged {
    /// `brakes` tells the hardest that a car can brake in m/s^2. Only who drove into whom goes by it.
    /// `reference` is what time gained off the road is compared with besides clean laps, if there is one.
    pub fn new(race: &Race, reference: Option<&Reference>, brakes: impl Fn(&Car) -> f64) -> Judged {
        let build = |car: &Car| Build { length: car.body.nose - car.body.tail, width: car.body.width, brakes: brakes(car) };
        let builds: Vec<Build> = race.cars.iter().map(build).collect();
        let count = builds.len();
        Judged {
            stewards: Stewards::new(race.gates.length, &builds, reference),
            raced: vec![false; count],
            last_blows: vec![None; count],
            cars: vec![Seen::NOWHERE; count],
            // Each pair at most once in a tick.
            blows: Vec::with_capacity(count * count / 2),
        }
    }

    /// Also with rulings on who drove into whom, which no race uses.
    pub fn with_hits(self) -> Judged {
        Judged { stewards: self.stewards.with_hits(), ..self }
    }

    pub fn stewards(&self) -> &Stewards {
        &self.stewards
    }

    /// Before a tick.
    pub fn prepare(&mut self, runners: &[Runner]) {
        for (raced, runner) in self.raced.iter_mut().zip(runners) {
            *raced = runner.fate == Fate::Racing;
        }
    }

    /// After the cars' step. `time` is since the lights went out, and `is_driven` tells whether anybody steers a car.
    pub fn see(
        &mut self,
        track: &Track,
        runners: &[Runner],
        touches: &[Touch],
        time: u64,
        is_driven: impl Fn(usize) -> bool,
    ) {
        self.blows.clear();
        self.blows.extend(touches.iter().map(|touch| stewards::Blow { cars: touch.cars, speed: touch.speed }));
        for (place, runner) in runners.iter().enumerate() {
            let snapshot = &runner.snapshot;
            let (true, Some(TrackPoint { distance, offset, .. })) = (runner.is_on_road, snapshot.place) else {
                self.cars[place] = Seen::NOWHERE;
                continue;
            };
            let own = snapshot.body.orientation.inverse().rotate(snapshot.body.velocity);
            let is_on = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
            let is_blow = snapshot.last_blow.is_some() && snapshot.last_blow != self.last_blows[place];
            self.last_blows[place] = snapshot.last_blow;
            self.cars[place] = Seen {
                is_there: true,
                is_racing: self.raced[place],
                is_driven: is_driven(place),
                epoch: snapshot.epoch,
                metres: runner.progress.metres(),
                distance,
                offset,
                along: speed_along(track, snapshot, distance),
                slide: if own.x.abs() > SLIDES_FROM { (own.y / own.x).abs() } else { 0.0 },
                is_off: snapshot.wheels.iter().any(|wheel| wheel.is_touching())
                    && !snapshot.wheels.iter().any(|wheel| is_on(wheel.surface)),
                is_at_wall: is_blow && !self.blows.iter().any(|blow| blow.cars.contains(&place)),
            };
        }
        self.stewards.see(time, &self.cars, &self.blows);
    }

    /// Over all that the next tick goes by. `raced` and what is made anew come from the field.
    pub(super) fn words(&self) -> impl Iterator<Item = u64> + '_ {
        let blows = self.last_blows.iter().flat_map(|blow| match blow {
            Some(Blow { tick, speed }) => [tick + 1, speed.to_bits()],
            None => [0, 0],
        });
        std::iter::once(self.stewards.hash()).chain(blows)
    }
}

/// Slower than this over the ground in m/s, a car hasn't lost itself, wherever it points.
const LOST_FROM: f64 = 5.0;

/// For so long after the black flag a car may still drive, to get out of the way, in ticks.
pub const BLACK_FLAG: u64 = 10_000;

/// Shows each tick of a race to who counts the points.
pub struct Counted {
    points: Points,
    /// Who raced before the tick.
    raced: Vec<bool>,
    // Made anew in each tick.
    rides: Vec<Ride>,
    blows: Vec<stewards::Blow>,
}

impl Counted {
    pub fn new(race: &Race) -> Counted {
        let count = race.count();
        Counted {
            points: Points::new(count, race.laps()),
            raced: vec![false; count],
            rides: vec![Ride::NOWHERE; count],
            blows: Vec::with_capacity(count * count / 2),
        }
    }

    pub fn points(&self) -> &Points {
        &self.points
    }

    /// Gives a car as many points as end its race.
    #[cfg(test)]
    pub(super) fn fill(&mut self, place: usize, epoch: u64) {
        let mut rides = vec![Ride::NOWHERE; self.rides.len()];
        rides[place] = Ride { counts: true, epoch, wall: 9.0, ..Ride::NOWHERE };
        let mut time = 1;
        while !self.points.is_at_limit(place) {
            self.points.see(time, &rides, &[]);
            time += stewards::TOGETHER;
        }
    }

    /// Before a tick.
    pub fn prepare(&mut self, runners: &[Runner]) {
        for (raced, runner) in self.raced.iter_mut().zip(runners) {
            *raced = runner.fate == Fate::Racing;
        }
    }

    /// After the cars' step. `time` is since the lights went out, and `is_driven` tells whether anybody steers a car.
    pub fn see(&mut self, runners: &[Runner], touches: &[Touch], time: u64, is_driven: impl Fn(usize) -> bool) {
        self.blows.clear();
        self.blows.extend(touches.iter().map(|touch| stewards::Blow { cars: touch.cars, speed: touch.speed }));
        for (place, runner) in runners.iter().enumerate() {
            let counts = self.raced[place] && runner.is_on_road && is_driven(place);
            self.rides[place] = ride_of(&runner.snapshot, counts);
        }
        self.points.see(time, &self.rides, &self.blows);
    }
}

pub(super) fn ride_of(snapshot: &Snapshot, counts: bool) -> Ride {
    let own = snapshot.body.orientation.inverse().rotate(snapshot.body.velocity);
    let speed = (own.x * own.x + own.y * own.y).sqrt();
    let is_on = |kind| matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
    Ride {
        counts,
        epoch: snapshot.epoch,
        wall: snapshot.wall_speed,
        // Half is the cosine of 60 degrees.
        is_lost: speed > LOST_FROM && own.x < 0.5 * speed,
        ground: if snapshot.wheels.iter().any(|wheel| is_on(wheel.surface)) {
            Ground::Road
        } else if snapshot.wheels.iter().any(|wheel| wheel.is_touching()) {
            Ground::Beside
        } else {
            Ground::Air
        },
    }
}
