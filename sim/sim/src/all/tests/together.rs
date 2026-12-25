//! Several cars. How far they are inside each other is measured by points on their outlines, and not as `crash` does it.

use std::f64::consts::{FRAC_PI_2, PI};

use super::super::crash::{meet, settle, Member};
use super::super::touch::{push, Stance};
use super::touching::{ahead, beside, totals, turned, Random, Yard};
use super::*;

const NO_WALLS: Yard = Yard { walls: &[] };

/// On the ground at this place, pointing `heading` to the left of x, and moving at `speed` along `course`.
fn put(x: f64, y: f64, heading: f64, course: f64, speed: f64) -> State {
    let mut state = initial(&car());
    let (sin, cos) = elementary::sin_cos(course);
    state.chassis.position += vec3(x, y, 0.0);
    state.chassis.orientation = Quat::about(UP, heading);
    state.chassis.velocity = vec3(cos, sin, 0.0) * speed;
    let along = Quat::about(UP, -heading).rotate(state.chassis.velocity).x;
    state.powertrain.wheel_spin = [along / 0.3; 4];
    state
}

/// The most that any car was inside another one in m, and how often two hit each other.
fn run(road: &Yard, states: &mut [State], input: &ControlInput, steps: usize) -> (f64, usize) {
    let cars = vec![car(); states.len()];
    let inputs = vec![*input; states.len()];
    let mut together = Together::new(states.len());
    let (mut deepest, mut blows) = (0.0_f64, 0);
    for _ in 0..steps {
        together.step(&cars, road, states, &inputs);
        assert!(together.results().iter().all(|result| result.is_ok()), "{:?}", together.results());
        blows += together.touches().len();
        for b in 1..states.len() {
            for a in 0..b {
                deepest = deepest.max(inside(&states[a], &states[b])).max(inside(&states[b], &states[a]));
            }
        }
    }
    (deepest, blows)
}

/// How deep the outline of `one` is in that of `other`, both upright.
fn inside(one: &State, other: &State) -> f64 {
    let body = body();
    let (length, width) = (body.nose - body.tail, body.width);
    let middle = 0.5 * (body.nose + body.tail);
    let mut deepest = 0.0_f64;
    if (one.chassis.position - other.chassis.position).length() > 5.0 {
        return deepest;
    }
    for i in 0..96 {
        // Round the corners in turn, whose radius is 0.2 m, with the sides between them.
        let (part, step) = (i / 24, i % 24);
        let (end, side) = [(0.5, 0.5), (-0.5, 0.5), (-0.5, -0.5), (0.5, -0.5)][part];
        let corner = vec3(end * (length - 0.4), side * (width - 0.4), 0.0);
        let point = if step < 9 {
            let (sin, cos) = elementary::sin_cos(FRAC_PI_2 * (part as f64 + step as f64 / 8.0));
            corner + vec3(cos, sin, 0.0) * 0.2
        } else {
            let (sin, cos) = elementary::sin_cos(FRAC_PI_2 * (part as f64 + 1.0));
            let (end, side) = [(-0.5, 0.5), (-0.5, -0.5), (0.5, -0.5), (0.5, 0.5)][part];
            let next = vec3(end * (length - 0.4), side * (width - 0.4), 0.0);
            corner.blend(next, (step - 8) as f64 / 16.0) + vec3(cos, sin, 0.0) * 0.2
        };
        let world = one.chassis.position + one.chassis.orientation.rotate(point + FORWARD * middle);
        let there = other.chassis.orientation.inverse().rotate(world - other.chassis.position) - FORWARD * middle;
        let (x, y) = (there.x.abs() - 0.5 * length + 0.2, there.y.abs() - 0.5 * width + 0.2);
        let outside = (x.max(0.0) * x.max(0.0) + y.max(0.0) * y.max(0.0)).sqrt();
        deepest = deepest.max(0.2 - outside - x.max(y).min(0.0));
    }
    deepest
}

fn speed(state: &State) -> f64 {
    state.chassis.velocity.length()
}

#[test]
fn a_car_that_nobody_is_near_goes_on_as_alone() {
    let walls = beside(3.0);
    let road = Yard { walls: &walls };
    let input = ControlInput { throttle: 0.7, steering: 0.05, ..REST };
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 30.0), put(-70.0, 0.0, 0.1, 0.1, 20.0), put(70.0, -60.0, 1.0, 1.0, 25.0)];
    let mut alone = states;
    let cars = [car(), live_car(), car()];
    let mut together = Together::new(3);
    for _ in 0..1500 {
        together.step(&cars, &road, &mut states, &[input; 3]);
        for i in 0..3 {
            let expected = step(&cars[i], &road, &mut alone[i], &input);
            assert!(together.results()[i] == expected && together.airs()[i] == 1.0);
        }
        assert!(states == alone && together.touches().is_empty());
    }
    // The first one did meet the wall.
    assert!(states[0].last_blow.is_some());
}

/// A pair about to touch, in any pose near upright, at up to 65 m/s each.
fn pair(random: &mut Random) -> [State; 2] {
    let mut states = [at_rest(), at_rest()];
    for state in &mut states {
        let chassis = &mut state.chassis;
        chassis.orientation = Quat::about(UP, PI * random.next()).times(Quat::about(random.vector(1.0).normalized_or(UP), 0.3 * random.next()));
        chassis.velocity = vec3(random.next(), random.next(), 0.05 * random.next()) * 45.0;
        chassis.angular_velocity = random.vector(4.0);
        for wheel in 0..4 {
            chassis.travel[wheel] = 0.04 * random.next();
            chassis.travel_speed[wheel] = random.next();
        }
    }
    let (sin, cos) = elementary::sin_cos(PI * random.next());
    states[1].chassis.position += vec3(cos, sin, 0.0) * (3.0 + 1.0 * random.next());
    states
}

/// Changes only the speeds. Gives how often they touched.
fn collide(car: &Car, states: &mut [State; 2], order: [usize; 2]) -> usize {
    let stances = states.map(|state| Stance::of(&car.chassis, &state.chassis, &state));
    let shape = (&car.body, car.chassis.mass_height);
    let mut meetings = Vec::new();
    let [a, b] = order;
    let bodies = [&states[a].chassis, &states[b].chassis];
    meet([0, 1], [shape, shape], bodies, [&stances[a], &stances[b]], &mut meetings, DT);
    let member = |i: usize| Member { stance: stances[i], motion: stances[i].free, shift: ZERO, blow: 0.0, first: 0, end: 0 };
    let mut members = [member(a), member(b)];
    let mut blows = 0;
    settle(&mut members, &mut meetings, &mut [], &mut |_, _| blows += 1, DT);
    for (member, i) in members.iter().zip(order) {
        let before = states[i].chassis;
        let mut after = states[i];
        push(&member.stance, &member.motion, ZERO, &before, &mut after, DT);
        let chassis = &mut states[i].chassis;
        chassis.velocity = after.chassis.velocity;
        chassis.angular_velocity = after.chassis.angular_velocity;
        chassis.travel_speed = after.chassis.travel_speed;
    }
    blows
}

#[test]
fn a_blow_keeps_the_momentum_and_adds_no_energy() {
    let car = car();
    let mut random = Random(0x2545_F491_4F6C_DD1D);
    let mut blows = 0;
    for case in 0..20_000 {
        let mut states = pair(&mut random);
        let before = states.map(|state| totals(&car, &state));
        blows += collide(&car, &mut states, [0, 1]);
        let after = states.map(|state| totals(&car, &state));
        let sum = |all: &[(Vec3, Vec3, f64); 2]| (all[0].0 + all[1].0, all[0].1 + all[1].1, all[0].2 + all[1].2);
        let (old, new) = (sum(&before), sum(&after));
        assert!((old.0 - new.0).length() < 1e-6, "case {case}");
        assert!((old.1 - new.1).length() < 1e-5, "case {case}");
        assert!(new.2 <= old.2 * (1.0 + 1e-6), "case {case}: {} to {}", old.2, new.2);
    }
    assert!(blows > 5000, "{blows}");
}

#[test]
fn swapped_cars_give_the_same_blow() {
    let car = car();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let (mut worst, mut blows, mut other_blows) = (0.0_f64, 0, 0);
    for _ in 0..5000 {
        let mut states = pair(&mut random);
        let mut swapped = states;
        blows += collide(&car, &mut states, [0, 1]);
        other_blows += collide(&car, &mut swapped, [1, 0]);
        for i in 0..2 {
            worst = worst.max((states[i].chassis.velocity - swapped[i].chassis.velocity).length());
        }
    }
    assert!(blows == other_blows && worst < 1e-6, "{worst}");
}

fn mirrored(state: &State) -> State {
    let mut other = *state;
    let chassis = &mut other.chassis;
    chassis.position.y = -chassis.position.y;
    chassis.velocity.y = -chassis.velocity.y;
    let turn = chassis.orientation;
    chassis.orientation = Quat { x: -turn.x, z: -turn.z, ..turn };
    chassis.angular_velocity = vec3(-chassis.angular_velocity.x, chassis.angular_velocity.y, -chassis.angular_velocity.z);
    chassis.travel.swap(0, 1);
    chassis.travel.swap(2, 3);
    chassis.travel_speed.swap(0, 1);
    chassis.travel_speed.swap(2, 3);
    other
}

#[test]
fn mirrored_cars_give_the_mirrored_blow() {
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 40.0), put(4.6, 1.0, 0.3, 0.0, 20.0)];
    let mut others = states.map(|state| mirrored(&state));
    let (_, blows) = run(&NO_WALLS, &mut states, &REST, 300);
    let (_, other_blows) = run(&NO_WALLS, &mut others, &REST, 300);
    assert!(blows > 0 && blows == other_blows);
    for (state, other) in states.iter().zip(&others) {
        let other = mirrored(other);
        assert!((state.chassis.position - other.chassis.position).length() < 0.01);
        assert!((state.chassis.velocity - other.chassis.velocity).length() < 0.05);
    }
}

#[test]
fn a_car_that_is_hit_from_behind_takes_half_the_speed() {
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 30.0), put(4.5, 0.0, 0.0, 0.0, 20.0)];
    let mut ticks = 0;
    while run(&NO_WALLS, &mut states, &REST, 1).1 == 0 {
        ticks += 1;
    }
    // 0.4 m at 10 m/s. Both have the same mass and bounce by 0.15: 25 -+ 0.15 * 5.
    assert!((35..=65).contains(&ticks), "{ticks}");
    let (own, other) = (speed(&states[0]), speed(&states[1]));
    assert!(near(other - own, 1.5, 0.1) && near(0.5 * (own + other), 25.0, 0.5), "{own} {other}");
    let blow = states[0].last_blow.unwrap();
    assert!(near(blow.speed, 10.0, 0.2) && states[1].last_blow == Some(blow));
}

#[test]
fn a_blow_goes_through_three_cars_in_a_row() {
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 20.0), put(4.5, 0.0, 0.0, 0.0, 0.0), put(8.6, 0.0, 0.0, 0.0, 0.0)];
    let (deepest, blows) = run(&NO_WALLS, &mut states, &REST, 1000);
    assert!(blows >= 2 && deepest < 0.05, "{blows} {deepest}");
    assert!(speed(&states[2]) > 5.0 && speed(&states[0]) < 9.0);
    assert!(states.iter().all(|state| state.chassis.position.y.abs() < 0.05));
}

/// Each pair of a pile gets its blow, however many there are.
#[test]
fn every_pair_of_a_long_row_is_told() {
    let mut states: Vec<State> = (0..8).map(|i| put(3.98 * i as f64, 0.0, 0.0, 0.0, 8.0 - i as f64)).collect();
    let cars = vec![car(); states.len()];
    let inputs = vec![REST; states.len()];
    let mut together = Together::new(states.len());
    let mut told = vec![false; states.len()];
    for _ in 0..60 {
        together.step(&cars, &NO_WALLS, &mut states, &inputs);
        for touch in together.touches() {
            let (a, b) = (touch.cars[0].min(touch.cars[1]), touch.cars[0].max(touch.cars[1]));
            assert!(b == a + 1);
            told[a] = true;
        }
    }
    assert!(told[..7].iter().all(|is_told| *is_told), "{told:?}");
}

#[test]
fn a_car_is_held_between_a_wall_and_a_pushing_car() {
    let walls = ahead(7.0);
    let road = Yard { walls: &walls };
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 5.0), put(4.5, 0.0, 0.0, 0.0, 0.0)];
    let input = ControlInput { throttle: 1.0, ..REST };
    let (deepest, _) = run(&road, &mut states, &input, 10_000);
    assert!(deepest < 0.05, "{deepest}");
    let nose = states[1].chassis.position.x + body().nose;
    assert!(nose < 7.02 && speed(&states[0]) < 0.3 && speed(&states[1]) < 0.3, "{nose}");
}

#[test]
fn a_car_against_a_wall_is_not_pushed_through_it() {
    let walls = beside(1.5);
    let road = Yard { walls: &walls };
    for speed in [5.0, 30.0, 60.0] {
        // From the side, into a car that stands beside the wall.
        let mut states = [put(0.0, -3.5, FRAC_PI_2, FRAC_PI_2, speed), put(0.0, 0.5, 0.0, 0.0, 0.0)];
        let (deepest, blows) = run(&road, &mut states, &REST, 2000);
        assert!(blows > 0 && deepest < 0.05, "{deepest}");
        let side = states[1].chassis.position.y + 0.5 * body().width;
        assert!(side < 1.6 && states[1].chassis.orientation.rotate(UP).z > 0.8, "{speed} m/s: {side}");
    }
}

/// A plane that rises to the left.
struct Bank {
    normal: Vec3,
}

impl Road for Bank {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        Ground::even(point - self.normal * point.dot(self.normal), self.normal, Surface::ASPHALT)
    }

    fn place(&self, _point: Vec3, _near: &mut Segment) -> Option<TrackPoint> {
        None
    }
}

#[test]
fn cars_on_a_bank_push_each_other_along_it() {
    let turn = Quat::about(FORWARD, 0.35);
    let road = Bank { normal: turn.rotate(UP) };
    let cars = [car(), car()];
    // The upper one slides down into the lower one at 6 m/s.
    let mut states = [-1.2, 1.2].map(|y| {
        let mut state = initial(&cars[0]);
        state.chassis.position = turn.rotate(state.chassis.position + vec3(0.0, y, 0.0));
        state.chassis.orientation = turn;
        state
    });
    states[1].chassis.velocity = turn.rotate(vec3(0.0, -6.0, 0.0));
    let mut together = Together::new(2);
    let mut blows = 0;
    for _ in 0..400 {
        together.step(&cars, &road, &mut states, &[REST; 2]);
        assert!(together.results().iter().all(|result| result.is_ok()));
        blows += together.touches().len();
        for state in &states {
            // Neither digs into the ground nor takes off.
            let height = state.chassis.position.dot(road.normal);
            assert!(near(height, car().chassis.mass_height, 0.12), "{height}");
        }
    }
    let apart = turn.inverse().rotate(states[1].chassis.position - states[0].chassis.position);
    assert!(blows > 0 && apart.y > body().width - 0.03, "{apart:?}");
}

#[test]
fn a_car_on_its_roof_can_be_hit() {
    let mut lying = initial(&car());
    let on_roof = turned(FORWARD, PI, 0.75);
    (lying.chassis.position, lying.chassis.orientation) = (on_roof.chassis.position + vec3(6.0, 0.4, 0.0), on_roof.chassis.orientation);
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 15.0), lying];
    let cars = [car(), car()];
    let mut together = Together::new(2);
    let mut blows = 0;
    for _ in 0..1500 {
        together.step(&cars, &NO_WALLS, &mut states, &[REST; 2]);
        assert!(together.results().iter().all(|result| result.is_ok()));
        blows += together.touches().len();
    }
    assert!(blows > 0 && states[1].chassis.position.x > 7.0);
    assert!(states[0].chassis.position.x < states[1].chassis.position.x - 2.5);
}

#[test]
fn a_car_flies_over_another_one() {
    let mut flying = put(-6.0, 0.0, 0.0, 0.0, 40.0);
    flying.chassis.position.z += 2.0;
    let mut states = [flying, put(0.0, 0.0, 0.0, 0.0, 0.0)];
    let below = states[1];
    let cars = [car(), car()];
    let mut together = Together::new(2);
    for _ in 0..300 {
        together.step(&cars, &NO_WALLS, &mut states, &[REST; 2]);
        assert!(together.touches().is_empty());
    }
    assert!(states[0].chassis.position.x > 5.0 && (states[1].chassis.position - below.chassis.position).length() < 0.01);
}

/// `cases` pairs at up to 130 m/s against each other, each watched for as long as it takes to part.
fn random_blows(cases: usize, seed: u64) {
    let cars = [car(), car()];
    let mut random = Random(seed);
    let mut together = Together::new(2);
    let mut blows = 0;
    for case in 0..cases {
        let course = PI * random.next();
        let (sin, cos) = elementary::sin_cos(course);
        let (speed, other_speed) = (32.5 * (1.0 + random.next()), 32.5 * (1.0 + random.next()));
        // They come together from 4.6 m, and miss each other's middle by up to 1.5 m.
        let aside = 1.5 * random.next();
        let start = vec3(cos, sin, 0.0) * -4.6 + vec3(-sin, cos, 0.0) * aside;
        let mut states = [
            put(start.x, start.y, PI * random.next(), course, speed),
            put(0.0, 0.0, PI * random.next(), course + PI, other_speed),
        ];
        let mut deepest = 0.0_f64;
        for _ in 0..80 {
            together.step(&cars, &NO_WALLS, &mut states, &[REST; 2]);
            assert!(together.results().iter().all(|result| result.is_ok()), "case {case}: {:?}", together.results());
            blows += together.touches().len();
            deepest = deepest.max(inside(&states[0], &states[1])).max(inside(&states[1], &states[0]));
        }
        assert!(deepest < 0.05, "case {case}: {deepest} m");
    }
    assert!(blows > cases / 2);
}

#[test]
fn no_blow_leaves_a_car_in_another_one() {
    random_blows(1500, 0x9E37_79B9_7F4A_7C15);
}

/// `sim_tests --ignored` takes a while.
#[test]
#[ignore]
fn no_blow_of_very_many_leaves_a_car_in_another_one() {
    random_blows(100_000, 0x2545_F491_4F6C_DD1D);
}

#[test]
fn cars_that_start_inside_each_other_are_moved_apart() {
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 0.0), put(3.0, 1.0, 0.4, 0.0, 0.0)];
    assert!(inside(&states[0], &states[1]) > 0.3);
    run(&NO_WALLS, &mut states, &REST, 1000);
    assert!(inside(&states[0], &states[1]).max(inside(&states[1], &states[0])) < 0.02);
    assert!(states.iter().all(|state| speed(state) < 0.2));
}

#[test]
fn a_tow_takes_drag_and_nothing_else() {
    let cars = [car(), car(), car()];
    let mut together = Together::new(3);
    let mut air = |behind: f64, aside: f64| {
        let mut states = [put(0.0, 0.0, 0.0, 0.0, 50.0), put(-behind - 4.1, aside, 0.0, 0.0, 50.0), put(500.0, 0.0, 0.0, 0.0, 0.0)];
        together.step(&cars, &NO_WALLS, &mut states, &[REST; 3]);
        assert!(together.airs()[0] == 1.0 && together.airs()[2] == 1.0);
        together.airs()[1]
    };
    let length = body().nose - body().tail - 4.1;
    assert!(length.abs() < 0.3);
    assert!(air(0.5, 0.0) < 0.76 && near(air(20.0, 0.0), 0.875, 0.005) && air(41.0, 0.0) == 1.0);
    assert!(air(10.0, 1.8) > air(10.0, 0.0) && air(10.0, 3.0) == 1.0);
    // Beside each other there is none.
    assert!(air(-3.0, 1.9) == 1.0);
}

#[test]
fn the_air_of_a_tow_slows_less() {
    let input = REST;
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 60.0), put(-9.0, 0.0, 0.0, 0.0, 60.0)];
    let mut alone = states;
    let mut windy = car();
    windy.chassis.drag = 0.38;
    let cars = [windy.clone(), windy];
    let mut together = Together::new(2);
    for _ in 0..500 {
        together.step(&cars, &NO_WALLS, &mut states, &[input; 2]);
        for state in &mut alone {
            step(&cars[0], &NO_WALLS, state, &input).unwrap();
        }
    }
    assert!(states[0] == alone[0]);
    // A fifth of the drag of 0.38 * 60^2 N, on 1000 kg, for half a second.
    let gained = speed(&states[1]) - speed(&alone[1]);
    assert!(gained > 0.1 && gained < 0.2, "{gained}, {}", speed(&alone[1]));
}

#[test]
fn a_car_with_a_fault_takes_nobody_with_it() {
    let mut broken = put(4.2, 0.0, 0.0, 0.0, 0.0);
    broken.chassis.velocity.x = f64::NAN;
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 20.0), broken];
    let mut alone = states[0];
    let cars = [car(), car()];
    let mut together = Together::new(2);
    for _ in 0..300 {
        together.step(&cars, &NO_WALLS, &mut states, &[REST; 2]);
        step(&cars[0], &NO_WALLS, &mut alone, &REST).unwrap();
        assert!(together.results()[0].is_ok() && together.results()[1] == Err(Fault::NotFinite));
    }
    assert!(states[0] == alone && states[1].fault == Some(Fault::NotFinite));
}

#[test]
fn equal_fields_give_equal_drives() {
    let field = || {
        let mut states = [put(0.0, 0.0, 0.0, 0.0, 40.0), put(5.0, 1.0, 0.2, 0.0, 30.0), put(9.5, -0.5, -0.1, 0.0, 20.0)];
        run(&NO_WALLS, &mut states, &ControlInput { brake: 0.5, ..REST }, 800);
        states.map(|state| hash(&state))
    };
    assert!(field() == field());
}

/// The control unit counts on all of the drag, and gets three quarters of it here.
#[test]
fn the_brakes_do_not_lock_in_a_tow() {
    let mut windy = live_car();
    windy.chassis.drag = 0.38;
    let cars = [windy.clone(), windy];
    let input = ControlInput { brake: 1.0, aids: Aids::ALL, ..REST };
    let mut states = [put(0.0, 0.0, 0.0, 0.0, 55.0), put(-6.0, 0.0, 0.0, 0.0, 55.0)];
    let mut together = Together::new(2);
    // The least that any wheel of each car turned, as a share of its speed.
    let (mut least_air, mut least) = (1.0_f64, [1.0_f64; 2]);
    for tick in 0..8000 {
        together.step(&cars, &NO_WALLS, &mut states, &[input; 2]);
        least_air = least_air.min(together.airs()[1]);
        for (state, least) in states.iter().zip(&mut least) {
            for spin in state.powertrain.wheel_spin {
                *least = if speed(state) > 8.0 && tick > 50 { least.min(spin * 0.3 / speed(state)) } else { *least };
            }
        }
    }
    assert!(least[1] > least[0] - 0.05, "{least:?}");
    let ways = [states[0].chassis.position.x, states[1].chassis.position.x + 6.0];
    assert!(least_air < 0.8 && states.iter().all(|state| speed(state) < 0.05));
    // Drag gives a tenth of the braking at this speed, so a quarter less makes the way 1 or 2% longer.
    assert!(ways[1] > ways[0] && ways[1] < 1.03 * ways[0], "{ways:?}");
}

/// Three cars in one place: one that is there, one apart, and an empty place. Each is as if it were alone.
#[test]
fn nobody_touches_a_car_that_is_apart_or_absent() {
    let cars = vec![car(); 3];
    let first = put(0.0, 0.0, 0.0, 0.0, 30.0);
    let mut alone = first;
    let mut states = [first; 3];
    let mut together = Together::new(3);
    let presences = [Presence::Full, Presence::Apart, Presence::Absent];
    for _ in 0..300 {
        let feedback = step(&car(), &NO_WALLS, &mut alone, &REST);
        together.step_with(&cars, &NO_WALLS, &mut states, &[REST; 3], &presences);
        assert!(together.results()[0] == feedback && together.results()[1] == feedback);
        assert!(together.results()[2] == Ok(Feedback::NONE));
        assert!(together.touches().is_empty() && together.airs() == [1.0; 3]);
    }
    assert!(states[0] == alone && states[1] == alone && states[2] == first);
}
