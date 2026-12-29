//! The limits of a car that is simple enough to work them out by hand.

use tyre::MagicFormula;

use super::{Axle, Whole};

fn assert_near(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} isn't {b}");
}

fn rubber() -> MagicFormula {
    MagicFormula {
        grip_forward: 1.0,
        grip_left: 1.0,
        load_sensitivity: 0.0,
        nominal_load: 2500.0,
        stiffness_forward: 24.0,
        stiffness_left: 15.0,
        shape_forward: 1.6,
        shape_left: 1.35,
        curvature_forward: 0.1,
        curvature_left: -1.0,
        camber_thrust: 0.0,
        trail: 0.025,
        relaxation_forward: 0.15,
        relaxation_left: 0.45,
        rolling_resistance: 0.0,
    }
}

/// 1000 kg evenly on four wheels with a friction of 1, without lean, drag or a differential.
fn plain(tyre: &MagicFormula, height: f64) -> Whole {
    let axle = || Axle { tyre: *tyre, load: 4905.0, downforce: 0.0, radius: 0.3, track: 1.5, shifted: 0.0 };
    Whole {
        is_front_driven: false,
        mass: 1000.0,
        height,
        wheelbase: 2.5,
        front: axle(),
        rear: axle(),
        drag: 0.0,
        brake_bias: 0.6,
        brake_torque: 1e6,
        locking: 0.0,
        locking_by_push: 0.0,
        lever: 0.3,
        turning_mass: 0.0,
    }
}

#[test]
fn the_limits_of_a_simple_car() {
    let tyre = rubber();
    let car = plain(&tyre, 0.5);
    // In a turn at a the rear tyres hold 500 a to the side and push against the front ones' drag and the nose's angle
    // with 500 a sin(0.16) + 100 a. So a is 4905 / sqrt(500^2 + 179.66^2).
    assert_near(car.turn(30.0), 9.232, 0.001);
    // The front axle gets 600 a of the brakes and has 4905 + 200 a, and the rear one 400 a of 4905 - 200 a. It locks
    // first, at 4905 / 600.
    assert_near(car.brake(30.0), 8.175, 0.001);
    // The rear axle pushes 1000 a with 4905 + 200 a.
    assert_near(car.push(30.0), 6.131, 0.001);
    // With its mass on the ground, 60% of the brakes lock the front axle first, at 4905 / 600.
    assert_near(plain(&tyre, 0.0).brake(30.0), 8.175, 0.001);
    let left = car.left_in_turn(-1.0);
    assert!(left.len() == 41);
    assert_near(left[0], 1.0, 1e-9);
    for i in 0..40 {
        assert!(left[i + 1] <= left[i] + 1e-9);
    }
    // A brake that is too weak to lock a wheel is the limit itself: 300 / 0.3 / 1000.
    assert_near(Whole { brake_torque: 300.0, ..plain(&tyre, 0.5) }.brake(10.0), 1.0, 1e-9);
}

/// The same car, pulled by its front wheels.
#[test]
fn the_limits_of_a_car_that_is_driven_in_front() {
    let tyre = rubber();
    let car = Whole { is_front_driven: true, ..plain(&tyre, 0.5) };
    // The front axle pulls 1000 a with 4905 - 200 a.
    assert_near(car.push(30.0), 4.0875, 0.001);
    // Each front wheel pushes the way that the turn needs, with 500 a in all, since what it pulls makes up for its drag.
    assert_near(car.turn(30.0), 9.81, 0.001);
    assert_near(car.brake(30.0), 8.175, 0.001);
    // Rolling, the differential holds the outer wheel back with 100 N. With the outer wheel loaded by half as much more, a
    // push of 1000 N is 500 N to its side, times the lever. More than 100 N and 0.1 N for each N of push it can't lock.
    let car = Whole { locking: 100.0, locking_by_push: 0.1, front: Axle { shifted: 245.25, ..car.front }, ..plain(&tyre, 0.5) };
    assert_near(car.pulled(4905.0, 5.0, 0.0), 100.0, 1e-9);
    assert_near(car.pulled(4905.0, 5.0, 1000.0), -50.0, 1e-9);
    assert_near(car.pulled(4905.0, 5.0, 5000.0), -600.0, 1e-9);
}
