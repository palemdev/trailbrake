//! The automatic shifts: from rest to full speed, and with the full brake back to rest.

use crate::bench::{Bench, KMH};
use crate::driver::moved;
use crate::report::Report;
use crate::road::{weather, TestRoad, GRASS, GRAVEL};
use sim::Car;
use tb_types::{Aids, Source};

/// When the driver goes from the throttle to the brake, in s.
const BRAKES: f64 = 40.0;
/// A shift that takes back the one before it within so many seconds is one too many, unless the driver has changed from
/// one pedal to the other.
const SOON: f64 = 3.0;

struct Drive {
    /// Seconds from rest to 100 km/h, or infinite.
    to_100: f64,
    fastest: f64,
    highest: i32,
    ups: u32,
    downs: u32,
    taken_back: u32,
    /// At rest, at the end.
    last: i32,
    /// The slowest and the fastest that the engine turned with the throttle pressed, above 60 km/h, as shares of the
    /// limiter's speed.
    revs: (f64, f64),
    has_stopped: bool,
    has_fault: bool,
}

fn drive(car: &Car, road: TestRoad, aids: Aids, throttle: f64) -> Drive {
    let mut bench = Bench::on(car, road, Source::Gamepad, 0.0, 1);
    bench.raw.aids = aids;
    bench.raw.is_automatic = true;
    let mut result = Drive {
        to_100: f64::INFINITY,
        fastest: 0.0,
        highest: 1,
        ups: 0,
        downs: 0,
        taken_back: 0,
        last: 0,
        revs: (f64::INFINITY, 0.0),
        has_stopped: false,
        has_fault: false,
    };
    let (mut before, mut last_way, mut last_at) = (1, 0, 0.0);
    while bench.seconds() < BRAKES + 25.0 && !bench.has_fault {
        let is_braking = bench.seconds() >= BRAKES;
        bench.raw.throttle = moved(bench.raw.throttle, if is_braking { 0.0 } else { throttle });
        bench.raw.brake = moved(bench.raw.brake, if is_braking { 1.0 } else { 0.0 });
        bench.step();
        let (now, speed) = (bench.seconds(), bench.look().speed);
        if speed >= 100.0 * KMH {
            result.to_100 = result.to_100.min(now);
        }
        result.fastest = result.fastest.max(speed);
        let gear = bench.latest.next_gear;
        result.highest = result.highest.max(gear);
        if gear != before {
            let way = gear - before;
            if way > 0 { result.ups += 1 } else { result.downs += 1 }
            let has_changed_pedal = last_at < BRAKES && now >= BRAKES;
            if way * last_way < 0 && now - last_at < SOON && !has_changed_pedal {
                result.taken_back += 1;
            }
            (before, last_way, last_at) = (gear, way, now);
        } else if !is_braking && speed > 60.0 * KMH && bench.latest.gear == gear && now - last_at > 0.5 {
            let share = bench.latest.engine_speed / car.powertrain.speed_limit;
            result.revs = (result.revs.0.min(share), result.revs.1.max(share));
        }
        if is_braking && speed < 0.1 {
            result.has_stopped = true;
        }
    }
    result.last = bench.latest.gear;
    result.has_fault = bench.has_fault;
    result
}

pub fn automatic(car: &Car, report: &mut Report) {
    report.title("gears: automatic shifts, 40 s of throttle from rest, and then the full brake");
    report.line("  drive                 to 100 km/h s  fastest km/h  gear  revs, share of the limit  shifts up  down  taken back");
    // On wet grass, the wheels spin in first gear for the whole drive.
    let is_wet = weather().is_wet();
    for (name, road, aids, throttle, highest) in [
        ("asphalt, aids        ", TestRoad::FLAT, Aids::ALL, 1.0, 6),
        ("asphalt, no aids     ", TestRoad::FLAT, Aids::NONE, 1.0, 6),
        ("asphalt, half a pedal", TestRoad::FLAT, Aids::ALL, 0.5, 4),
        ("grass, aids          ", TestRoad::of(GRASS), Aids::ALL, 1.0, 3),
        ("grass, no aids       ", TestRoad::of(GRASS), Aids::NONE, 1.0, if is_wet { 1 } else { 2 }),
        ("gravel, aids         ", TestRoad::of(GRAVEL), Aids::ALL, 1.0, 2),
        ("gravel, no aids      ", TestRoad::of(GRAVEL), Aids::NONE, 1.0, 2),
        ("15% uphill           ", TestRoad::uphill(0.15), Aids::ALL, 1.0, 3),
        ("30% uphill           ", TestRoad::uphill(0.30), Aids::ALL, 1.0, 2),
    ] {
        let seen = drive(car, road, aids, throttle);
        report.line(&format!(
            "  {name}  {:12.2}  {:12.0}  {:4}  {:12.2} to {:4.2}  {:15}  {:4}  {:10}",
            seen.to_100, seen.fastest / KMH, seen.highest, seen.revs.0, seen.revs.1, seen.ups, seen.downs, seen.taken_back,
        ));
        let name = name.trim_end();
        report.check(!seen.has_fault && seen.taken_back == 0, &format!("{name}: no shift takes back the last one"));
        report.check(seen.highest >= highest, &format!("{name}: it gets to gear {highest}"));
        report.check(seen.has_stopped && seen.last == 1, &format!("{name}: it stops in first gear"));
    }
    // That time is one for a dry road, and the gears are the same.
    if is_wet {
        return;
    }
    let by_itself = drive(car, TestRoad::FLAT, Aids::ALL, 1.0);
    // `simlab` shifts at the best moment and takes 5.56 s.
    report.check(by_itself.to_100 < 5.7, "asphalt: 100 km/h comes as soon as by hand");
}
