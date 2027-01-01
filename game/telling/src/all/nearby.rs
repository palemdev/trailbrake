//! Where the cars around the player's are, seen from above, for the radar and the arrows. It goes only by where the
//! player's car points on level ground, so a car that leans or lies on its roof doesn't swap its sides.

use hud::{Nearby, Radar};
use math::{clamp, FORWARD};
use session::OtherCar;
use tb_types::Snapshot;

/// Another car is beside the player's if at most so much road is between them along the car, and if their centres are at
/// most so far apart across it, in m.
const ALONG: f64 = 0.54;
const ACROSS: f64 = 6.0;
/// What is higher or lower by more is on another road, in m.
const ABOVE: f64 = 4.0;

/// The warning beside the player begins and ends so far ahead and behind, and is full within `ALONG`. A car that comes
/// from behind is told of early, and one that is ahead is easy to see. All count from nose to tail.
const AHEAD: f64 = 1.54;
const FOLLOWS: f64 = 5.04;
/// Across, it is full up to here, and ends at `ACROSS`.
const CLOSE: f64 = 5.0;
/// A car exactly behind is on neither side. This is where one begins, and where it is wholly there.
const SIDE: (f64, f64) = (0.5, 1.2);
/// The warning behind begins and is full so far away.
const BEHIND: (f64, f64) = (21.04, 4.04);

/// `None` for a car on another road, and if either place or the player's direction isn't one.
fn place(own: &Snapshot, other: &Snapshot) -> Option<Nearby> {
    let nose = own.body.orientation.rotate(FORWARD);
    let length = (nose.x * nose.x + nose.y * nose.y).sqrt();
    let apart = other.body.position - own.body.position;
    if !(length > 1e-6 && apart.z.abs() < ABOVE) {
        return None;
    }
    let (x, y) = (nose.x / length, nose.y / length);
    let (ahead, left) = (apart.x * x + apart.y * y, apart.y * x - apart.x * y);
    let its = other.body.orientation.rotate(FORWARD);
    let turn = (its.y * x - its.x * y).atan2(its.x * x + its.y * y);
    let is_somewhere = ahead.is_finite() && left.is_finite() && turn.is_finite();
    if is_somewhere { Some(Nearby { ahead, left, turn, solid: 1.0 }) } else { None }
}

/// On which side of the player's car this one is, 1 for the left and -1 for the right, or `None` if it isn't beside it.
/// `length` is that of both cars in m.
pub fn beside(own: &Snapshot, other: &Snapshot, length: f64) -> Option<f64> {
    let there = place(own, other)?;
    let is_near = there.ahead.abs() < length + ALONG && there.left.abs() < ACROSS;
    if is_near { Some(if there.left > 0.0 { 1.0 } else { -1.0 }) } else { None }
}

/// From 0 at `from` to 1 at `to`, which may be the lower one.
fn between(from: f64, to: f64, value: f64) -> f64 {
    clamp((value - from) / (to - from), 0.0, 1.0)
}

/// How strongly the radar warns of a car on the left, if it is there.
fn warns_left(car: &Nearby, length: f64) -> f64 {
    let gap = car.ahead.abs() - length;
    let along = between(if car.ahead > 0.0 { AHEAD } else { FOLLOWS }, ALONG, gap);
    let across = between(SIDE.0, SIDE.1, car.left).min(between(ACROSS, CLOSE, car.left));
    along * across
}

fn warns_behind(car: &Nearby, length: f64) -> f64 {
    // In the quarter behind, whose edges are soft.
    let is_behind = between(-1.0, 1.0, -car.ahead - car.left.abs());
    is_behind * between(BEHIND.0, BEHIND.1, -car.ahead - length)
}

/// `others` are from the same tick as `own`, and `length` is that of every car in m.
pub fn radar(own: &Snapshot, others: &[OtherCar], length: f64) -> Radar {
    let mut radar = Radar { cars: Vec::with_capacity(others.len()), left: 0.0, right: 0.0, behind: 0.0 };
    for other in others {
        let Some(there) = place(own, &other.latest) else { continue };
        let car = Nearby { solid: clamp(other.solid, 0.0, 1.0), ..there };
        let mirrored = Nearby { left: -car.left, ..car };
        radar.left = radar.left.max(car.solid * warns_left(&car, length));
        radar.right = radar.right.max(car.solid * warns_left(&mirrored, length));
        radar.behind = radar.behind.max(car.solid * warns_behind(&car, length));
        radar.cars.push(car);
    }
    radar
}

#[cfg(test)]
mod tests {
    use super::*;
    use math::{vec3, Quat, Vec3, IDENTITY, LEFT, UP, ZERO};
    use std::f64::consts::PI;
    use tb_types::{AidsReport, Body, ControlInput, Ribs, SurfaceKind, Wheel};

    /// The roadster's.
    const LENGTH: f64 = 3.96;

    fn at(position: Vec3, orientation: Quat) -> Snapshot {
        let wheel = Wheel {
            centre: ZERO,
            steer: 0.0,
            lean: 0.0,
            spin: 0.0,
            angle: 0.0,
            load: 2500.0,
            slip_ratio: 0.0,
            slip_tangent: 0.0,
            grip_used: 0.0,
            tread_temperature: 50.0,
            wear: 0.0,
            condition: 1.0,
            surface: SurfaceKind::Asphalt,
            ribs: Ribs::NONE,
            bumps: 0.0,
        };
        Snapshot {
            tick: 0,
            epoch: 1,
            fault: None,
            body: Body { position, velocity: ZERO, orientation, angular_velocity: ZERO },
            acceleration: ZERO,
            wheels: [wheel; 4],
            engine_speed: 100.0,
            engine_torque: 0.0,
            is_stalled: false,
            gear: 1,
            next_gear: 1,
            control: ControlInput::NONE,
            aids: AidsReport::NONE,
            rack_force: 0.0,
            place: None,
            last_blow: None,
            wall_speed: 0.0,
        }
    }

    fn other(snapshot: Snapshot) -> OtherCar {
        OtherCar { number: 3, previous: snapshot, latest: snapshot, solid: 1.0, laps: None, details: None }
    }

    /// Of one car so far ahead and to the left of the player's, both along x.
    fn seen(ahead: f64, left: f64) -> Radar {
        radar(&at(ZERO, IDENTITY), &[other(at(vec3(ahead, left, 0.0), IDENTITY))], LENGTH)
    }

    fn is_near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// However the player's car lies, what counts is where it points on the ground.
    #[test]
    fn a_car_is_where_the_players_nose_says() {
        for heading in [0.0, 0.5, 2.0, PI, -1.5] {
            let around = Quat::about(UP, heading);
            for (pitch, roll) in [(0.0, 0.0), (0.2, 0.0), (-0.3, 0.4), (0.0, PI), (0.1, -1.6)] {
                let own = at(vec3(700.0, -300.0, 12.0), around.times(Quat::about(LEFT, pitch)).times(Quat::about(FORWARD, roll)));
                let there = vec3(700.0, -300.0, 12.8) + around.rotate(vec3(3.0, 2.0, 0.0));
                let its = Quat::about(UP, heading + 0.25);
                let radar = radar(&own, &[other(at(there, its))], LENGTH);
                assert!(radar.cars.len() == 1);
                let car = radar.cars[0];
                assert!(is_near(car.ahead, 3.0) && is_near(car.left, 2.0) && is_near(car.turn, 0.25), "{heading} {roll} {car:?}");
                assert!(radar.left == 1.0 && radar.right == 0.0 && beside(&own, &at(there, its), LENGTH) == Some(1.0));
            }
        }
    }

    #[test]
    fn each_warning_has_its_place() {
        let told = |ahead: f64, left: f64| {
            let radar = seen(ahead, left);
            (radar.left, radar.right, radar.behind)
        };
        // Beside, up to where the arrows end. Three abreast lights both sides.
        for ahead in [-4.4, -2.0, 0.0, 3.0, 4.4] {
            assert!(told(ahead, 3.0) == (1.0, 0.0, told(ahead, 3.0).2) && told(ahead, -3.0).1 == 1.0);
        }
        assert!(told(0.0, 3.0) == (1.0, 0.0, 0.0) && told(0.0, -3.0) == (0.0, 1.0, 0.0));
        assert!(told(0.0, 6.0) == (0.0, 0.0, 0.0) && told(5.5, 2.0) == (0.0, 0.0, 0.0));
        // Exactly behind is behind and nothing else, and ahead is nothing.
        assert!(told(-6.0, 0.0) == (0.0, 0.0, 1.0) && told(-8.0, 0.3) == (0.0, 0.0, 1.0));
        assert!(told(6.0, 0.0) == (0.0, 0.0, 0.0) && told(20.0, 1.0) == (0.0, 0.0, 0.0));
        // One that pulls out to pass is told of on its side before it is there, and more the nearer it is.
        let (left, right, behind) = told(-7.0, 2.0);
        assert!(left > 0.3 && left < 0.7 && right == 0.0 && behind == 1.0);
        assert!(told(-6.0, 2.0).0 > left && told(-9.0, 2.0).0 == 0.0);
        // Behind, it grows from 25 m on.
        assert!(told(-25.0, 0.0).2 == 0.0 && is_near(told(-16.5, 0.0).2, 0.5) && told(-8.0, 0.0).2 == 1.0);
        let own = at(ZERO, IDENTITY);
        let abreast = [other(at(vec3(0.0, 2.5, 0.0), IDENTITY)), other(at(vec3(0.5, -2.5, 0.0), IDENTITY))];
        let radar = radar(&own, &abreast, LENGTH);
        assert!((radar.left, radar.right, radar.behind) == (1.0, 1.0, 0.0) && radar.cars.len() == 2);
    }

    /// What counts is the road between the two cars, so longer ones are beside each other from further away.
    #[test]
    fn long_cars_are_told_of_sooner() {
        let own = at(ZERO, IDENTITY);
        let there = |ahead: f64, left: f64| at(vec3(ahead, left, 0.0), IDENTITY);
        assert!(beside(&own, &there(5.0, 3.0), 3.96).is_none() && beside(&own, &there(5.0, 3.0), 4.7) == Some(1.0));
        let of = |ahead: f64, left: f64, length: f64| radar(&own, &[other(there(ahead, left))], length);
        assert!(of(5.0, 3.0, 4.7).left == 1.0 && of(5.0, 3.0, 3.96).left < 1.0);
        assert!(of(-8.5, 0.0, 4.7).behind == 1.0 && of(-8.5, 0.0, 3.96).behind < 1.0);
    }

    /// A step of 1 cm, which is what a car gains in some ms, changes little.
    #[test]
    fn warnings_grow_without_a_jump() {
        for line in 0..29 {
            let fixed = 0.5 * line as f64 - 7.0;
            for is_along in [false, true] {
                let mut before: Option<Radar> = None;
                for step in 0..6000 {
                    let moving = 0.01 * step as f64 - 30.0;
                    let now = if is_along { seen(moving, fixed) } else { seen(fixed, moving) };
                    if let Some(before) = before {
                        for (a, b) in [(before.left, now.left), (before.right, now.right), (before.behind, now.behind)] {
                            assert!((a - b).abs() < 0.02, "{is_along} {fixed} {moving}: {a} {b}");
                        }
                    }
                    before = Some(now);
                }
            }
        }
    }

    #[test]
    fn a_car_that_is_hard_to_see_warns_as_little() {
        let own = at(ZERO, IDENTITY);
        let beside = at(vec3(0.0, 2.5, 0.0), IDENTITY);
        for (solid, shown) in [(0.35, 0.35), (0.0, 0.0), (f64::NAN, 0.0), (7.0, 1.0)] {
            let radar = radar(&own, &[OtherCar { solid, ..other(beside) }], LENGTH);
            assert!(radar.left == shown && radar.cars[0].solid == shown, "{solid} {}", radar.left);
        }
    }

    #[test]
    fn what_is_on_another_road_or_nowhere_is_left_out() {
        let own = at(ZERO, IDENTITY);
        let count = |own: &Snapshot, place: Vec3| radar(own, &[other(at(place, IDENTITY))], LENGTH).cars.len();
        assert!(count(&own, vec3(1.0, 2.0, 3.9)) == 1);
        assert!(count(&own, vec3(1.0, 2.0, 4.1)) == 0 && count(&own, vec3(1.0, 2.0, -4.1)) == 0);
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for place in [vec3(value, 0.0, 0.0), vec3(0.0, value, 0.0), vec3(0.0, 0.0, value)] {
                assert!(count(&own, place) == 0 && count(&at(place, IDENTITY), ZERO) == 0);
                assert!(beside(&own, &at(place, IDENTITY), LENGTH).is_none());
            }
            let odd = Quat { w: value, x: 0.0, y: 0.0, z: 0.0 };
            assert!(count(&at(ZERO, odd), vec3(1.0, 2.0, 0.0)) == 0);
            assert!(radar(&own, &[other(at(vec3(1.0, 2.0, 0.0), odd))], LENGTH).cars.is_empty());
        }
        // A nose that points to the sky points nowhere on the ground.
        assert!(count(&at(ZERO, Quat::about(LEFT, -0.5 * PI)), vec3(1.0, 2.0, 0.0)) <= 1);
        assert!(radar(&own, &[], LENGTH).cars.is_empty());
    }
}
