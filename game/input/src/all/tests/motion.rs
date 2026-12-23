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
    use SurfaceKind::{Asphalt, Grass};
    // In front the worse one on one kind of ground, and the better one on two.
    let front = |kind| used(|snapshot| {
        snapshot.wheels[0] = braking(3.0, kind);
        snapshot.wheels[1] = braking(1.0, Asphalt);
    });
    assert!(near(front(Asphalt), 1.8) && near(front(Grass), 0.6));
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
