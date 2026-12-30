//! Other starts for an exercise: the computer's driver drives there first, and that becomes the lead-in.

use crate::racing::{line_of, read};
use approach::{Near, NoWay, Reached, Way, Wish};
use car_file::{Garage, Setup, Value};
use coach::{Exercise, Tyres};
use driver::Origin;
use racecraft::Circuit;
use replay::CarFile;
use sim::Car;
use exercise::Forgotten;
use session::{ExerciseNow, Lesson, NoLesson, Shown};
use std::sync::Arc;
use tb_types::{Aids, Road, KMH_PER_M_S};
use track::Track;

/// Of a piece in m, and as a share of the track. `exercise` refuses others too.
const SHORTEST: f64 = 20.0;
const MOST_ROUND: f64 = 0.75;
const TOO_LONG: &str = "The computer's driver needs more than 90 s from the start to the end, and no exercise is longer.";

/// Why there is no such start.
#[derive(Debug)]
pub enum Unmade {
    Way(NoWay),
    Lesson(NoLesson),
    File(String),
}

/// What it takes, as files and texts.
pub struct Ground {
    pub track: Track,
    pub track_path: String,
    /// The car's file without a setup, and its text with the one that the exercise has.
    pub car_path: String,
    pub car: String,
}

/// What an exercise has if its plan doesn't say it.
pub struct Usual {
    /// The car's file without a setup.
    pub bare_car: String,
    /// The one that the car has, and all that have a name.
    pub setup: Setup,
    pub setups: Vec<Setup>,
    pub aids: Aids,
    pub is_automatic: bool,
    pub has_cold_tyres: bool,
}

/// Such as 51.4 m/s, for an agent.
fn told(speed: f64) -> String {
    format!("{speed:.1} m/s ({:.0} km/h)", speed * KMH_PER_M_S)
}

/// The setup that a plan wants. What it leaves out is as in `usual`. The car's steps are finer than anybody can feel, so a value
/// goes to the nearest one, but no further.
fn setup_of(garage: &Garage, wished: &Setup, usual: &Usual) -> Result<Setup, String> {
    if wished.values.iter().all(|value| value.is_none()) {
        let named = usual.setups.iter().find(|setup| setup.name == wished.name);
        return named.map(|setup| garage.fit(setup)).ok_or_else(|| {
            let names: Vec<&str> = usual.setups.iter().map(|setup| setup.name.as_str()).collect();
            format!("[setup 1] has no values, and there is no setup {}. This car has these: {}.", wished.name, names.join(", "))
        });
    }
    let mut whole = usual.setup.clone();
    whole.name = wished.name.clone();
    for value in Value::ALL {
        let Some(number) = wished.values[value as usize] else { continue };
        let Some(range) = garage.range(value) else { return Err(format!("{} can't be changed on this car.", value.path())) };
        let half = 0.5 * range.step + 1e-6;
        if number < range.least - half || number > range.most + half {
            return Err(format!("{} has to be from {} to {} on this car.", value.path(), range.least, range.most));
        }
        whole.values[value as usize] = Some(number);
    }
    let fitted = garage.fit(&whole);
    let is_near = |value: Value| {
        let step = garage.range(value).map_or(0.0, |range| range.step);
        (garage.value(&fitted, value) - garage.value(&whole, value)).abs() <= 0.5 * step + 1e-6
    };
    if Value::ALL.into_iter().all(is_near) {
        return Ok(fitted);
    }
    let wished = Value::ALL.into_iter().filter(|value| wished.values[*value as usize].is_some());
    let nearest: Vec<String> = wished.map(|value| format!("{} = {}", value.path(), garage.value(&fitted, value))).collect();
    Err(format!("With this setup the car would spin, or it can't be built. The nearest that it may have is {}.", nearest.join(", ")))
}

impl Ground {
    /// The starts that an agent's plan wants: one, or with a range as many of `Exercise::wishes` as can be driven. What can't
    /// be is said in words that help the agent to a better plan.
    pub fn of_plan(mut self, exercise: &Exercise, usual: &Usual, is_wanted: impl Fn() -> bool) -> Result<Vec<Lesson>, String> {
        let coach::Start::Driven { place, gear, end, .. } = &exercise.start else {
            return Err(String::from("this start is a piece of a lap"));
        };
        if let Some(setup) = &exercise.setup {
            let garage = car_file::parse_garage(&usual.bare_car).map_err(|error| error.to_string())?;
            self.car = car_file::with_setup(&usual.bare_car, &setup_of(&garage, setup, usual)?);
        }
        let (car, circuit) = self.circuit().map_err(|reason| format!("{reason:?}"))?;
        let round = circuit.track().info().length;
        if *place >= round || *end >= round {
            return Err(format!("the track is {round:.0} m long, so each place has to be less than that"));
        }
        let length = (end - place).rem_euclid(round);
        if !(SHORTEST..=MOST_ROUND * round).contains(&length) {
            let most = MOST_ROUND * round;
            return Err(format!("the end is {length:.0} m after the start, and it has to be from {SHORTEST:.0} to {most:.0} m"));
        }
        let has_cold_tyres = exercise.tyres.map_or(usual.has_cold_tyres, |tyres| tyres == Tyres::Cold);
        let aids = Aids {
            has_abs: exercise.has_abs.unwrap_or(usual.aids.has_abs),
            has_traction_control: exercise.has_traction_control.unwrap_or(usual.aids.has_traction_control),
        };
        let wish = Wish {
            place: *place,
            offset: 0.0,
            speed: 0.0,
            gear: *gear,
            length,
            treads: if has_cold_tyres { car.cold_tyres() } else { car.new_tyres() },
            aids,
        };
        let near = Near::new(&circuit, &car, &wish, &is_wanted)
            .map_err(|_| String::from("The computer's driver doesn't get round this track with this car."))?;
        let own = near.reached();
        let is_automatic = exercise.is_automatic.unwrap_or(usual.is_automatic);
        let (mut lessons, mut why_not) = (Vec::new(), None);
        for (offset, speed) in exercise.wishes() {
            let wish = Wish { offset: offset.unwrap_or(own.offset), speed: speed.unwrap_or(own.speed), ..wish };
            let made = near.approach(&wish, &is_wanted).map_err(|why| why_no_way(why, &wish, &own)).and_then(|way| {
                self.lesson(&car, &circuit, &way, length, is_automatic).map_err(|why| match why {
                    Unmade::Lesson(NoLesson::Forgotten(Forgotten::TooLong)) => String::from(TOO_LONG),
                    why => format!("That start can't be made: {why:?}"),
                })
            });
            match made {
                Ok(lesson) => lessons.push(lesson),
                Err(why) => why_not = Some(why),
            }
        }
        match why_not {
            Some(why) if lessons.is_empty() => Err(why),
            _ => Ok(lessons),
        }
    }

    /// The start of a piece `from` one place to another, with this speed in m/s and new tyres. The computer's driver, whose drive is the
    /// first ghost, uses only this share of the tyres' grip, on the way there too. It takes some tenths of a second.
    pub fn at_pace(self, (from, to): (f64, f64), speed: f64, share: f64, aids: Aids, is_automatic: bool) -> Result<Lesson, Unmade> {
        let (car, circuit) = self.circuit()?;
        let wish = Wish { place: from, offset: 0.0, speed, gear: None, length: to - from, treads: car.new_tyres(), aids };
        let near = Near::at_pace(&circuit, &car, &wish, share, || true).map_err(Unmade::Way)?;
        // On that driver's own line.
        let wish = Wish { offset: near.reached().offset, ..wish };
        let way = near.approach_in_any_gear(&wish, || true).map_err(Unmade::Way)?;
        self.lesson(&car, &circuit, &way, wish.length, is_automatic)
    }

    fn circuit(&self) -> Result<(Car, Circuit), Unmade> {
        let car = car_file::parse_car(&self.car).map_err(|error| Unmade::File(error.to_string()))?;
        let weather = self.track.weather();
        let car = car.for_weather(weather);
        let track = Arc::new(self.track.clone());
        let practised = || {
            let line = read(&line_of(&self.track_path, &self.car_path)).ok()?;
            let origin = Origin::of(&read(&self.track_path).ok()?, &read(&self.car_path).ok()?);
            Circuit::read(track.clone(), &car, &line, &origin).ok()
        };
        // Nobody has practised in the wet.
        let circuit = if weather.is_wet() { None } else { practised() };
        let circuit = circuit.unwrap_or_else(|| Circuit::unpractised(track.clone(), &car));
        Ok((car, circuit))
    }

    fn lesson(&self, car: &Car, circuit: &Circuit, way: &Way, length: f64, is_automatic: bool) -> Result<Lesson, Unmade> {
        let shown = Shown { state: way.state, inputs: &way.inputs, start: way.start, length, is_automatic };
        Lesson::of_a_show(car.clone(), CarFile::new(&self.car), circuit.track(), &shown).map_err(Unmade::Lesson)
    }

    /// The same starts as those of `before`, which are all of one place, but each faster by so many m/s. Those that can't be
    /// driven are left out, and if there is none, the last reason counts. It takes about a second, or some more if nobody has
    /// practised the car's line.
    pub fn faster(self, before: &[ExerciseNow], by: f64, is_wanted: impl Fn() -> bool) -> Result<Vec<Lesson>, Unmade> {
        let (car, circuit) = self.circuit()?;
        let mut why_not = Unmade::Way(NoWay::GivenUp);
        let mut lessons = Vec::new();
        let wish = |now: &ExerciseNow| Wish {
            place: now.start.place.distance,
            offset: now.start.place.offset,
            speed: now.start.speed + by,
            gear: Some(now.start.gear),
            length: now.length,
            treads: now.start.treads,
            aids: now.aids,
        };
        let Some(first) = before.first().map(wish) else { return Err(why_not) };
        let near = Near::new(&circuit, &car, &first, &is_wanted).map_err(Unmade::Way)?;
        for now in before {
            // They differ by what the car drives in a tick.
            let wish = Wish { place: first.place, treads: first.treads, ..wish(now) };
            // The gear of before may not suit another speed.
            let way = near.approach_in_any_gear(&wish, &is_wanted).map_err(Unmade::Way);
            match way.and_then(|way| self.lesson(&car, &circuit, &way, now.length, now.is_automatic)) {
                Ok(lesson) => lessons.push(lesson),
                Err(why) => why_not = why,
            }
        }
        if lessons.is_empty() { Err(why_not) } else { Ok(lessons) }
    }
}

/// `own` is how the driver is there by itself.
fn why_no_way(why: NoWay, wish: &Wish, own: &Reached) -> String {
    let drives = format!("Its own way there is {} at {:.1} m, in gear {}.", told(own.speed), own.offset, own.gear);
    match why {
        NoWay::NoRoom => format!("The car would be off the road at an offset of {:.1} m. {drives}", wish.offset),
        NoWay::Missed(reached) if wish.gear.is_some_and(|gear| gear != reached.gear) => {
            format!("The car is in gear {} there, and not in the wished one. {drives}", reached.gear)
        }
        NoWay::Missed(reached) => format!(
            "The computer's driver gets there with {} at {:.1} m, and not with {} at {:.1} m. {drives}",
            told(reached.speed),
            reached.offset,
            told(wish.speed),
            wish.offset
        ),
        NoWay::Lost => format!("The computer's driver leaves the road on the way there or before the end. {drives}"),
        NoWay::TooLong => format!("{TOO_LONG} {drives}"),
        NoWay::GivenUp => String::from("Something newer came."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What an agent gets is what it has asked for, or a reason that says what would be possible.
    #[test]
    fn a_setup_is_as_wished_or_refused() {
        let text = include_str!("shipped/gt3.car");
        let garage = car_file::parse_garage(text).unwrap();
        let value = Value::ALL.into_iter().find(|value| garage.range(*value).is_some()).unwrap();
        let (range, own) = (garage.range(value).unwrap(), garage.value(&Setup::new("Standard"), value));
        let with = |name: &str, number: f64| {
            let mut setup = Setup::new(name);
            setup.values[value as usize] = Some(number);
            setup
        };
        let other = Value::ALL.into_iter().rev().find(|value| garage.range(*value).is_some()).unwrap();
        let mut players = Setup::new("Mine");
        let other_step = garage.stepped(&players, other, true).or(garage.stepped(&players, other, false)).unwrap();
        players.values = other_step.values;
        let aids = Aids { has_abs: true, has_traction_control: true };
        let usual = Usual {
            bare_car: String::from(text),
            setup: players.clone(),
            setups: vec![Setup::new("Standard"), players.clone()],
            aids,
            is_automatic: true,
            has_cold_tyres: false,
        };
        let of = |wished: &Setup| setup_of(&garage, wished, &usual);
        // What it leaves out is the player's.
        let next = if own + range.step <= range.most { own + range.step } else { own - range.step };
        let made = of(&with("Try", next)).unwrap();
        assert!((garage.value(&made, value) - next).abs() < 1e-6 && made.values[other as usize] == players.values[other as usize]);
        assert!(of(&Setup::new("Mine")).unwrap().values == players.values);
        assert!(of(&Setup::new("Standard")).unwrap().values.iter().all(|value| value.is_none()));
        let unknown = of(&Setup::new("Yours")).unwrap_err();
        assert!(unknown.contains("Standard, Mine"), "{unknown}");
        for far in [range.least - 2.0 * range.step, range.most + 2.0 * range.step] {
            let why = of(&with("Try", far)).unwrap_err();
            assert!(why.contains(&value.path()) && why.contains(&format!("from {} to {}", range.least, range.most)), "{why}");
        }
        // Each of them is in its range, but such a car spins.
        let mut loose = Setup::new("Loose");
        for (value, number) in [
            (Value::FrontBar, 35000.0),
            (Value::RearBar, 22500.0),
            (Value::CoastRamp, 0.05),
            (Value::BrakeBias, 0.67),
            (Value::RearSpring, 120000.0),
            (Value::FinalRatio, 4.0),
        ] {
            loose.values[value as usize] = Some(number);
        }
        let why = of(&loose).unwrap_err();
        assert!(why.contains("would spin") && why.contains(&Value::FinalRatio.path()), "{why}");
    }
}
