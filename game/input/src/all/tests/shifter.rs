use super::super::{Motion, Shifter};
use super::{car, snapshot};
use tb_types::{RawInput, Snapshot};

const TICK: f64 = 0.001;
/// Of the driven wheels in m, as in `car()`.
const RADIUS: f64 = 0.306;

fn full() -> RawInput {
    RawInput { throttle: 1.0, is_automatic: true, ..RawInput::NONE }
}

/// The road turns the engine at `turns` rad/s in this gear.
fn rolling(gear: i32, turns: f64) -> Snapshot {
    let ratio = car().gear_ratios[gear as usize - 1];
    Snapshot { gear, next_gear: gear, engine_speed: turns, ..snapshot(turns / ratio * RADIUS) }
}

/// The shifts up and down in one tick of a new one.
fn asked(raw: &RawInput, latest: &Snapshot) -> (u32, u32) {
    Shifter::new(&car()).step(raw, latest, &Motion::of(latest), TICK)
}

#[test]
fn shifts_up_when_the_next_gear_pulls_harder() {
    for gear in 1..6 {
        assert!(asked(&full(), &rolling(gear, 737.0)) == (0, 0));
        assert!(asked(&full(), &rolling(gear, 739.0)) == (1, 0));
    }
    // There is nothing above the top gear.
    assert!(asked(&full(), &rolling(6, 780.0)) == (0, 0));
}

#[test]
fn keeps_the_gear_before_a_corner() {
    let fast = rolling(3, 760.0);
    assert!(asked(&RawInput { throttle: 0.0, ..full() }, &fast) == (0, 0));
    assert!(asked(&RawInput { brake: 0.5, ..full() }, &fast) == (0, 0));
}

#[test]
fn spinning_wheels_are_no_reason_to_shift_up() {
    let spinning = Snapshot { engine_speed: 780.0, ..rolling(1, 500.0) };
    assert!(asked(&full(), &spinning) == (0, 0));
}

#[test]
fn shifts_down_by_the_road_also_with_locked_wheels() {
    let ratios = car().gear_ratios;
    for gear in 2..7 {
        // That is what the gear below would turn at.
        let at = |below: f64| {
            let turns = below * ratios[gear as usize - 1] / ratios[gear as usize - 2];
            Snapshot { engine_speed: 89.0, ..rolling(gear, turns) }
        };
        for raw in [full(), RawInput { throttle: 0.0, brake: 1.0, ..full() }] {
            assert!(asked(&raw, &at(0.76 * 738.0)) == (0, 0));
            assert!(asked(&raw, &at(0.74 * 738.0)) == (0, 1));
        }
    }
}

#[test]
fn neither_shift_brings_back_the_last_one() {
    let ratios = car().gear_ratios;
    for gear in 1..6 {
        let share = ratios[gear as usize] / ratios[gear as usize - 1];
        // The wheels slip as much as `KEEPS_UP` lets them, and the car loses 5% of its speed during the shift.
        assert!(asked(&full(), &rolling(gear + 1, 0.95 * 0.85 * 738.0 * share)) == (0, 0));
        assert!(asked(&full(), &rolling(gear, 0.75 * 738.0)) == (0, 0));
    }
}

#[test]
fn leaves_neutral_reverse_and_a_running_shift_alone() {
    let slow = snapshot(0.0);
    for gear in [-1, 0, 1] {
        assert!(asked(&full(), &Snapshot { gear, next_gear: gear, engine_speed: 780.0, ..slow }) == (0, 0));
    }
    assert!(asked(&full(), &Snapshot { next_gear: 4, ..rolling(3, 760.0) }) == (0, 0));
    assert!(asked(&full(), &Snapshot { next_gear: 2, ..rolling(3, 200.0) }) == (0, 0));
}

#[test]
fn does_nothing_when_it_is_off() {
    let mut shifter = Shifter::new(&car());
    let raw = RawInput { shift_up: 7, shift_down: 3, is_automatic: false, ..full() };
    for latest in [rolling(3, 760.0), rolling(3, 200.0)] {
        assert!(shifter.step(&raw, &latest, &Motion::of(&latest), TICK) == (7, 3));
    }
}

#[test]
fn a_shift_by_hand_counts_for_three_seconds() {
    let mut shifter = Shifter::new(&car());
    let slow = rolling(3, 200.0);
    let motion = Motion::of(&slow);
    // Shifted up by hand, which the automatic would take back at once.
    let raw = RawInput { shift_up: 1, ..full() };
    for _ in 0..3000 {
        assert!(shifter.step(&raw, &slow, &motion, TICK) == (1, 0));
    }
    for _ in 0..2 {
        shifter.step(&raw, &slow, &motion, TICK);
    }
    assert!(shifter.step(&raw, &slow, &motion, TICK).1 > 0);
}

/// Its own shifts stay in the counts when it is switched off, or the gearbox would see new ones.
#[test]
fn the_counts_go_on() {
    let mut shifter = Shifter::new(&car());
    let fast = rolling(2, 760.0);
    let motion = Motion::of(&fast);
    assert!(shifter.step(&full(), &fast, &motion, TICK) == (1, 0));
    let off = RawInput { is_automatic: false, ..full() };
    assert!(shifter.step(&off, &fast, &motion, TICK) == (1, 0));
    assert!(shifter.step(&RawInput { shift_up: 1, ..off }, &fast, &motion, TICK) == (2, 0));
    shifter.release();
    assert!(shifter == Shifter::new(&car()));
}

#[test]
fn survives_odd_numbers() {
    let mut odd = car();
    odd.gear_ratios.clear();
    odd.rear.wheel_radius = 0.0;
    for x in [f64::NAN, f64::INFINITY, -1.0, 0.0] {
        for car in [car(), odd.clone()] {
            let mut shifter = Shifter::new(&car);
            for gear in [i32::MIN, -1, 0, 1, 6, 7, i32::MAX] {
                let latest = Snapshot { gear, next_gear: gear, engine_speed: x, ..snapshot(x) };
                let raw = RawInput { throttle: x, brake: x, shift_up: u32::MAX, ..full() };
                let (up, down) = shifter.step(&raw, &latest, &Motion::of(&latest), x);
                assert!(up == u32::MAX && down < 20 || up < 20);
            }
        }
    }
}
