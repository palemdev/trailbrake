//! The driver steers by torque, through the rim, instead of telling the car where to steer.

use crate::base::{tuning_of, Base, Wheel, HALF_RANGE, USUAL};
use crate::report::Report;
use crate::steering_of;
use driver::{Course, Driver, Hands, Limits, Origin, Plan, PractisedLine, Station};
use math::clamp;
use sim::{Car, Observer};
use tb_types::{Aids, Lap, SurfaceKind, DT};
use track::{Centre, Track};
use wheel::{Tuning, ROAD_MOST};
use wheel_limit::Phase;

/// Of the driver. They know what they hold, as arms do, and pull towards where the driver wants the rim.
pub struct Arms {
    stiffness: f64,
    damping: f64,
    most: f64,
}

pub const FIRM: Arms = Arms { stiffness: 40.0, damping: 2.5, most: 25.0 };
/// Two hands that let the rim work.
pub const LOOSE: Arms = Arms { stiffness: 12.0, damping: 0.8, most: 12.0 };

pub struct Driven {
    /// In s. `None` if the lap didn't end.
    pub time: Option<f64>,
    pub off_ticks: u32,
    pub worst: f64,
    pub locked: bool,
}

/// `through` is the base, its strength, how strong bumps and kerbs are, and who holds the rim.
pub fn drive(car: &Car, track: &Track, plan: &Plan, limits: &Limits, through: Option<(Base, f64, f64, Arms)>) -> Driven {
    let mut state = sim::standing(car, track, track.info().start, track.info().start_facing);
    let mut observer = Observer::new(car);
    let mut snapshot = observer.begin(car, track, &state);
    let mut driver = Driver::new(limits, &sim::info(car), Hands::QUICK, DT);
    let mut timer = timing::Timer::new(track.info());
    let mut wheel = through.map(|(base, strength, road, arms)| {
        (Wheel::new(base, Tuning { road, ..tuning_of(&base, strength) }, steering_of(car)), arms)
    });
    let mut driven = Driven { time: None, off_ticks: 0, worst: 0.0, locked: false };
    let (mut before, mut laps) = (0, 0);
    for _ in 0..300_000 {
        let mut input = driver.drive(plan, &snapshot);
        input.aids = Aids::ALL;
        if let Some((wheel, arms)) = &mut wheel {
            let goal = input.steering * HALF_RANGE;
            let pull = arms.stiffness * (goal - wheel.device.angle) - arms.damping * wheel.device.rate - wheel.motor();
            input.steering = wheel.steering();
            wheel.step(snapshot.rack_force, snapshot.body.velocity.length(), clamp(pull, -arms.most, arms.most));
            driven.locked |= wheel.phase() == Phase::Locked;
        }
        let Ok(feedback) = sim::step(car, track, &mut state, &input) else { return driven };
        snapshot = observer.after(car, track, &state, &input, &feedback);
        let times = timer.after(&snapshot);
        if let Lap::Timed { ticks, .. } = times.lap {
            if ticks < before {
                laps += 1;
                if laps == 2 {
                    driven.time = times.last.map(|last| last.ticks as f64 * DT);
                    return driven;
                }
            }
            before = ticks;
        }
        if laps == 1 {
            driven.worst = driven.worst.max(driver.error().abs());
            let is_off = |kind: SurfaceKind| !matches!(kind, SurfaceKind::Asphalt | SurfaceKind::Kerb);
            driven.off_ticks += snapshot.wheels.iter().any(|wheel| is_off(wheel.surface)) as u32;
        }
    }
    driven
}

pub fn laps(car: &Car, car_text: &str, report: &mut Report) {
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let track_text = read("content/tracks/falkenbruch.track");
    let track = track::parse_track(&track_text).unwrap();
    let limits = Limits::of(car);
    let course = Course::new(track.info().length, |distance| {
        let Centre { position, forward, left, width_left, width_right, .. } = track.centre(distance);
        Station { distance, position, forward, left, width_left, width_right }
    });
    let line = PractisedLine::read(&read("content/tracks/falkenbruch.roadster.line"), &Origin::of(&track_text, car_text), &course, limits.width);
    let plan = line.unwrap_or_else(|error| panic!("the practised line: {error}")).plan(&course, &limits, 1.0);

    let alone = drive(car, &track, &plan, &limits, None);
    let best = alone.time.unwrap_or(f64::NAN);
    report.title(&format!("a flying lap, {best:.2} s without a wheel"));
    let slow = Base { there: 10, back: 10, every: 4, ..USUAL };
    let weak = Base { most: 4.0, inertia: 0.03, friction: 0.3, there: 8, back: 5, every: 2, ..USUAL };
    let ways = [
        ("firm arms, 40%", USUAL, 0.4, 1.0, FIRM),
        ("firm arms, 100%", USUAL, 1.0, 1.0, FIRM),
        ("loose arms, 40%", USUAL, 0.4, 1.0, LOOSE),
        ("the same with the strongest bumps", USUAL, 0.4, ROAD_MOST, LOOSE),
        ("a slow device", slow, 1.0, 1.0, FIRM),
        ("a weak one with a belt", weak, 1.0, 1.0, FIRM),
    ];
    for (name, base, strength, road, arms) in ways {
        let driven = drive(car, &track, &plan, &limits, Some((base, strength, road, arms)));
        let time = driven.time.unwrap_or(f64::NAN);
        let is_met = (time - best).abs() <= 0.5 && driven.off_ticks == 0;
        let locked = if driven.locked { "; LOCKED on the way" } else { "" };
        let detail = format!("{time:.2} s, {:.2} m off the line, {} ms off the road{locked}", driven.worst, driven.off_ticks);
        report.holds(name, is_met && !driven.locked, &detail);
    }
}
