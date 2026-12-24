use super::super::{rumble, Rumbler};
use super::{car, near, snapshot, wheel};
use std::f64::consts::TAU;
use tb_types::{AidsReport, Blow, Fault, Ribs, Snapshot, SurfaceKind, Wheel};

fn felt(snapshot: &Snapshot) -> (f64, f64) {
    Rumbler::new(&car()).strengths(snapshot)
}

/// At 30 m/s, with this much of the grip used at each wheel.
fn using(grip: [f64; 4]) -> Snapshot {
    let mut made = snapshot(30.0);
    for i in 0..4 {
        made.wheels[i].grip_used = grip[i];
    }
    made
}

/// All wheels on `surface`.
fn on(surface: SurfaceKind, speed: f64) -> Snapshot {
    let mut made = snapshot(speed);
    made.wheels = [Wheel { surface, spin: speed / 0.3, ..wheel() }; 4];
    made
}

#[test]
fn normal_driving_is_silent() {
    assert!(felt(&snapshot(60.0)) == (0.0, 0.0));
    assert!(felt(&using([0.94, 0.9, 0.99, 0.95])) == (0.0, 0.0));
}

#[test]
fn the_axles_feel_different() {
    // 1.375 is halfway from 0.95 to 1.8, and 1.75 from 1 to 2.5.
    let (low, high) = felt(&using([0.5, 1.375, 0.5, 0.5]));
    assert!(low == 0.0 && near(high, 0.175));
    let (low, high) = felt(&using([0.5, 0.5, 1.75, 0.5]));
    assert!(near(low, 0.45) && near(high, 0.1));
    // However far the front slides, it stays light.
    let (low, high) = felt(&using([50.0, 50.0, 0.5, 0.5]));
    assert!(low == 0.0 && near(high, 0.35));
}

#[test]
fn a_locked_wheel_is_heavy() {
    let mut locked = using([8.0, 0.5, 0.5, 0.5]);
    locked.wheels[0].slip_ratio = -1.0;
    let (low, high) = felt(&locked);
    assert!(near(low, 0.7) && near(high, 0.35));
    // One that hardly touches the ground counts for less: 460 N are half of 0.4 * 2300.
    locked.wheels[0].load = 460.0;
    assert!(near(felt(&locked).0, 0.35));
}

/// Braking at 30 m/s with a pedal at 0.9, which ABS holds at `cap` at the front left wheel.
fn stopping(cap: f64) -> Snapshot {
    let mut made = snapshot(30.0);
    made.control.brake = 0.9;
    made.aids.brakes[0] = cap;
    made
}

/// Seen once a frame for 2 s: how often the low motor rises, and the most that the high one does.
fn abs_pulses(snapshot: &Snapshot, frames_per_second: f64) -> (u32, f64) {
    let (mut count, mut before, mut most) = (0, 0.0, 0.0_f64);
    for frame in 0..(2.0 * frames_per_second) as u32 {
        let tick = 5000 + (1000.0 * frame as f64 / frames_per_second) as u64;
        let (low, high) = felt(&Snapshot { tick, ..*snapshot });
        assert!(low == 0.0 || low == 0.7);
        if low > before {
            count += 1;
        }
        before = low;
        most = most.max(high);
    }
    (count, most)
}

/// 2000 ticks have 23.8 times 84.
#[test]
fn abs_pulses_at_any_frame_rate() {
    for frames_per_second in [30.0, 45.0, 60.0, 75.0, 144.0, 240.0] {
        let (count, high) = abs_pulses(&stopping(0.5), frames_per_second);
        assert!(count >= 23 && count <= 25 && high == 0.0);
    }
    // A cap that only follows the pedal is no aid at work.
    for cap in [0.885, 0.9, 1.0] {
        assert!(abs_pulses(&stopping(cap), 240.0) == (0, 0.0));
    }
}

/// 5040 and 5082 are 60 and 60.5 times 84.
#[test]
fn abs_ends_with_its_last_tick() {
    let at = |tick: u64, cap: f64| felt(&Snapshot { tick, ..stopping(cap) });
    assert!(at(5040, 0.5) == (0.7, 0.0) && at(5081, 0.5) == (0.7, 0.0) && at(5082, 0.5) == (0.0, 0.0));
    assert!(at(5041, 1.0) == (0.0, 0.0));
    assert!(felt(&Snapshot { tick: 5041, fault: Some(Fault::NotFinite), ..stopping(0.5) }) == (0.0, 0.0));
}

#[test]
fn abs_is_felt_through_gravel() {
    let mut braked = on(SurfaceKind::Gravel, 20.0);
    // The tick has a pause of ABS, and the ground is as strong as at the same tick without it.
    braked.tick = 5082;
    let (low, high) = felt(&braked);
    braked.control.brake = 1.0;
    braked.aids.brakes = [0.4; 4];
    assert!(low > 0.0 && near(felt(&braked).0, 0.5 * low) && near(felt(&braked).1, high));
    braked.tick = 5040;
    assert!(felt(&braked).0 == 0.7);
}

#[test]
fn traction_control_buzzes() {
    let mut made = snapshot(0.0);
    made.control.throttle = 0.8;
    made.aids.throttle = 0.79;
    assert!(felt(&made) == (0.0, 0.0));
    made.aids.throttle = 0.4;
    for tick in 5000..5200 {
        assert!(felt(&Snapshot { tick, ..made }) == (0.0, 0.3));
    }
    // Both at once, with a rear brake that is let go in the middle of a pulse.
    made.tick = 5050;
    made.control.brake = 0.9;
    made.aids.brakes[3] = 0.0;
    made.body = snapshot(30.0).body;
    assert!(felt(&made) == (0.7, 0.3));
}

/// In the pause after a pulse, so that only the wheels are felt.
#[test]
fn a_slip_that_an_aid_holds_is_not_felt_twice() {
    let mut braked = stopping(0.5);
    braked.tick = 5082;
    braked.wheels[0].slip_ratio = -0.5;
    braked.wheels[0].grip_used = 4.0;
    assert!(felt(&braked) == (0.0, 0.0));
    // The same at a wheel that ABS leaves alone, and with ABS off: halfway from 0.25 to 0.75.
    let mut other = braked;
    other.wheels[1] = braked.wheels[0];
    assert!(near(felt(&other).0, 0.35));
    braked.aids = AidsReport::NONE;
    assert!(near(felt(&braked).0, 0.35) && near(felt(&braked).1, 0.35));

    let mut spinning = snapshot(30.0);
    spinning.control.throttle = 1.0;
    spinning.wheels[2].slip_ratio = 1.0;
    spinning.wheels[2].grip_used = 8.0;
    assert!(felt(&spinning) == (0.9, 0.2));
    spinning.aids.throttle = 0.3;
    assert!(felt(&spinning) == (0.0, 0.3));
    // A tail that comes out is the driver's: 0.3 of 0.5 to the side are 0.6 of 2.9167, which is halfway from 1 to 2.5.
    spinning.wheels[2].slip_ratio = 0.4;
    spinning.wheels[2].slip_tangent = -0.3;
    spinning.wheels[2].grip_used = 1.75 / 0.6;
    assert!(near(felt(&spinning).0, 0.45) && near(felt(&spinning).1, 0.3));
}

#[test]
fn it_is_off_at_rest_in_the_air_and_after_a_fault() {
    let mut sliding = using([9.0; 4]);
    for wheel in &mut sliding.wheels {
        wheel.slip_ratio = -1.0;
    }
    let at = |speed: f64| Snapshot { body: snapshot(speed).body, ..sliding };
    assert!(felt(&at(0.0)) == (0.0, 0.0));
    // Halfway from creeping to moving, of the rear's 0.9.
    assert!(near(felt(&at(2.5)).0, 0.45));
    let mut flying = sliding;
    for wheel in &mut flying.wheels {
        *wheel = Wheel { load: 0.0, surface: SurfaceKind::Gravel, ..*wheel };
    }
    assert!(felt(&flying) == (0.0, 0.0));
    assert!(felt(&Snapshot { fault: Some(Fault::NotFinite), ..sliding }) == (0.0, 0.0));
}

/// All wheels on ribs of this height.
fn on_ribs(height: f64, speed: f64) -> Snapshot {
    let mut made = on(SurfaceKind::Kerb, speed);
    for wheel in &mut made.wheels {
        wheel.ribs = Ribs { height, rate: speed / 0.45 };
    }
    made
}

/// How often the low motor rises within a second on a kerb.
fn pulses(speed: f64) -> u32 {
    let mut made = on_ribs(0.008, speed);
    let (mut count, mut before) = (0, 0.0);
    for tick in 0..1000 {
        made.tick = tick;
        for wheel in &mut made.wheels {
            wheel.angle = (wheel.spin * 0.001 * tick as f64) % TAU;
        }
        let (low, _) = felt(&made);
        if low > before + 0.01 {
            count += 1;
        }
        before = low;
    }
    count
}

/// One for each turn of a wheel with a radius of 0.3 m: 6 / (0.3 * 2 pi) = 3.2 per s at 6 m/s, and 6.4 at 12 m/s.
#[test]
fn a_kerb_pulses_by_speed() {
    let (slow, quick) = (pulses(6.0), pulses(12.0));
    assert!((slow == 3 || slow == 4) && (quick == 6 || quick == 7));
    // At 40 m/s there are more than 20 per s, which are one hum of half of the way from 0.2 to 1.
    assert!(near(felt(&on_ribs(0.008, 40.0)).0, 0.3) && pulses(40.0) <= 1);
}

#[test]
fn a_kerb_shakes_by_its_ribs() {
    // The middle of the hum is 0.6 of 0.5. A smooth kerb has a third, and ribs half as high two thirds.
    assert!(near(felt(&on(SurfaceKind::Kerb, 40.0)).0, 0.1) && near(felt(&on_ribs(0.004, 40.0)).0, 0.2));
    assert!(felt(&on_ribs(0.015, 40.0)) == felt(&on_ribs(0.008, 40.0)));
    // However its load swings on them, as long as it stands on them.
    for load in [1.0, 400.0, 2500.0, 9000.0] {
        let mut made = on_ribs(0.008, 40.0);
        for wheel in &mut made.wheels {
            wheel.load = load;
        }
        assert!(felt(&made) == felt(&on_ribs(0.008, 40.0)));
    }
    // Ribs under one rear wheel are felt though the front ones are on a smooth kerb, unless that wheel is in the air.
    let mut mixed = on(SurfaceKind::Kerb, 40.0);
    mixed.wheels[3].ribs = Ribs { height: 0.008, rate: 90.0 };
    assert!(near(felt(&mixed).0, 0.3) && near(felt(&mixed).1, 0.15));
    mixed.wheels[3].load = 0.0;
    assert!(near(felt(&mixed).0, 0.1));
}

#[test]
fn rough_ground_shakes_unevenly() {
    for (kind, most_low, most_high) in [(SurfaceKind::Grass, 0.35, 0.2), (SurfaceKind::Gravel, 0.65, 0.4)] {
        let mut made = on(kind, 20.0);
        let (mut least, mut most, mut sum) = (1.0_f64, 0.0_f64, 0.0);
        for part in 0..200 {
            made.tick = 70 * part;
            let (low, high) = felt(&made);
            assert!(low <= most_low && high <= most_high);
            assert!(felt(&made) == (low, high));
            least = least.min(low / most_low);
            most = most.max(low / most_low);
            sum += low / most_low;
        }
        // From 0.35 to 1, evenly spread, which is 0.675 on average.
        assert!(least >= 0.35 && least < 0.4 && most > 0.95 && sum > 125.0 && sum < 145.0);
        // One wheel shakes 0.6 as much, and half of the speed half as much.
        let four = felt(&made).0;
        for i in 1..4 {
            made.wheels[i].surface = SurfaceKind::Asphalt;
        }
        assert!(near(felt(&made).0, 0.6 * four));
        assert!(near(felt(&Snapshot { body: snapshot(8.0).body, ..made }).0, 0.3 * four));
    }
}

#[test]
fn a_blow_is_a_short_hit() {
    let after = |ticks: u64, speed: f64| {
        let made = snapshot(0.0);
        felt(&Snapshot { last_blow: Some(Blow { tick: made.tick - ticks, speed }), ..made })
    };
    assert!(after(0, 8.0) == (1.0, 1.0) && after(0, 50.0) == (1.0, 1.0));
    assert!(near(after(150, 8.0).0, 0.5) && after(300, 8.0) == (0.0, 0.0) && after(4000, 8.0) == (0.0, 0.0));
    // 4.15 m/s is halfway from 0.3 to 8, and 0.3 + 0.7 / 2 = 0.65.
    assert!(near(after(0, 4.15).0, 0.65));
    // Leaning on a wall isn't a hit.
    assert!(after(0, 0.2) == (0.0, 0.0) && after(0, f64::NAN) == (0.0, 0.0));
}

#[test]
fn the_limiter_is_barely_there() {
    let mut made = snapshot(30.0);
    made.engine_speed = 780.0;
    assert!(felt(&made) == (0.0, 0.0));
    made.control.throttle = 1.0;
    assert!(felt(&made) == (0.0, 0.1));
    // Without the car's data nobody knows where it is.
    assert!(rumble(&made) == (0.0, 0.0));
    made.engine_speed = 740.0;
    assert!(felt(&made) == (0.0, 0.0));
}

#[test]
fn it_works_without_the_car() {
    let (low, high) = rumble(&using([0.5, 0.5, 1.75, 0.5]));
    assert!(near(low, 0.45) && near(high, 0.1));
}

#[test]
fn it_survives_bad_numbers() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300] {
        for kind in [SurfaceKind::Asphalt, SurfaceKind::Kerb, SurfaceKind::Gravel] {
            for case in 0..10 {
                let mut odd = on(kind, 30.0);
                odd.wheels[0].grip_used = 1.5;
                match case {
                    0 => odd.wheels[0].grip_used = bad,
                    1 => odd.body.velocity.x = bad,
                    2 => odd.wheels[2].load = bad,
                    3 => odd.wheels[0].slip_ratio = bad,
                    4 => odd.wheels[0].angle = bad,
                    5 => odd.wheels[0].spin = bad,
                    6 => odd.aids = AidsReport { brakes: [bad; 4], throttle: bad, reference_speed: bad },
                    7 => {
                        odd.control.brake = 1.0;
                        odd.aids.brakes[0] = 0.0;
                        odd.wheels[0].slip_tangent = bad;
                    }
                    8 => odd.wheels[0].ribs = Ribs { height: bad, rate: bad },
                    _ => odd.last_blow = Some(Blow { tick: u64::MAX, speed: bad }),
                }
                let (low, high) = felt(&odd);
                assert!(low >= 0.0 && low <= 1.0 && high >= 0.0 && high <= 1.0);
            }
        }
    }
}
