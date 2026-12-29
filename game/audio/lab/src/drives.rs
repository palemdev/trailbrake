//! The drives that are recorded.

use crate::stage::{Stage, Take, Verge, FLAT};
use math::{clamp, vec3};
use sim::Car;
use tb_types::{Blow, Road, SurfaceKind, RPM_PER_RAD_S};

pub const NAMES: [&str; 18] = [
    "idle", "gears", "lift", "limiter", "steady", "sweep", "corner", "lockup", "launch", "kerb", "smooth", "ribs", "crash", "pause", "start", "drive", "cruise", "rain",
];

pub fn run(name: &str, car: &Car, take: &mut Take) {
    match name {
        "idle" => idle(car, take),
        "gears" => gears(car, take),
        "lift" => lift(car, take),
        "limiter" => limiter(car, take),
        "steady" => steady(car, take),
        "sweep" => sweep(car, take),
        "corner" => corner(car, take),
        "lockup" => lockup(car, take),
        "launch" => launch(car, take),
        "kerb" => kerb(car, take, 0.008),
        "smooth" => kerb(car, take, 0.0),
        "ribs" => ribs(car, take),
        "crash" => crash(car, take),
        "pause" => pause(car, take),
        "start" => start(car, take),
        "drive" => drive(car, take),
        "cruise" => cruise(car, take),
        "rain" => rain(car, take),
        _ => {}
    }
}

/// Eight seconds, three blips of the throttle, and idling again.
fn idle(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 0.0, 0);
    stage.run(take, 8.0, |_, _| {});
    for blip in [0.35, 0.6, 1.0] {
        stage.run(take, 0.3, |s, _| s.control.throttle = blip);
        stage.run(take, 1.6, |s, _| s.control.throttle = 0.0);
    }
    stage.run(take, 4.0, |_, _| {});
}

/// Shifts up where the car says that it is best.
fn flat_out<R: Road>(stage: &mut Stage<R>, last: i32) {
    stage.control.throttle = 1.0;
    let gear = stage.latest.gear;
    if gear >= 1 && gear < last && !stage.is_shifting() && stage.engine_speed() > stage.car.powertrain.shift_speeds()[gear as usize - 1] {
        stage.shift(1);
    }
}

fn gears(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 0.0, 1);
    stage.run(take, 1.5, |_, _| {});
    stage.run(take, 27.0, |s, t| {
        flat_out(s, 5);
        s.control.throttle = clamp(t / 0.3, 0.0, 1.0);
    });
    stage.run(take, 4.0, |s, _| s.control.throttle = 0.0);
}

/// Off the throttle at high revs, then a little of it, and all of it again.
fn lift(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 30.0, 3);
    stage.run(take, 2.2, |s, _| s.control.throttle = 1.0);
    stage.run(take, 5.0, |s, _| s.control.throttle = 0.0);
    stage.run(take, 2.5, |s, _| s.control.throttle = 0.35);
    stage.run(take, 2.5, |s, _| s.control.throttle = 1.0);
    stage.run(take, 2.0, |s, _| s.control.throttle = 0.0);
}

fn limiter(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 22.0, 2);
    stage.run(take, 4.0, |s, _| s.control.throttle = 1.0);
    stage.run(take, 2.5, |s, _| s.control.throttle = 0.0);
    let mut stage = Stage::new(car, FLAT, 0.0, 0);
    stage.run(take, 2.0, |s, _| s.control.throttle = 1.0);
    stage.run(take, 2.0, |s, _| s.control.throttle = 0.0);
}

/// 4000 rpm in third gear under full load, at a third of it, and off the throttle. The numbers are set by hand.
fn steady(car: &Car, take: &mut Take) {
    let stage = Stage::new(car, FLAT, 24.4, 3);
    for (torque, throttle) in [(202.0, 1.0), (60.0, 0.35), (-30.0, 0.0)] {
        for _ in 0..300 {
            let mut shot = stage.latest;
            shot.engine_speed = 4000.0 / RPM_PER_RAD_S;
            shot.engine_torque = torque;
            shot.control.throttle = throttle;
            take.play(Some(&shot), 1.0 / 60.0);
        }
    }
}

/// In the rain at 0, 50, 100, and 180 km/h, with a pool in the last one, and then through the corner of `corner`.
fn rain(car: &Car, take: &mut Take) {
    take.set_wet(0.5, 1.0);
    for (speed, gear) in [(0.0, 0), (14.0, 2), (28.0, 3), (50.0, 5)] {
        let mut stage = Stage::new(car, FLAT, speed, gear);
        for part in 0..3 {
            take.set_wet(if speed == 50.0 && part == 1 { 2.5 } else { 0.5 }, 1.0);
            stage.run(take, if part == 1 { 0.6 } else { 2.0 }, |s, _| s.hold(speed));
        }
    }
    corner(car, take);
}

/// From 900 to 7500 rpm and back in 40 s: up at full load, down without any. For `orders.py`.
fn sweep(car: &Car, take: &mut Take) {
    let stage = Stage::new(car, FLAT, 1.0, 3);
    for frame in 0..2400 {
        let share = frame as f64 / 1200.0;
        let is_up = share < 1.0;
        let speed = (900.0 + 6600.0 * if is_up { share } else { 2.0 - share }) / RPM_PER_RAD_S;
        let mut shot = stage.latest;
        shot.engine_speed = speed;
        shot.engine_torque = if is_up { car.powertrain.torque.at(speed) } else { -car.powertrain.engine_braking.at(speed) };
        shot.control.throttle = if is_up { 1.0 } else { 0.0 };
        take.play(Some(&shot), 1.0 / 60.0);
    }
}

/// At 80 km/h, slowly from straight ahead to far more steering than the front tyres can use, and back. Then the tail.
fn corner(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 22.0, 3);
    stage.run(take, 14.0, |s, t| {
        s.hold(22.0);
        s.control.steering = 0.50 * clamp(t / 12.0, 0.0, 1.0);
    });
    stage.run(take, 3.0, |s, t| {
        s.hold(22.0);
        s.control.steering = 0.50 * clamp(1.0 - t / 2.0, 0.0, 1.0);
    });
    let mut stage = Stage::new(car, FLAT, 15.0, 2);
    stage.run(take, 6.0, |s, t| {
        // Counters what the tail does.
        let yaw = s.state.chassis.angular_velocity.z;
        s.control.steering = clamp(0.35 * clamp(t, 0.0, 1.0) - 0.45 * (yaw - 0.7).max(0.0), -1.0, 1.0);
        s.control.throttle = if t < 1.5 { 0.3 } else { 0.85 };
    });
}

fn lockup(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 42.0, 4);
    stage.run(take, 1.0, |s, _| s.hold(42.0));
    // Slowly up to the limit, and beyond it.
    stage.run(take, 2.5, |s, t| {
        s.control.throttle = 0.0;
        s.control.brake = 0.60 * clamp(t / 0.2, 0.0, 1.0) + 0.06 * t;
    });
    stage.run(take, 2.5, |s, _| s.control.brake = 1.0);
}

fn launch(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 0.0, 1);
    stage.run(take, 1.0, |_, _| {});
    stage.run(take, 6.0, |s, _| flat_out(s, 3));
    stage.run(take, 1.5, |s, _| s.control.throttle = 0.0);
}

/// Steers so that the middle of the car comes to `offset` to the left.
fn aim<R: Road>(stage: &mut Stage<R>, offset: f64) {
    let chassis = &stage.state.chassis;
    let nose = chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
    let wanted = clamp(0.05 * (offset - chassis.position.y), -0.08, 0.08);
    stage.control.steering = clamp(1.5 * (wanted - nose.y), -0.3, 0.3);
}

/// Four seconds at each of four speeds with the left wheels on ribs, for `check.py ribs`.
fn ribs(car: &Car, take: &mut Take) {
    for (speed, gear) in [(8.0, 1), (18.0, 3), (36.0, 4), (54.0, 6)] {
        let mut stage = Stage::new(car, Verge { edge: 0.3, width: 1.2, beyond: SurfaceKind::Grass, ribs: 0.008 }, speed, gear);
        stage.run(take, 4.0, |s, _| {
            s.hold(speed);
            aim(s, 0.0);
        });
    }
}

/// Over a kerb with two wheels at three speeds, then onto grass and onto gravel.
fn kerb(car: &Car, take: &mut Take, ribs: f64) {
    for speed in [15.0, 28.0, 45.0] {
        let mut stage = Stage::new(car, Verge { edge: 1.5, width: 1.2, beyond: SurfaceKind::Grass, ribs }, speed, 3 + 2 * (speed > 40.0) as usize);
        stage.run(take, 4.0, |s, t| {
            s.hold(speed);
            aim(s, if t < 2.2 { 1.3 } else { 0.0 });
        });
    }
    for beyond in [SurfaceKind::Grass, SurfaceKind::Gravel] {
        let mut stage = Stage::new(car, Verge { edge: 1.5, width: 0.8, beyond, ribs }, 28.0, 3);
        stage.run(take, 5.0, |s, t| {
            s.control.throttle = if t < 1.0 { 0.3 } else { 0.0 };
            aim(s, 6.0);
        });
    }
}

/// Three walls at 3, 10 and 25 m/s. The car loses most of its speed there.
fn crash(car: &Car, take: &mut Take) {
    for speed in [3.0, 10.0, 25.0] {
        let mut stage = Stage::new(car, FLAT, speed + 1.0, if speed > 20.0 { 3 } else { 1 });
        stage.run(take, 1.2, |s, _| s.hold(speed + 1.0));
        stage.latest.last_blow = Some(Blow { tick: stage.latest.tick + 1, speed });
        stage.state.chassis.velocity = stage.state.chassis.velocity * 0.25;
        stage.state.powertrain.wheel_spin = [0.25 * speed / 0.302; 4];
        stage.run(take, 2.3, |s, _| {
            s.control.throttle = 0.0;
            s.control.brake = 0.3;
        });
    }
}

/// Two seconds of driving, a pause, driving, a reset, and driving.
fn pause(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 25.0, 3);
    let begin = stage.state;
    stage.run(take, 2.0, |s, _| s.control.throttle = 0.7);
    take.pause(1.0);
    stage.run(take, 2.0, |s, _| s.control.throttle = 0.7);
    stage.reset(begin);
    stage.run(take, 2.0, |s, _| s.control.throttle = 0.4);
}

fn start(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 0.0, 0);
    stage.state.powertrain.engine_speed = 0.0;
    stage.state.powertrain.is_stalled = true;
    stage.run(take, 0.7, |_, _| {});
    stage.run(take, 0.9, |s, _| s.control.throttle = 0.15);
    stage.run(take, 3.0, |s, _| s.control.throttle = 0.0);
    stage.state.powertrain.engine_speed = 20.0;
    stage.run(take, 1.2, |_, _| {});
}

/// What a lap is like: straights, braking with downshifts, and corners at eight tenths.
fn drive(car: &Car, take: &mut Take) {
    let mut stage = Stage::new(car, FLAT, 20.0, 2);
    for (straight, slow, turn, side) in [(5.0, 20.0, 3.0, 1.0), (7.0, 28.0, 4.0, -1.0), (3.5, 16.0, 2.5, 1.0), (9.0, 24.0, 4.0, 1.0), (4.0, 30.0, 3.0, -1.0)] {
        stage.run(take, straight, |s, t| {
            s.control.brake = 0.0;
            s.control.steering *= 0.995;
            flat_out(s, 6);
            s.control.throttle = clamp(0.4 + t, 0.0, 1.0);
        });
        let mut left = 4.0;
        while stage.speed() > slow && left > 0.0 {
            stage.run(take, 0.05, |s, _| {
                s.control.throttle = 0.0;
                s.control.steering *= 0.99;
                s.control.brake = 0.55;
            });
            shift_down(&mut stage);
            left -= 0.05;
        }
        // 0.85 g, by the steering that a car without slip would need and some more.
        stage.run(take, turn, |s, t| {
            s.hold(slow);
            let curve = 8.6 / (slow * slow);
            let wanted = side * (2.35 * curve + 0.012) * 1.25 / 0.5585;
            s.control.steering = wanted * clamp(t / 0.5, 0.0, 1.0) * clamp((turn - t) / 0.5, 0.0, 1.0);
        });
    }
}

/// While the next gear down stays below 90% of the limit.
fn shift_down<R: Road>(stage: &mut Stage<R>) {
    let gear = stage.latest.gear;
    if gear < 2 || stage.is_shifting() {
        return;
    }
    let ratios = &stage.car.powertrain.gear_ratios;
    let after = stage.speed() / 0.302 * ratios[gear as usize - 2] * stage.car.powertrain.final_ratio;
    if after < 0.86 * stage.car.powertrain.speed_limit {
        stage.shift(-1);
    }
}

/// Half a minute of what lasts longest in an hour: 100, 140 and 180 km/h with little throttle.
fn cruise(car: &Car, take: &mut Take) {
    for (speed, gear) in [(27.8, 4), (38.9, 5), (50.0, 6)] {
        let mut stage = Stage::new(car, FLAT, speed, gear);
        stage.run(take, 10.0, |s, t| {
            s.hold(speed);
            s.control.steering = 0.02 * (0.7 * t).sin();
        });
    }
}
