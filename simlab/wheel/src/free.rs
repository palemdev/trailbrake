//! Nobody holds the rim.

use crate::base::{tuning_of, Base, Wheel, HALF_RANGE, USUAL};
use crate::report::Report;
use crate::steering_of;
use math::vec3;
use sim::{Car, State};
use tb_types::{ControlInput, Plane, DT};
use wheel::Tuning;
use wheel_limit::Phase;

const SPEEDS: [f64; 10] = [2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0];
const INERTIAS: [f64; 3] = [0.03, 0.05, 0.10];
const FRICTIONS: [f64; 2] = [0.05, 0.3];

fn rolling(car: &Car, speed: f64) -> State {
    let mut state = sim::standing(car, &Plane::FLAT, math::ZERO, vec3(1.0, 0.0, 0.0));
    state.powertrain.gear = 0;
    state.powertrain.next_gear = 0;
    state.chassis.velocity.x = speed;
    state.powertrain.wheel_spin = [speed / 0.295; 4];
    state
}

/// The rim's angle in rad for a bend of 0.3 g, but at most a quarter turn.
fn bend(car: &Car, speed: f64) -> f64 {
    let push = 0.3 * 9.81;
    let road = 2.35 * push / (speed * speed) + 1.15_f64.to_radians() * 0.3;
    (road / car.chassis.steering_lock * HALF_RANGE).min(std::f64::consts::FRAC_PI_2)
}

struct Release {
    /// Whether the rim still goes back and forth by more than a degree in its last two seconds. A slow way back to the
    /// middle, as at walking pace, isn't that.
    swings: bool,
    /// The highest rate in degrees a second.
    fastest: f64,
    furthest: f64,
    phase: Phase,
}

/// Turns the rim to `angle` within half a second, holds it there for as long again, and lets go.
fn release(car: &Car, base: Base, tuning: Tuning, speed: f64, angle: f64, ticks: usize) -> Release {
    let mut state = rolling(car, speed);
    let mut wheel = Wheel::new(base, tuning, steering_of(car));
    let (mut far, mut back, mut fastest, mut furthest) = ([0.0_f64; 2], [0.0_f64; 2], 0.0_f64, 0.0_f64);
    for tick in 0..1000 + ticks {
        if tick < 1000 {
            wheel.hold(angle * (tick as f64 / 500.0).min(1.0));
        }
        let input = ControlInput { steering: wheel.steering(), ..ControlInput::NONE };
        let force = sim::step(car, &Plane::FLAT, &mut state, &input).map_or(0.0, |feedback| feedback.rack_force);
        wheel.step(force, state.chassis.velocity.length(), 0.0);
        if tick >= 1000 {
            fastest = fastest.max(wheel.device.rate.abs());
            furthest = furthest.max(wheel.device.angle.abs());
        }
        if tick + 1000 == ticks {
            far = [wheel.device.angle; 2];
        } else if tick + 1000 > ticks {
            // The furthest to each side, and how far it has come back from there.
            far = [far[0].max(wheel.device.angle), far[1].min(wheel.device.angle)];
            back = [back[0].max(far[0] - wheel.device.angle), back[1].max(wheel.device.angle - far[1])];
        }
    }
    Release {
        swings: back[0].to_degrees() > 1.0 && back[1].to_degrees() > 1.0,
        fastest: fastest.to_degrees(),
        furthest: furthest.to_degrees(),
        phase: wheel.phase(),
    }
}

/// How many of 60 rims still swing in the eighth second, and how many were locked by mistake.
fn swinging(car: &Car, link: Base, strength: f64, believed: impl Fn(Tuning) -> Tuning) -> (u32, u32) {
    let (mut swinging, mut locked) = (0, 0);
    for inertia in INERTIAS {
        for friction in FRICTIONS {
            for speed in SPEEDS {
                let base = Base { inertia, friction, ..link };
                let tuning = believed(tuning_of(&base, strength));
                // The same bend, for a car's wheel that turns by less.
                let share = tuning.half_range / HALF_RANGE;
                let end = release(car, base, tuning, speed, bend(car, speed) * share, 8000);
                swinging += end.swings as u32;
                locked += (end.phase == Phase::Locked) as u32;
            }
        }
    }
    (swinging, locked)
}

pub fn hands_off(car: &Car, report: &mut Report) {
    report.title("hands off, from 2 to 60 m/s: rims of 60 that still swing after 8 s");
    let quick = USUAL;
    let middling = Base { there: 5, back: 5, every: 2, ..USUAL };
    let slow = Base { there: 10, back: 10, every: 4, ..USUAL };
    // If this check can't find a rim that swings, the others mean nothing.
    let (undamped, wild) = swinging(car, quick, 1.0, |tuning| Tuning { damping: 0.0, ..tuning });
    report.holds("without damping many do, or run wild", undamped + wild >= 20, &format!("{undamped} and {wild}, at least 20"));
    let mut check = |name: &str, link: Base, strength: f64, most: u32, believed: &dyn Fn(Tuning) -> Tuning| {
        let (swinging, locked) = swinging(car, link, strength, believed);
        report.holds(name, swinging <= most && locked == 0, &format!("{swinging}, at most {most}; {locked} locked"));
    };
    let right = |tuning: Tuning| tuning;
    for (delay, link) in [("3 + 3 ms", quick), ("5 + 5 ms", middling)] {
        for (strength, most) in [(1.0, 0), (0.5, 0), (0.4, 0), (0.25, 2)] {
            check(&format!("{delay}, {:.0}%", 100.0 * strength), link, strength, most, &right);
        }
    }
    // The less the car's wheel turns by, the steeper the force. Asked for all of it, it gives what such a range takes.
    // With 5 + 4 ms it is just quick enough for the whole strength, and the first to swing if that limit is too high.
    let just = Base { there: 5, back: 4, ..USUAL };
    for (delay, link, degrees) in [("5 + 5 ms", middling, 360.0_f64), ("5 + 4 ms", just, 540.0), ("10 + 10 ms", slow, 540.0), ("3 + 3 ms", quick, 720.0)] {
        let half_range = (0.5 * degrees).to_radians();
        check(&format!("{delay}, {degrees:.0} degrees, held to less"), link, 1.0, 0, &|tuning| Tuning { half_range, ..tuning });
    }
    // What is quick in the force also comes from the rim itself, and then it could push itself on.
    // With 4 + 4 ms, the base is just quick enough for the most. The slower ones are held to less.
    let barely = Base { there: 4, back: 4, ..USUAL };
    for (delay, link) in [("3 + 3 ms", quick), ("4 + 4 ms", barely), ("5 + 5 ms", middling), ("10 + 10 ms", slow)] {
        for strength in [1.0, 0.25] {
            let name = format!("{delay}, {:.0}%, the strongest bumps", 100.0 * strength);
            check(&name, link, strength, 0, &|tuning| Tuning { road: wheel::ROAD_MOST, ..tuning });
        }
    }
    // A minimum force makes the force steeper near the middle, and the less the car's wheel turns by, the steeper it is already.
    // With the strongest bumps, which the player may add to it. 5% is the least strength that the page offers.
    for (delay, link) in [("3 + 3 ms", quick), ("5 + 5 ms", middling), ("10 + 10 ms", slow)] {
        for (degrees, strength) in [(900.0_f64, 0.15), (540.0, 0.15), (270.0, 0.05)] {
            let name = format!("{delay}, {:.0}%, {degrees:.0} degrees, the most minimum force", 100.0 * strength);
            let half_range = (0.5 * degrees).to_radians();
            check(&name, link, strength, 0, &|tuning| Tuning { half_range, least: wheel::LEAST_MOST, road: wheel::ROAD_MOST, ..tuning });
        }
    }
    // Older wheels tell their angle only every 4 to 16 ms.
    for reports in [4, 8, 16] {
        check(&format!("a report every {reports} ms, 40%"), Base { reports, ..quick }, 0.4, 0, &right);
    }
    // Asked for the whole force, it gives half of it.
    check("10 + 10 ms, held to 50%", slow, 1.0, 0, &right);
    let wrong: [(&str, &dyn Fn(Tuning) -> Tuning); 4] = [
        ("the inertia is half of what it believes", &|t| Tuning { inertia: 2.0 * t.inertia, ..t }),
        ("the inertia is twice what it believes", &|t| Tuning { inertia: 0.5 * t.inertia, ..t }),
        ("the delay is half of what it believes", &|t| Tuning { delay: 2.0 * t.delay, ..t }),
        ("the delay is twice what it believes", &|t| Tuning { delay: 0.5 * t.delay, ..t }),
    ];
    for (name, believed) in wrong {
        check(name, quick, 0.4, 3, believed);
    }
}

pub fn standing(car: &Car, report: &mut Report) {
    report.title("standing");
    let (mut crept, mut slowest) = (0.0_f64, 0.0_f64);
    for link in [USUAL, Base { there: 5, back: 5, every: 2, ..USUAL }, Base { there: 10, back: 10, every: 4, ..USUAL }] {
        for inertia in INERTIAS {
            for friction in FRICTIONS {
                let base = Base { inertia, friction, ..link };
                let mut wheel = Wheel::new(base, tuning_of(&base, 0.4), steering_of(car));
                let mut state = rolling(car, 0.0);
                let mut stopped = 0;
                for tick in 0..4000 {
                    // Left alone for a second, then pushed with 3 N m for a fifth of one.
                    let hands = if (1000..1200).contains(&tick) { 3.0 } else { 0.0 };
                    let input = ControlInput { steering: wheel.steering(), ..ControlInput::NONE };
                    let force = sim::step(car, &Plane::FLAT, &mut state, &input).map_or(0.0, |f| f.rack_force);
                    wheel.step(force, state.chassis.velocity.length(), hands);
                    if tick < 1000 {
                        crept = crept.max(wheel.device.angle.abs().to_degrees());
                    }
                    if tick >= 1200 && wheel.device.rate.abs().to_degrees() > 5.0 {
                        stopped = tick - 1200;
                    }
                }
                slowest = slowest.max(stopped as f64 * DT);
            }
        }
    }
    report.holds("it stays where it is", crept < 0.5, &format!("{crept:.2} degrees in 1 s"));
    report.holds("it comes to rest after a push", slowest <= 0.5, &format!("within {slowest:.2} s"));
}

pub fn turned_round(car: &Car, report: &mut Report) {
    report.title("a device that turns the sign round, let go at 5 degrees");
    // Until a slow device tells of it, the rim goes on gaining speed. 6.4 N m give the lightest one, of 0.03 kg m^2, 12
    // degrees/s in each ms.
    let slower = |reports: usize| 1400.0 + 12.0 * reports as f64;
    let most = wheel::LEAST_MOST;
    let cases = [
        (0.4, 1, 1400.0, 0.0),
        (0.2, 1, 1400.0, 0.0),
        (1.0, 1, 1800.0, 0.0),
        (0.4, 8, slower(8), 0.0),
        (0.4, 16, slower(16), 0.0),
        (0.4, 1, 1400.0, most),
        (0.2, 1, 1400.0, most),
    ];
    for (strength, reports, limit, least) in cases {
        let (mut fastest, mut furthest, mut stopped, mut all) = (0.0_f64, 0.0_f64, 0, 0);
        for delay in [3, 10] {
            for inertia in INERTIAS {
                for friction in FRICTIONS {
                    for speed in [2.0, 10.0, 30.0, 60.0] {
                        let base = Base { inertia, friction, there: delay, back: delay, reports, is_reversed: true, ..USUAL };
                        let end = release(car, base, Tuning { least, ..tuning_of(&base, strength) }, speed, 5_f64.to_radians(), 4000);
                        fastest = fastest.max(end.fastest);
                        furthest = furthest.max(end.furthest);
                        stopped += (end.phase == Phase::Locked || end.furthest < 10.0) as u32;
                        all += 1;
                    }
                }
            }
        }
        let is_met = fastest < limit && (strength != 0.4 || stopped + 2 >= all);
        let detail = format!("{fastest:.0} degrees/s, below {limit:.0}; {stopped} of {all} locked or at rest, {furthest:.0} degrees");
        let with = if least > 0.0 { ", the most minimum force" } else { "" };
        report.holds(&format!("{:.0}%, a report every {reports} ms{with}", 100.0 * strength), is_met, &detail);
    }
}
