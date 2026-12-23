use super::super::Motion;
use super::{near, snapshot, wheel};
use math::{vec3, Quat, UP};
use tb_types::{Snapshot, SurfaceKind, Wheel};

/// A wheel that slips backwards by 0.03 and to the side by 0.04 uses 0.03 / 0.05 of its grip for braking.
fn braking(grip_used: f64, surface: SurfaceKind) -> Wheel {
    Wheel { slip_ratio: -0.03, slip_tangent: 0.04, grip_used, surface, ..wheel() }
}

fn used(change: impl Fn(&mut Snapshot)) -> f64 {
    let mut snapshot = snapshot(20.0);
    change(&mut snapshot);
    Motion::of(&snapshot).braking
}

#[test]
fn motion_is_seen_from_the_car() {
    let mut turned = snapshot(0.0);
    // It points to the left of x by an angle with cosine 0.6 and sine 0.8, and goes along x at 10 m/s.
    turned.body.orientation = Quat::about(UP, 0.8f64.asin());
    turned.body.velocity = vec3(10.0, 0.0, 0.0);
    turned.body.angular_velocity = vec3(0.0, 0.0, 0.7);
    let motion = Motion::of(&turned);
    assert!(near(motion.forward, 6.0) && near(motion.sideways, -8.0) && near(motion.yaw_rate, 0.7));
}

#[test]
fn only_brakes_count_as_braking() {
    assert!(used(|_| {}) == 0.0);
    let one = |wheel: Wheel| used(|snapshot| snapshot.wheels[1] = wheel);
    assert!(near(one(braking(1.5, SurfaceKind::Asphalt)), 0.9));
    // One that spins, and one in the air.
    assert!(one(Wheel { slip_ratio: 0.5, grip_used: 4.0, ..wheel() }) == 0.0);
    assert!(one(Wheel { load: 0.0, ..braking(1.5, SurfaceKind::Asphalt) }) == 0.0);
    // At a walking pace, slip is the twist that holds the car.
    let mut slow = snapshot(2.0);
    slow.wheels[1] = braking(1.5, SurfaceKind::Asphalt);
    assert!(Motion::of(&slow).braking == 0.0);
}

#[test]
fn the_wheel_that_has_to_roll_decides() {
    use SurfaceKind::{Asphalt, Grass, Gravel, Kerb, RunOff};
    // In front the worse one if both hold about the same, and the better one with one side on loose ground.
    let front = |left, right, yaw_rate: f64| used(|snapshot| {
        snapshot.wheels[0] = braking(3.0, left);
        snapshot.wheels[1] = braking(1.0, right);
        snapshot.body.angular_velocity = vec3(0.0, 0.0, yaw_rate);
    });
    for (left, right) in [(Asphalt, Asphalt), (Kerb, Asphalt), (Asphalt, RunOff), (Grass, Gravel)] {
        assert!(near(front(left, right, 0.0), 1.8));
    }
    assert!(near(front(Grass, Asphalt, 0.0), 0.6) && near(front(RunOff, Gravel, 0.0), 0.6));
    // The brakes turn the car, to either side: at 0.1 rad/s, 0.25 * 0.25 * 2.5 = 0.15625 of the way to the worse one,
    // at 0.2 half of it, and from 0.4 on all.
    assert!(near(front(Grass, Asphalt, -0.1), 0.7875) && near(front(Grass, Asphalt, 0.2), 1.2));
    assert!(near(front(Grass, Asphalt, -0.5), 1.8));
    // Behind always the worse one.
    let rear = used(|snapshot| {
        snapshot.wheels[2] = braking(2.0, Grass);
        snapshot.wheels[3] = braking(1.0, Asphalt);
    });
    assert!(near(rear, 1.2));
}

#[test]
fn bad_numbers_are_no_braking() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1e300] {
        for case in 0..3 {
            let share = used(|snapshot| match case {
                0 => snapshot.wheels[0].slip_ratio = bad,
                1 => snapshot.wheels[0] = braking(bad, SurfaceKind::Asphalt),
                _ => snapshot.wheels[0] = Wheel { slip_tangent: bad, ..braking(1.0, SurfaceKind::Asphalt) },
            });
            assert!(share >= 0.0 && share <= 10.0);
        }
    }
}
