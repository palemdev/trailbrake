use super::super::*;
use super::{car, near};
use tb_types::{Aids, CarInfo, ControlInput, GripLeft, RawInput, Source, StickFeel};

const LOCK: f64 = 0.5585;
/// 100 km/h.
const FAST: f64 = 27.777777777777778;
const TICK: f64 = 0.001;
/// More than the quickest rate of the steering takes per tick, and of a pedal.
const STEERING_STEP: f64 = 3.15 * TICK / LOCK;
const PEDAL_STEP: f64 = 12.6 * TICK;

fn raw(source: Source, steering: f64, throttle: f64, brake: f64) -> RawInput {
    RawInput { steering, throttle, brake, source, ..RawInput::NONE }
}

fn stick(steering: f64) -> RawInput {
    raw(Source::Gamepad, steering, 0.0, 0.0)
}

fn mouse(steering: f64) -> RawInput {
    raw(Source::Mouse, steering, 0.0, 0.0)
}

fn key(steering: f64) -> RawInput {
    raw(Source::Keyboard, steering, 0.0, 0.0)
}

fn moved(filter: &mut Filter, raw: &RawInput, motion: &Motion, seconds: f64) -> ControlInput {
    let mut control = filter.step(raw, motion, TICK);
    for _ in 1..(seconds / TICK + 0.5) as u32 {
        control = filter.step(raw, motion, TICK);
    }
    control
}

/// Straight ahead.
fn run(filter: &mut Filter, raw: &RawInput, speed: f64, seconds: f64) -> ControlInput {
    moved(filter, raw, &Motion::straight(speed), seconds)
}

fn fresh() -> Filter {
    Filter::new(&car())
}

/// In a left turn at 12.5 m/s with the tail 20 degrees out, since 12.5 * tan(20) = 4.55. The rear axle moves to the right
/// by (4.55 + 1.105 * yaw_rate) / 12.5, which is more than 2 times the 0.1485 that its tyres hold best at.
fn slide(yaw_rate: f64) -> Motion {
    Motion { forward: 12.5, sideways: -4.55, yaw_rate, braking: 0.0 }
}

fn after(raw: &RawInput, speed: f64, seconds: f64) -> ControlInput {
    run(&mut fresh(), raw, speed, seconds)
}

fn is_in_range(control: &ControlInput) -> bool {
    control.steering >= -1.0
        && control.steering <= 1.0
        && control.throttle >= 0.0
        && control.throttle <= 1.0
        && control.brake >= 0.0
        && control.brake <= 1.0
}

#[test]
fn full_lock_at_walking_speed() {
    for speed in [0.0, 1.5, 3.0, -1.5] {
        for side in [1.0, -1.0] {
            assert!(after(&stick(side), speed, 1.0).steering == side);
            assert!(after(&key(side), speed, 1.5).steering == side);
        }
    }
}

/// The front tyres slip by 0.86 * 0.1669 - 0.438 * 0.1485 = 0.078491 more than the rear ones, and with 2.35 * 9.4 / 27.78^2
/// = 0.0286286 that makes this at 100 km/h. The first drive had 0.10713.
const GRIP: f64 = 0.1071196;
/// 0.3 * 9.4 / 27.78, on top of it for a slide.
const RESERVE: f64 = 0.10152;

#[test]
fn limits_at_100_km_h() {
    assert!(near(after(&key(1.0), FAST, 2.0).steering * LOCK, GRIP));
    assert!(near(after(&stick(1.0), FAST, 2.0).steering * LOCK, GRIP + RESERVE));
    assert!(near(after(&mouse(1.0), FAST, 2.0).steering * LOCK, GRIP + RESERVE));
}

/// A car that holds 13 m/s^2 at rest and 13 + 0.003 * 27.78^2 = 15.315 at this speed is held back later: 2.35 * 15.315 /
/// 27.78^2 + 0.078491 = 0.125128.
#[test]
fn a_car_with_downforce_may_steer_further() {
    let mut filter = Filter::new(&CarInfo { turning_grip: 13.0, turning_grip_by_square: 0.003, ..car() });
    let turned = run(&mut filter, &key(1.0), FAST, 2.0).steering * LOCK;
    assert!((turned - 0.125128).abs() < 1e-4, "{turned}");
}

/// 3 m of wheelbase turn the wheels by 0.65 * 9.4 / 27.78^2 = 0.0079186 rad more, and 8 degrees of lock end at that.
#[test]
fn limits_go_by_the_car() {
    let mut other = car();
    other.front.position += 0.65;
    let mut filter = Filter::new(&other);
    assert!(near(run(&mut filter, &key(1.0), FAST, 2.0).steering * LOCK, GRIP + 0.0079186));
    other.steering_lock = 0.14;
    let mut filter = Filter::new(&other);
    assert!(near(run(&mut filter, &stick(1.0), FAST, 2.0).steering, 1.0));
    assert!(near(run(&mut filter, &key(1.0), FAST, 2.0).steering, (GRIP + 0.0079186) / 0.14));
}

#[test]
fn a_car_with_bad_numbers_does_no_harm() {
    for bad in [f64::NAN, f64::INFINITY, 0.0, -1.0, 1e300] {
        for case in 0..4 {
            let mut odd: CarInfo = car();
            match case {
                0 => odd.steering_lock = bad,
                1 => odd.front.position = bad,
                2 => odd.rear.peak_slip_tangent = bad,
                _ => odd.front.peak_slip_tangent = bad,
            }
            let mut filter = Filter::new(&odd);
            for i in 0..300 {
                let hand = if i < 100 { 1.0 } else { -1.0 };
                assert!(is_in_range(&filter.step(&key(hand), &slide(1.0), 0.01)));
                assert!(is_in_range(&filter.step(&stick(hand), &slide(-1.0), 0.01)));
            }
        }
    }
}

#[test]
fn stick_is_gentle_around_the_centre() {
    // 0.35 * 0.1 + 0.65 * 0.001 of the grip's 0.10713 rad, and next to nothing of the reserve.
    let tenth = after(&stick(0.1), FAST, 1.0).steering * LOCK;
    assert!((tenth - 0.03565 * 0.10713).abs() < 1e-5);
    let mut before = 0.0;
    for i in 1..101 {
        let now = after(&stick(0.01 * i as f64), FAST, 1.0).steering;
        assert!(now > before);
        before = now;
    }
}

#[test]
fn faster_means_less_lock() {
    for source in [Source::Gamepad, Source::Keyboard] {
        let mut before = 2.0;
        for speed in [11.0, 15.0, 20.0, 30.0, 40.0, 60.0, 90.0] {
            let now = after(&raw(source, 1.0, 0.0, 0.0), speed, 3.0).steering;
            assert!(now < before && now * LOCK > 0.0785);
            before = now;
        }
    }
}

#[test]
fn turning_in_takes_its_time() {
    // The grip's angle in 0.4 s and 0.7 s.
    assert!(near(after(&stick(1.0), FAST, 0.1).steering * LOCK, GRIP / 4.0));
    assert!(near(after(&key(1.0), FAST, 0.1).steering * LOCK, GRIP / 7.0));
}

#[test]
fn return_and_countersteer_are_quicker() {
    // 45 km/h, where second gear throws the tail out.
    let speed = 12.5;
    for source in [Source::Gamepad, Source::Keyboard] {
        let (left, right) = (raw(source, 1.0, 0.0, 0.0), raw(source, -1.0, 0.0, 0.0));
        let mut filter = fresh();
        let turned = run(&mut filter, &left, speed, 1.0).steering;
        let mut to_centre = 0;
        while filter.step(&right, &Motion::straight(speed), TICK).steering > 0.0 {
            to_centre += 1;
        }
        // 25 degrees at 180 degrees/s, and less than that with a key.
        assert!(turned > 0.35 && to_centre < 150);
        // From there on at least twice as quick as into a turn.
        let countered = run(&mut filter, &right, speed, 0.1).steering;
        assert!(countered < 2.0 * after(&right, speed, 0.1).steering);
        // Against a slide, 20 degrees within a third of a second.
        let mut filter = fresh();
        run(&mut filter, &left, speed, 1.0);
        assert!(moved(&mut filter, &right, &slide(1.0), 0.33).steering * LOCK < -0.349);
    }
}

/// The second of two bends isn't a slide.
#[test]
fn a_key_turns_into_the_next_bend_like_into_the_first() {
    let mut filter = fresh();
    for side in [1.0, -1.0, 1.0] {
        for _ in 0..3 {
            assert!(near(run(&mut filter, &key(side), FAST, 1.0).steering * LOCK, side * GRIP));
        }
    }
}

/// The front axle goes to the right by (4.55 - 1.245) / 12.5 = 0.2644, and the car turns by more than its grip holds, so 0.6
/// * 0.1669 = 0.10014 come on top.
#[test]
fn a_key_points_the_wheels_to_where_a_slide_goes() {
    let mut filter = fresh();
    run(&mut filter, &key(1.0), 12.5, 1.0);
    assert!(near(moved(&mut filter, &key(-1.0), &slide(1.0), 1.0).steering * LOCK, -0.36454));
    // Once the car stops turning, only the direction counts: 4.55 / 12.5.
    assert!(near(moved(&mut filter, &key(-1.0), &slide(0.0), 0.3).steering * LOCK, -0.364));
    // When the tail comes back quickly, 1 rad/s is again more than the grip holds: (4.55 + 1.245) / 12.5 - 0.10014.
    assert!(near(moved(&mut filter, &key(-1.0), &slide(-1.0), 0.3).steering * LOCK, -0.36346));
    // When it is over, the key is one for a turn. That is 2.35 * 9.4 / 12.5^2 + 0.078491.
    assert!(near(run(&mut filter, &key(-1.0), 12.5, 1.5).steering * LOCK, -0.219867));
}

/// So a driver who does nothing, or the wrong thing, spins.
#[test]
fn a_slide_steers_nothing_by_itself() {
    for source in [Source::Gamepad, Source::Keyboard, Source::Mouse] {
        assert!(moved(&mut fresh(), &raw(source, 0.0, 1.0, 0.0), &slide(1.0), 2.0).steering == 0.0);
    }
    // At 13.302 m/s over the ground: 2.35 * 9.4 / 13.302^2 + 0.078491.
    assert!(near(moved(&mut fresh(), &key(1.0), &slide(0.5), 2.0).steering * LOCK, 0.203327));
}

/// One place of the stick is one angle, also in the second bend, but the reserve waits for a slide or for a second.
#[test]
fn a_flick_of_the_stick_has_no_reserve_at_first() {
    let mut filter = fresh();
    run(&mut filter, &stick(1.0), FAST, 1.5);
    let early = run(&mut filter, &stick(-1.0), FAST, 0.5).steering * LOCK;
    assert!(early < -0.9 * GRIP && early > -1.05 * GRIP);
    assert!(near(run(&mut filter, &stick(-1.0), FAST, 2.0).steering * LOCK, -GRIP - RESERVE));
    let mut filter = fresh();
    moved(&mut filter, &stick(1.0), &Motion::straight(12.5), 1.0);
    // 0.203327 as above, and 0.3 * 9.4 / 13.30235 = 0.211993.
    let against = moved(&mut filter, &stick(-1.0), &slide(1.0), 0.5).steering * LOCK;
    assert!(near(against, -0.203327 - 0.211993));
}

/// At 27.78 m/s the grip holds 9.4 / 27.78 = 0.3384 rad/s. Two times that is half of the way from 1.5 to 2.5, where 0.7 * 0.5
/// is taken off, and only on the way from one side to the other.
#[test]
fn hands_ease_off_in_a_swing() {
    let swinging = Motion { yaw_rate: -0.6768, ..Motion::straight(FAST) };
    let mut filter = fresh();
    assert!(near(moved(&mut filter, &key(-1.0), &swinging, 2.0).steering * LOCK, -GRIP));
    let mut filter = fresh();
    run(&mut filter, &key(1.0), FAST, 1.5);
    assert!(near(moved(&mut filter, &key(-1.0), &swinging, 2.0).steering * LOCK, -0.65 * GRIP));
}

/// Along its straight part: 0.8 * 0.5 + 0.2 * 0.125 = 0.425 of the grip's angle, and 0.5^8 of the reserve.
#[test]
fn a_mouse_steers_evenly_and_has_pedals_like_keys() {
    let half = after(&mouse(0.5), FAST, 1.0).steering * LOCK;
    assert!(near(half, 0.425 * GRIP + RESERVE / 256.0));
    let quarter = after(&raw(Source::Mouse, 0.0, 1.0, 1.0), FAST, 0.25);
    assert!(near(quarter.throttle, 0.5) && near(quarter.brake, 0.5));
}

#[test]
fn a_key_brakes_as_hard_as_the_ground_holds() {
    let pedal = raw(Source::Keyboard, 0.0, 0.0, 1.0);
    let with = |braking: f64| Motion { braking, ..Motion::straight(FAST) };
    let mut filter = fresh();
    let mut steady = |raw: &RawInput, braking: f64, seconds: f64| {
        // No time passes in which the slip gets there.
        filter.step(raw, &with(braking), 0.0);
        moved(&mut filter, raw, &with(braking), seconds).brake
    };
    // At half of what the tyres hold it is the key's own rate, and in the middle between 0.85 and 1 half of that.
    assert!(near(steady(&pedal, 0.5, 0.2), 0.4));
    assert!(near(steady(&pedal, 0.925, 0.1), 0.5));
    // At the limit it stays, and beyond it comes back at up to 6 per s.
    assert!(near(steady(&pedal, 1.0, 0.5), 0.5));
    assert!(near(steady(&pedal, 3.0, 0.05), 0.2));
    // Letting go is quick, also when a wheel is just about to lock.
    assert!(near(steady(&key(0.0), 1.01, 0.02), 0.08));
    assert!(steady(&pedal, 3.0, 0.5) == 0.0);
    // A trigger does what the finger does.
    let trigger = raw(Source::Gamepad, 0.0, 0.0, 0.8);
    assert!(near(moved(&mut fresh(), &trigger, &with(3.0), 0.2).brake, 0.8));
}

/// Of a car whose wheels lock at half of the pedal, and with downforce at 0.6 of it at 50 m/s.
#[test]
fn a_key_brakes_as_far_as_the_car_can() {
    let car = CarInfo { locking_pedal: 0.5, locking_pedal_by_square: 0.00004, ..car() };
    let with = |speed: f64, braking: f64| Motion { braking, ..Motion::straight(speed) };
    let pedal = raw(Source::Keyboard, 0.0, 0.0, 1.0);
    let mut filter = Filter::new(&car);
    assert!(near(moved(&mut filter, &pedal, &with(50.0, 0.5), 1.0).brake, 0.54));
    // As the car slows down, the pedal comes back with the downforce, and quicker when a wheel is about to lock.
    assert!(near(moved(&mut filter, &pedal, &with(25.0, 0.5), 0.1).brake, 0.4725));
    filter.step(&pedal, &with(0.0, 3.0), 0.0);
    assert!(near(moved(&mut filter, &pedal, &with(0.0, 3.0), 0.05).brake, 0.1725));
}

/// The slip changes by 0.008 or 0.02 in a tick of 0.001 s, so in 0.05 s by 0.4 or 1.
#[test]
fn a_key_brakes_for_the_slip_to_come() {
    let pedal = raw(Source::Keyboard, 0.0, 0.0, 1.0);
    let change = |before: f64, after: f64| {
        let with = |braking: f64| Motion { braking, ..Motion::straight(FAST) };
        let mut filter = fresh();
        let start = moved(&mut filter, &pedal, &with(0.0), 0.2).brake;
        filter.step(&pedal, &with(before), 0.0);
        filter.step(&pedal, &with(after), TICK).brake - start
    };
    // It will be 0.517 + 0.4 = 0.917, which is 0.083 / 0.15 of the key's rate.
    assert!(near(change(0.509, 0.517), 0.002 * 0.083 / 0.15));
    // 0.8 + 1 is far too much, and 1.3 - 1 far from it.
    assert!(near(change(0.78, 0.8), -0.006));
    assert!(near(change(1.32, 1.3), 0.002));
}

fn braking(braking: f64) -> Motion {
    Motion { braking, ..Motion::straight(FAST) }
}

/// A brake that is all or nothing, with ABS or without.
fn brake(source: Source, has_abs: bool) -> RawInput {
    RawInput { aids: Aids { has_abs, ..Aids::NONE }, ..raw(source, 0.0, 0.0, 1.0) }
}

/// 4 per s, whatever the slip is, and up again at 6.
#[test]
fn with_abs_a_key_brakes_all_the_way() {
    for source in [Source::Keyboard, Source::Mouse] {
        for slip in [0.0, 0.95, 3.0] {
            let mut filter = fresh();
            assert!(near(moved(&mut filter, &brake(source, true), &braking(slip), 0.125).brake, 0.5));
            assert!(moved(&mut filter, &brake(source, true), &braking(slip), 0.15).brake == 1.0);
            let let_go = RawInput { brake: 0.0, ..brake(source, true) };
            assert!(near(moved(&mut filter, &let_go, &braking(slip), 0.1).brake, 0.4));
        }
    }
}

#[test]
fn switching_abs_does_not_make_the_pedal_jump() {
    let (with, without) = (brake(Source::Keyboard, true), brake(Source::Keyboard, false));
    let mut filter = fresh();
    moved(&mut filter, &with, &braking(0.9), 1.0);
    // Back to 0.9 * 0.735 = 0.6615 at 6 per s, and there it stays.
    assert!(near(filter.step(&without, &braking(0.9), TICK).brake, 1.0 - 0.006));
    assert!(near(moved(&mut filter, &without, &braking(0.9), 0.049).brake, 0.7));
    assert!(near(moved(&mut filter, &without, &braking(0.9), 0.5).brake, 0.6615));
    // On again, it goes on from there at 4 per s.
    assert!(near(moved(&mut filter, &with, &braking(0.9), 0.05).brake, 0.8615));
    // The slip rose to 0.9 while ABS was on. It isn't new, so a pedal at 0.4 goes on, by (1 - 0.9) / 0.15 of the
    // key's rate.
    let mut filter = fresh();
    moved(&mut filter, &with, &braking(0.0), 0.05);
    let before = moved(&mut filter, &with, &braking(0.9), 0.05).brake;
    assert!(near(before, 0.4));
    assert!(near(filter.step(&without, &braking(0.9), TICK).brake - before, 0.002 * 0.1 / 0.15));
}

#[test]
fn aids_change_nothing_else_of_what_the_hands_do() {
    let (mut one, mut other) = (fresh(), fresh());
    for i in 0..3000 {
        let hand = [1.0, -0.6, 0.0][i / 170 % 3];
        let source = [Source::Gamepad, Source::Keyboard][i / 1000 % 2];
        // The brake of a trigger, and no key for it.
        let pedal = if source == Source::Gamepad { 0.9 } else { 0.0 };
        let bare = raw(source, hand, hand.abs(), pedal);
        let mut without = one.step(&bare, &braking(1.2), TICK);
        without.aids = Aids::ALL;
        assert!(other.step(&RawInput { aids: Aids::ALL, ..bare }, &braking(1.2), TICK) == without);
    }
}

#[test]
fn hands_off_ends_at_zero() {
    for source in [Source::Gamepad, Source::Keyboard] {
        for speed in [0.0, 12.5, FAST, 70.0] {
            let mut filter = fresh();
            run(&mut filter, &raw(source, -0.83, 0.77, 0.91), speed, 1.0);
            let control = run(&mut filter, &raw(source, 0.0, 0.0, 0.0), speed, 0.6);
            assert!(control.steering == 0.0 && control.throttle == 0.0 && control.brake == 0.0);
            // Nothing of the past is left either.
            run(&mut filter, &raw(source, 0.0, 0.0, 0.0), speed, 0.6);
            assert!(filter == fresh());
        }
    }
}

#[test]
fn a_released_filter_is_a_new_one() {
    let mut filter = fresh();
    run(&mut filter, &raw(Source::Keyboard, 1.0, 1.0, 1.0), FAST, 0.7);
    moved(&mut filter, &raw(Source::Keyboard, -1.0, 1.0, 1.0), &slide(1.0), 0.2);
    assert!(filter != fresh());
    filter.release();
    assert!(filter == fresh());
}

#[test]
fn keys_build_up_the_pedals() {
    let pedals = raw(Source::Keyboard, 0.0, 1.0, 1.0);
    let quarter = after(&pedals, FAST, 0.25);
    assert!(near(quarter.throttle, 0.5) && near(quarter.brake, 0.5));
    let full = after(&pedals, FAST, 1.0);
    assert!(full.throttle == 1.0 && near(full.brake, 0.6615));
    let mut filter = fresh();
    run(&mut filter, &pedals, FAST, 1.0);
    assert!(near(run(&mut filter, &key(0.0), FAST, 0.1).throttle, 0.4));
}

#[test]
fn triggers_are_nearly_direct() {
    let control = after(&raw(Source::Gamepad, 0.0, 0.7, 1.0), FAST, 0.08);
    assert!(control.throttle == 0.7 && near(control.brake, 1.0));
}

#[test]
fn left_mirrors_right() {
    for source in [Source::Gamepad, Source::Keyboard, Source::Mouse] {
        let (mut one, mut other) = (fresh(), fresh());
        for i in 0..4000 {
            let hand = [1.0, -0.6, 0.0, -1.0, 0.3][i / 170 % 5];
            let (forward, share) = (5.0 + 0.01 * i as f64, (i / 230 % 7) as f64 / 3.0 - 1.0);
            let motion = Motion { forward, sideways: 0.4 * share * forward, yaw_rate: -share, braking: 0.0 };
            let mirrored = Motion { sideways: -motion.sideways, yaw_rate: share, ..motion };
            let left = one.step(&raw(source, hand, 0.0, 0.0), &motion, TICK).steering;
            assert!(left == -other.step(&raw(source, -hand, 0.0, 0.0), &mirrored, TICK).steering);
        }
    }
}

/// Every tick has another source, speed or place of the hands, and many of them are nonsense.
#[test]
fn never_jumps_or_leaves_its_range() {
    let odd = [0.0, 1.0, -1.0, 0.4, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, -0.0, 1e-300, 55.0];
    let mut filter = fresh();
    let mut before = filter.step(&key(0.0), &Motion::REST, 0.0);
    let mut random: u32 = 1;
    let mut value = 0.0;
    for i in 0..60_000 {
        if i % 40 < 6 {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            value = odd[(random >> 16) as usize % odd.len()];
        }
        let source = [Source::Gamepad, Source::Keyboard, Source::Mouse][(random >> 28) as usize % 3];
        let input = RawInput {
            steering: value,
            throttle: if i % 3 == 0 { value } else { 1.0 },
            brake: if i % 5 == 0 { value } else { 0.3 },
            shift_up: i,
            shift_down: i / 2,
            source,
            aids: Aids { has_abs: i % 2 == 0, has_traction_control: i % 3 == 0 },
            is_automatic: false,
            stick: StickFeel { linear: value, speed: value },
        };
        let motion = Motion {
            forward: if i % 7 == 0 { value } else { 20.0 },
            sideways: if i % 11 < 3 { value } else { -5.0 },
            yaw_rate: if i % 13 < 4 { value } else { 0.8 },
            braking: if i % 17 < 5 { value } else { 0.9 },
        };
        let now = filter.step(&input, &motion, TICK);
        assert!(is_in_range(&now) && now.shift_up == i && now.shift_down == i / 2 && now.aids == input.aids);
        assert!((now.steering - before.steering).abs() < STEERING_STEP);
        assert!((now.throttle - before.throttle).abs() < PEDAL_STEP && (now.brake - before.brake).abs() < PEDAL_STEP);
        before = now;
    }
}

#[test]
fn odd_ticks_do_no_harm() {
    for dt in [f64::NAN, f64::INFINITY, -1.0, 0.0, 1e300] {
        let mut filter = fresh();
        for _ in 0..100 {
            assert!(is_in_range(&filter.step(&raw(Source::Gamepad, 1.0, 1.0, 1.0), &Motion::straight(FAST), dt)));
        }
        // Time that doesn't pass or isn't a number moves nothing.
        assert!(dt == 1e300 || filter == fresh());
        run(&mut filter, &stick(0.0), FAST, 2.0);
        assert!(filter == fresh());
    }
}

/// Left, right against it, and hands off.
#[test]
fn tick_length_hardly_matters() {
    for source in [Source::Gamepad, Source::Keyboard] {
        for speed in [12.5, FAST, 50.0] {
            let (mut fine, mut coarse) = (fresh(), fresh());
            for i in 0..240 {
                let hand = if i < 100 { 1.0 } else if i < 160 { -1.0 } else { 0.0 };
                let input = raw(source, hand, hand.abs(), 0.0);
                let slow = coarse.step(&input, &Motion::straight(speed), 0.01);
                let mut quick = slow;
                for _ in 0..10 {
                    quick = fine.step(&input, &Motion::straight(speed), 0.001);
                }
                // One long tick of the quickest rate is 0.056 of the lock.
                assert!((slow.steering - quick.steering).abs() < 0.06);
                assert!((slow.throttle - quick.throttle).abs() < 1e-9);
            }
        }
    }
}

/// With 0.6 of the grip, the best angle of the road wheels is as if the car held 0.6 * 9.4 m/s^2, with tyres that are at
/// their best at 0.6 of the slip. So all of it is 0.6 of what it is in the dry.
#[test]
fn in_the_wet_the_hands_ask_for_the_grip_that_is_left() {
    let wet = CarInfo { grip_left: GripLeft { shares: [0.6; 11] }, ..car() };
    let after = |raw: &RawInput, seconds: f64| run(&mut Filter::new(&wet), raw, FAST, seconds);
    assert!(near(after(&key(1.0), 2.0).steering * LOCK, 0.6 * GRIP));
    assert!(near(after(&stick(1.0), 2.0).steering * LOCK, 0.6 * (GRIP + RESERVE)));
    // A key's pedals get to where the wheels lock or spin as late as in the dry, unless an aid looks after that.
    let dry = |raw: &RawInput, seconds: f64| run(&mut fresh(), raw, FAST, seconds);
    let both = raw(Source::Keyboard, 0.0, 1.0, 1.0);
    for seconds in [0.1, 0.25, 2.0] {
        assert!(near(after(&both, seconds).brake, 0.6 * dry(&both, seconds).brake));
    }
    assert!(near(after(&both, 0.25).throttle, 0.6 * dry(&both, 0.25).throttle));
    let aided = RawInput { aids: Aids::ALL, ..both };
    assert!(after(&aided, 0.1) == dry(&aided, 0.1));
}

/// At 100 km/h. The curve is `linear * size + (1 - linear) * size^3`, and the reserve is there from the last fifth on.
#[test]
fn the_player_chooses_how_the_stick_steers() {
    let with = |linear: f64, speed: f64, steering: f64| RawInput { stick: StickFeel { linear, speed }, ..stick(steering) };
    let angle = |raw: &RawInput, seconds: f64| after(raw, FAST, seconds).steering * LOCK;
    let reserve = RESERVE * 0.5_f64.powi(8);
    for (linear, half) in [(0.2, 0.2), (0.35, 0.25625), (0.7, 0.3875)] {
        assert!(near(angle(&with(linear, 1.0, 0.5), 2.0), half * GRIP + reserve));
        // Full stick is the same.
        assert!(near(angle(&with(linear, 1.0, 1.0), 2.0), GRIP + RESERVE));
    }
    // On the way into a corner.
    let usual = angle(&stick(1.0), 0.1);
    assert!(near(usual, 0.25 * GRIP));
    assert!(near(angle(&with(0.35, 0.5, 1.0), 0.1), 0.5 * usual) && near(angle(&with(0.35, 1.5, 1.0), 0.1), 1.5 * usual));
    // Against a slide, the slowest is as quick as the usual one.
    let caught = |raw: &RawInput, other: &RawInput| {
        let mut filter = fresh();
        run(&mut filter, other, FAST, 2.0);
        run(&mut filter, raw, FAST, 0.2).steering
    };
    assert!(caught(&with(0.35, 0.5, -1.0), &stick(1.0)) == caught(&stick(-1.0), &stick(1.0)));
    // Also if the tail comes out on a straight, with the front wheels not turned yet.
    let straight = |speed: f64| {
        let mut filter = fresh();
        let mut last = ControlInput::NONE;
        for _ in 0..100 {
            last = filter.step(&with(0.35, speed, -1.0), &slide(0.0), TICK);
        }
        -last.steering
    };
    assert!(straight(1.0) > 0.0 && straight(0.5) == straight(1.0) && straight(1.5) > straight(1.0));
    // Whatever somebody writes into the file, or no number at all.
    assert!(angle(&with(9.0, 9.0, 0.5), 0.1) == angle(&with(0.7, 1.5, 0.5), 0.1));
    assert!(angle(&with(f64::NAN, f64::INFINITY, 0.5), 0.1) == angle(&stick(0.5), 0.1));
    // It is for a stick alone.
    let as_mouse = RawInput { stick: StickFeel { linear: 0.7, speed: 1.5 }, ..mouse(0.5) };
    assert!(angle(&as_mouse, 0.1) == angle(&mouse(0.5), 0.1));
}
