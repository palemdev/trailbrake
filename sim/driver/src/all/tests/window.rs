//! The speeds for a part of the lap.

use super::super::profile::turning_speed;
use super::*;

const STRAIGHT: Spot = Spot { spacing: 3.0, bend: 0.0, slope: LEVEL, grip: 1.0 };

fn lap() -> (Plan, Vec<Spot>, Vec<f64>) {
    let course = square();
    let plan = Plan::along(&course, &limits(), &vec![0.0; course.stations.len()], 1.0);
    let spot = |mark: &Mark| Spot { spacing: mark.spacing, bend: mark.bend, slope: mark.slope, grip: mark.grip };
    let spots: Vec<Spot> = plan.marks.iter().map(spot).collect();
    let caps = braked_caps(&limits(), &spots);
    (plan, spots, caps)
}

/// `count` spots from `first` on, once round if need be.
fn piece(spots: &[Spot], first: usize, count: usize) -> Vec<Spot> {
    (0..count).map(|k| spots[(first + k) % spots.len()]).collect()
}

fn speeds(limits: &Limits, spots: &[Spot], entry: Entry, last: f64) -> Vec<f64> {
    let mut speeds = Vec::new();
    window(limits, spots, &entry, last, &mut speeds);
    speeds
}

#[test]
fn a_window_at_the_plans_speed_goes_on_like_the_plan() {
    let (plan, spots, caps) = lap();
    let count = spots.len();
    for first in (0..count).step_by(23) {
        let speed = plan.marks[first].speed;
        let entry = Entry { speed, gear: limits().gear_at(speed), air: 1.0 };
        let last = caps[(first + 99) % count];
        for (k, speed) in speeds(&limits(), &piece(&spots, first, 100), entry, last).iter().enumerate() {
            assert_near(*speed, plan.marks[(first + k) % count].speed, 0.05);
        }
    }
}

#[test]
fn caps_are_never_below_the_plan_nor_above_what_a_bend_holds() {
    let (plan, spots, caps) = lap();
    for i in 0..spots.len() {
        assert!(caps[i] >= plan.marks[i].speed - 1e-9 && caps[i] <= turning_speed(&limits(), &spots[i]) + 1e-9);
        // The brakes, which give 10 m/s^2, are enough to reach the next one.
        let next = caps[(i + 1) % spots.len()];
        assert!(caps[i] * caps[i] <= next * next + 2.0 * 10.0 * spots[i].spacing + 1e-6);
    }
}

#[test]
fn a_slow_car_gains_only_what_the_engine_gives() {
    let speeds = speeds(&limits(), &[STRAIGHT; 40], Entry { speed: 10.0, gear: 0, air: 1.0 }, 200.0);
    assert!(speeds[0] == 10.0);
    // The tyres push with 4 m/s^2, which is less than the first gear could: v^2 = 100 + 2 * 4 * 30.
    assert_near(speeds[10], 340.0_f64.sqrt(), 1e-6);
}

#[test]
fn a_window_ends_no_faster_than_it_may() {
    let speeds = speeds(&limits(), &[STRAIGHT; 40], Entry { speed: 30.0, gear: 1, air: 1.0 }, 12.0);
    // It brakes with 10 m/s^2, so 30 m before the end it may have v^2 = 12^2 + 2 * 10 * 30.
    assert!(speeds[39] <= 12.0);
    assert_near(speeds[29], 744.0_f64.sqrt(), 1e-6);
}

#[test]
fn whoever_is_too_fast_gets_the_speed_of_the_bend() {
    let bend = Spot { bend: 0.02, ..STRAIGHT };
    let speeds = speeds(&limits(), &[bend; 20], Entry { speed: 60.0, gear: 2, air: 1.0 }, 200.0);
    // 9 m/s^2 round 50 m.
    assert_near(speeds[0], 450.0_f64.sqrt(), 1e-6);
}

#[test]
fn a_tow_makes_quicker_and_brakes_earlier() {
    // With air that slows the car by 3 m/s^2 at 100 m/s.
    let mut limits = limits();
    for (speed, row) in limits.rows.iter_mut().enumerate() {
        row.resistance = 3e-4 * (speed * speed) as f64;
    }
    let drive = |speed, air, last| speeds(&limits, &[STRAIGHT; 80], Entry { speed, gear: 2, air }, last);
    let (alone, towed) = (drive(50.0, 1.0, 200.0), drive(50.0, 0.7, 200.0));
    assert!((1..80).all(|k| towed[k] > alone[k]));
    let (alone, towed) = (drive(90.0, 1.0, 20.0), drive(90.0, 0.7, 20.0));
    assert!((60..79).all(|k| towed[k] < alone[k]));
}

#[test]
fn no_window_panics_or_gives_a_wild_number() {
    let (_, spots, _) = lap();
    for count in [0, 1, 2, 50] {
        for speed in [0.0, -5.0, 500.0, f64::NAN, f64::INFINITY] {
            for gear in [0, 2, 99] {
                for last in [0.0, 30.0, f64::NAN, f64::INFINITY] {
                    let speeds = speeds(&limits(), &piece(&spots, 40, count), Entry { speed, gear, air: 0.8 }, last);
                    assert!(speeds.len() == count);
                    assert!(speeds.iter().all(|speed| (0.0..=111.0).contains(speed)));
                }
            }
        }
    }
    assert!(braked_caps(&limits(), &[]).is_empty());
}
