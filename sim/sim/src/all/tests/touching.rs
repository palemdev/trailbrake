//! The body against walls and the ground, in the whole car. `impulse` says why no blow adds energy, and the first tests
//! here check that against the energy of the car as five masses.

use std::f64::consts::{FRAC_PI_2, PI};
use tb_types::Barrier;

use super::super::impulse::{stop, Contact, Give, Motion};
use super::*;

/// Level ground between walls that are flat and endless, each with a point and a normal.
pub(super) struct Yard<'a> {
    pub(super) walls: &'a [(Vec3, Vec3)],
}

impl Road for Yard<'_> {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        FLAT.ground(point, near)
    }

    fn barrier(&self, point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        let mut nearest: Option<Barrier> = None;
        for (foot, normal) in self.walls {
            let depth = (*foot - point).dot(*normal);
            if depth > -5.0 && nearest.is_none_or(|other| depth > other.depth) {
                nearest = Some(Barrier { point: point + *normal * depth, normal: *normal, depth });
            }
        }
        nearest
    }
}

/// Across the road, `x` in front of the origin.
pub(super) fn ahead(x: f64) -> [(Vec3, Vec3); 1] {
    [(vec3(x, 0.0, 0.0), vec3(-1.0, 0.0, 0.0))]
}

/// Along the road, `y` to the left of the origin.
pub(super) fn beside(y: f64) -> [(Vec3, Vec3); 1] {
    [(vec3(0.0, y, 0.0), vec3(0.0, -1.0, 0.0))]
}

/// A wall that begins 10 m ahead and goes on along the road, 1 m thick and with its middle `y` to the left.
struct WallEnd {
    y: f64,
}

impl Road for WallEnd {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        FLAT.ground(point, near)
    }

    fn barrier(&self, point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        let side = if point.y > self.y { 1.0 } else { -1.0 };
        let (end, flank) = (point.x - 10.0, 0.5 - (point.y - self.y).abs());
        let (depth, normal) = if end < flank { (end, vec3(-1.0, 0.0, 0.0)) } else { (flank, vec3(0.0, side, 0.0)) };
        Some(Barrier { point: point + normal * depth, normal, depth })
    }
}

/// Marsaglia's xorshift, so that a failure repeats.
pub(super) struct Random(pub(super) u64);

impl Random {
    /// From -1 to 1.
    pub(super) fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }

    pub(super) fn vector(&mut self, size: f64) -> Vec3 {
        vec3(self.next(), self.next(), self.next()) * size
    }
}

pub(super) fn hubs(car: &Car, state: &State) -> [Vec3; 4] {
    let mut hubs = chassis::wheel_centres(&car.chassis, &state.chassis);
    for hub in &mut hubs {
        *hub = state.chassis.orientation.inverse().rotate(*hub - state.chassis.position);
    }
    hubs
}

/// Of the body and of four wheels as points, in the world: momentum, angular momentum about the origin, and energy of
/// motion.
pub(super) fn totals(car: &Car, state: &State) -> (Vec3, Vec3, f64) {
    let (params, chassis) = (&car.chassis, &state.chassis);
    let turn = chassis.orientation;
    let spin = turn.inverse().rotate(chassis.angular_velocity);
    let inertia = params.inertia;
    let own = vec3(inertia.x * spin.x, inertia.y * spin.y, inertia.z * spin.z);
    let mut momentum = chassis.velocity * params.sprung_mass;
    let mut turning = chassis.position.cross(momentum) + turn.rotate(own);
    let mut energy = 0.5 * momentum.dot(chassis.velocity) + 0.5 * spin.dot(own);
    let hubs = hubs(car, state);
    for wheel in 0..4 {
        let mass = if wheel < 2 { params.front.unsprung_mass } else { params.rear.unsprung_mass };
        let arm = turn.rotate(hubs[wheel]);
        let velocity = chassis.velocity
            + chassis.angular_velocity.cross(arm)
            + turn.rotate(UP) * chassis.travel_speed[wheel];
        momentum += velocity * mass;
        turning += (chassis.position + arm).cross(velocity * mass);
        energy += 0.5 * mass * velocity.dot(velocity);
    }
    (momentum, turning, energy)
}

/// In any pose and motion.
fn tumbling(random: &mut Random) -> State {
    let mut state = at_rest();
    let chassis = &mut state.chassis;
    chassis.position = random.vector(10.0);
    let axis = random.vector(1.0).normalized_or(UP);
    chassis.orientation = Quat::about(axis, 3.0 * random.next());
    chassis.velocity = random.vector(30.0);
    chassis.angular_velocity = random.vector(8.0);
    for wheel in 0..4 {
        chassis.travel[wheel] = 0.06 * random.next();
        chassis.travel_speed[wheel] = 2.0 * random.next();
    }
    state
}

/// Newton's third law for the whole car, and the work of an impulse, for which the wheels have to slide as in `chassis`.
#[test]
fn an_impulse_changes_momentum_and_energy_as_it_should() {
    let car = car();
    let mut random = Random(0x2545_F491_4F6C_DD1D);
    for _ in 0..200 {
        let mut state = tumbling(&mut random);
        let turn = state.chassis.orientation;
        let hubs = hubs(&car, &state);
        let (arm, impulse) = (random.vector(2.0), random.vector(5000.0));
        let gained = Give::of(&car.chassis, &hubs).gain(arm, impulse);

        let point = state.chassis.position + turn.rotate(arm);
        let speed_of = |state: &State| {
            state.chassis.velocity + state.chassis.angular_velocity.cross(point - state.chassis.position)
        };
        let (momentum, turning, energy) = totals(&car, &state);
        let before = speed_of(&state);
        state.chassis.velocity += turn.rotate(gained.linear);
        state.chassis.angular_velocity += turn.rotate(gained.angular);
        for wheel in 0..4 {
            state.chassis.travel_speed[wheel] -= gained.at(hubs[wheel]).z;
        }
        let world = turn.rotate(impulse);
        let after = totals(&car, &state);
        // The struts, which hold a wheel along the body's z axis, do nothing in so short a time.
        assert!((after.0 - momentum - world).length() < 1e-6);
        assert!((after.1 - turning - point.cross(world)).length() < 1e-5);
        let work = world.dot(before + speed_of(&state)) * 0.5;
        assert!(near(after.2 - energy, work, 1e-6 * energy.abs().max(1.0)));
    }
}

/// With up to six contacts in any place and direction, and the bounce that `touch` adds.
#[test]
fn no_blow_adds_energy() {
    let car = car();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut stopped = 0;
    for case in 0..5000 {
        let state = tumbling(&mut random);
        let hubs = hubs(&car, &state);
        let give = Give::of(&car.chassis, &hubs);
        let turn = state.chassis.orientation;
        let free = Motion {
            linear: turn.inverse().rotate(state.chassis.velocity),
            angular: turn.inverse().rotate(state.chassis.angular_velocity),
        };
        let mut contacts = [Contact::NONE; 6];
        let count = 1 + case % 6;
        for contact in &mut contacts[..count] {
            let arm = vec3(2.0 * random.next(), 0.9 * random.next(), 0.6 * random.next());
            let normal = random.vector(1.0).normalized_or(UP);
            let gap = 0.01 * random.next();
            *contact = Contact::new(&give, arm, normal, gap, 0.3 + 0.3 * random.next(), true);
        }
        let mut motion = free;
        stop(&give, &mut contacts[..count], &mut motion, DT);
        let gained = motion.plus(&free, -1.0);
        for share in [0.0, 0.15, 0.9] {
            let bounced = free.plus(&gained, 1.0 + share);
            let mut after = state;
            after.chassis.velocity = turn.rotate(bounced.linear);
            after.chassis.angular_velocity = turn.rotate(bounced.angular);
            for wheel in 0..4 {
                after.chassis.travel_speed[wheel] -= (bounced.plus(&free, -1.0)).at(hubs[wheel]).z;
            }
            let (energy, new) = (totals(&car, &state).2, totals(&car, &after).2);
            assert!(new <= energy * (1.0 + 1e-6), "case {case}, share {share}: {energy} to {new}");
        }
        // Rounds that come to an end leave nothing that closes. Some of these cases wedge the car in from all sides.
        if contacts[..count].iter().all(|contact| contact.closing(&motion) < contact.allowed(DT) + 1e-3) {
            stopped += 1;
        }
    }
    assert!(stopped > 4700, "{stopped}");
}

/// How far the deepest point of the body is behind a wall in m, below 0 if none is.
fn depth(car: &Car, yard: &Yard, state: &State) -> f64 {
    let mut most = f64::NEG_INFINITY;
    for post in car.body.posts(car.chassis.mass_height) {
        for end in [post.low, post.high, post.roof.unwrap_or(post.low)] {
            let point = state.chassis.position + state.chassis.orientation.rotate(end);
            for (foot, normal) in yard.walls {
                most = most.max((*foot - point).dot(*normal));
            }
        }
    }
    most
}

/// What is seen on the way of a car that is left alone or driven with one input.
struct Seen {
    deepest: f64,
    blows: Vec<Blow>,
}

fn watch(car: &Car, yard: &Yard, state: &mut State, input: &ControlInput, steps: usize) -> Seen {
    let mut seen = Seen { deepest: f64::NEG_INFINITY, blows: Vec::new() };
    let mut last = state.last_blow;
    for _ in 0..steps {
        step(car, yard, state, input).unwrap();
        seen.deepest = seen.deepest.max(depth(car, yard, state));
        if state.last_blow != last {
            last = state.last_blow;
            seen.blows.extend(last);
        }
    }
    seen
}

fn moving(heading: f64, course: f64, speed: f64, yaw_rate: f64) -> State {
    let mut state = rolling_at(speed * (course - heading).cos());
    state.chassis.orientation = Quat::about(UP, heading);
    state.chassis.velocity = Quat::about(UP, course).rotate(FORWARD) * speed;
    state.chassis.angular_velocity.z = yaw_rate;
    neutral(&mut state);
    state
}

fn heading(state: &State) -> f64 {
    let nose = state.chassis.orientation.rotate(FORWARD);
    nose.y.atan2(nose.x)
}

#[test]
fn a_wall_stops_the_car_at_any_speed() {
    let car = car();
    let walls = ahead(4.0);
    let yard = Yard { walls: &walls };
    for speed in [2.0, 7.0, 25.0, 70.0] {
        let mut state = moving(0.0, 0.0, speed, 0.0);
        let steps = (1.9 / speed / DT) as usize + 300;
        let seen = watch(&car, &yard, &mut state, &REST, steps);
        assert!(seen.deepest < 0.001, "{speed}: {}", seen.deepest);
        // It comes with its speed less a little rolling resistance, and there is one blow.
        assert!(seen.blows.len() == 1 && near(seen.blows[0].speed, speed, 0.15 + 0.01 * speed), "{speed}: {:?}", seen.blows);
        let back = -state.chassis.velocity.x;
        assert!(back > 0.0 && back < 0.2 * speed, "{speed}: {back}");
        assert!(heading(&state).abs() < 0.01 && state.chassis.position.y.abs() < 0.01);
    }
}

/// Flat on the side, on each corner, backwards and spinning, at up to 70 m/s.
#[test]
fn no_way_into_a_wall_gets_through_it_or_faults() {
    let car = car();
    let walls = beside(4.0);
    let yard = Yard { walls: &walls };
    for speed in [5.0, 20.0, 45.0, 70.0] {
        for heading in 0..12 {
            for course in [0.1, 0.5, 1.2, FRAC_PI_2] {
                for yaw_rate in [0.0, 6.0, -12.0] {
                    let mut state = moving(heading as f64 * PI / 6.0, course, speed, yaw_rate);
                    let start = totals(&car, &state).2;
                    let seen = watch(&car, &yard, &mut state, &REST, 1500);
                    let name = format!("{speed} {heading} {course} {yaw_rate}");
                    assert!(seen.deepest < 0.005, "{name}: {}", seen.deepest);
                    assert!(totals(&car, &state).2 < start, "{name}");
                    let up = state.chassis.orientation.rotate(UP).z;
                    assert!(up > 0.6, "{name}: {up}");
                }
            }
        }
    }
}

/// It is narrower than the car, so only the middle of the nose, the tail or a side may meet it.
#[test]
fn the_end_of_a_wall_does_not_get_into_the_car() {
    let car = car();
    for angle in [0.0, 0.5, FRAC_PI_2, 2.4, PI] {
        for y in [-0.7, -0.3, 0.0, 0.3, 0.7] {
            let mut near = Segment::UNKNOWN;
            for speed in [2.0, 15.0, 40.0] {
                let road = WallEnd { y };
                let mut state = moving(angle, 0.0, speed, 0.0);
                let mut most = f64::NEG_INFINITY;
                for _ in 0..1500 {
                    step(&car, &road, &mut state, &REST).unwrap();
                    // All along the car's axis, which no blow bends.
                    for i in 0..=20 {
                        let along = car.body.tail + (car.body.nose - car.body.tail) * i as f64 / 20.0;
                        let point = state.chassis.position + state.chassis.orientation.rotate(vec3(along, 0.0, 0.0));
                        most = most.max(road.barrier(point, &mut near).unwrap().depth);
                    }
                }
                assert!(most < 0.1, "turned by {angle}, {y} aside at {speed} m/s: {most} m deep");
            }
        }
    }
}

#[test]
fn a_mirrored_blow_gives_the_mirrored_motion() {
    let car = car();
    let (left, right) = (beside(3.0), [(vec3(0.0, -3.0, 0.0), vec3(0.0, 1.0, 0.0))]);
    let (mut one, mut other) = (moving(0.4, 0.4, 25.0, 1.0), moving(-0.4, -0.4, 25.0, -1.0));
    let a = watch(&car, &Yard { walls: &left }, &mut one, &REST, 600);
    let b = watch(&car, &Yard { walls: &right }, &mut other, &REST, 600);
    assert!(a.blows.len() == b.blows.len() && !a.blows.is_empty());
    let (p, q) = (one.chassis, other.chassis);
    assert!(near(p.position.x, q.position.x, 1e-3) && near(p.position.y, -q.position.y, 1e-3));
    assert!(near(p.angular_velocity.z, -q.angular_velocity.z, 1e-2));
}

/// Along the wall at 25 m/s with the wheels turned a little into it.
#[test]
fn scraping_slows_the_car_and_is_no_new_blow() {
    let car = car();
    let walls = beside(1.0);
    let yard = Yard { walls: &walls };
    let mut state = moving(0.0, 0.0, 25.0, 0.0);
    let into = ControlInput { steering: 0.05, ..REST };
    let first = watch(&car, &yard, &mut state, &into, 1500);
    let before = state.chassis;
    let later = watch(&car, &yard, &mut state, &into, 1000);
    assert!(first.deepest < 0.002 && later.deepest < 0.002 && later.blows.is_empty(), "{:?}", later.blows);
    let slowed = before.velocity.x - state.chassis.velocity.x;
    assert!(slowed > 0.5 && slowed < 4.0, "{slowed}");
    assert!(heading(&state).abs() < 0.05 && near(state.chassis.position.y, 1.0 - 0.86, 0.05));
    // Steering away takes it off the wall.
    let away = ControlInput { steering: -0.05, ..REST };
    let left = watch(&car, &yard, &mut state, &away, 1500);
    assert!(left.blows.is_empty() && state.chassis.position.y < -0.5, "{}", state.chassis.position.y);
}

#[test]
fn a_car_leans_on_a_wall_and_backs_out_again() {
    let car = car();
    let walls = ahead(2.6);
    let yard = Yard { walls: &walls };
    let mut state = at_rest();
    // Half a metre of run-up in first gear, and then against the wall with spinning wheels.
    let throttle = ControlInput { throttle: 0.6, ..REST };
    let seen = watch(&car, &yard, &mut state, &throttle, 3000);
    assert!(seen.deepest < 0.002 && seen.blows.len() <= 2, "{:?}", seen.blows);
    let there = state.chassis.position;
    let seen = watch(&car, &yard, &mut state, &throttle, 3000);
    assert!(seen.blows.is_empty() && (state.chassis.position - there).length() < 0.02);
    // Neutral, then reverse.
    watch(&car, &yard, &mut state, &REST, 1000);
    let mut back = ControlInput { shift_down: 1, ..REST };
    watch(&car, &yard, &mut state, &back, 300);
    back.shift_down = 2;
    watch(&car, &yard, &mut state, &back, 300);
    assert!(state.powertrain.gear == -1);
    back.throttle = 0.3;
    watch(&car, &yard, &mut state, &back, 2000);
    assert!(state.chassis.position.x < there.x - 1.0);
}

/// Walls on both sides of a lane that is 20 cm wider than the car, and one in which it can't turn round.
#[test]
fn walls_on_both_sides_hold_the_car() {
    let car = car();
    for (half, yaw_rate) in [(0.96, 0.5), (1.5, 8.0)] {
        let walls = [beside(half)[0], (vec3(0.0, -half, 0.0), UP.cross(FORWARD))];
        let yard = Yard { walls: &walls };
        let mut state = moving(0.0, 0.0, 30.0, yaw_rate);
        let seen = watch(&car, &yard, &mut state, &REST, 3000);
        assert!(seen.deepest < 0.005 && !seen.blows.is_empty(), "{half}: {}", seen.deepest);
        assert!(state.chassis.velocity.x > 1.0 && state.chassis.velocity.x < 29.6, "{half}: {:?}", state.chassis);
    }
}

/// A round wall, seen from inside or from outside.
struct Round {
    radius: f64,
    is_inside: bool,
}

impl Road for Round {
    fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
        FLAT.ground(point, near)
    }

    fn barrier(&self, point: Vec3, _near: &mut Segment) -> Option<Barrier> {
        let out = vec3(point.x, point.y, 0.0).normalized_or(FORWARD);
        let distance = point.dot(out);
        let face = out * self.radius + UP * point.z;
        let side = if self.is_inside { -1.0 } else { 1.0 };
        Some(Barrier { point: face, normal: out * side, depth: (self.radius - distance) * side })
    }
}

#[test]
fn a_car_follows_a_round_wall() {
    let car = car();
    // Inside a circle of 30 m at 20 m/s: it scrapes round and stays in.
    let bowl = Round { radius: 30.0, is_inside: true };
    let mut state = moving(FRAC_PI_2, FRAC_PI_2, 20.0, 0.0);
    state.chassis.position.x = 28.0;
    for _ in 0..4000 {
        step(&car, &bowl, &mut state, &REST).unwrap();
        let away = vec3(state.chassis.position.x, state.chassis.position.y, 0.0).length();
        assert!(away < 30.0 - 0.8);
    }
    assert!(state.chassis.velocity.length() > 3.0);
    // Past a column of 5 m that pokes into its side: the posts are 2.6 m apart at most, so 17 cm of it may.
    let column = Round { radius: 5.0, is_inside: false };
    let mut state = moving(0.0, 0.0, 20.0, 0.0);
    state.chassis.position = vec3(-10.0, -5.5, 0.46);
    for _ in 0..1000 {
        step(&car, &column, &mut state, &REST).unwrap();
        let near = vec3(state.chassis.position.x, state.chassis.position.y, 0.0).length();
        assert!(near > 5.0 + 0.86 - 0.18, "{near}");
    }
    assert!(state.chassis.position.x > 3.0 && state.chassis.position.y < -5.6);
}

/// A wall that isn't touched changes nothing, to the last bit.
#[test]
fn a_wall_beside_the_car_changes_nothing() {
    let car = car();
    let walls = beside(1.2);
    let (mut one, mut other) = (rolling_at(20.0), rolling_at(20.0));
    let input = ControlInput { throttle: 0.4, ..REST };
    for _ in 0..1000 {
        step(&car, &Yard { walls: &walls }, &mut one, &input).unwrap();
        step(&car, &FLAT, &mut other, &input).unwrap();
    }
    assert!(one == other && hash(&one) == hash(&other) && one.last_blow.is_none());
}

pub(super) fn turned(axis: Vec3, angle: f64, height: f64) -> State {
    let mut state = at_rest();
    state.chassis.orientation = Quat::about(axis, angle);
    state.chassis.position = vec3(0.0, 0.0, height);
    neutral(&mut state);
    state
}

/// The lowest point of the body over level ground.
fn clearance(car: &Car, state: &State) -> f64 {
    let mut least = f64::INFINITY;
    for post in car.body.posts(car.chassis.mass_height) {
        for end in [post.low, post.high, post.roof.unwrap_or(post.low)] {
            least = least.min((state.chassis.position + state.chassis.orientation.rotate(end)).z);
        }
    }
    least
}

#[test]
fn a_car_lies_on_its_roof_and_its_side() {
    let car = car();
    for (angle, height) in [(PI, 1.4), (FRAC_PI_2, 1.4), (-FRAC_PI_2, 1.4), (2.4, 1.8), (-2.0, 1.6)] {
        let mut state = turned(FORWARD, angle, height);
        for _ in 0..6000 {
            step(&car, &FLAT, &mut state, &REST).unwrap();
            assert!(clearance(&car, &state) > -0.01, "{angle}: {}", clearance(&car, &state));
        }
        let there = state.chassis;
        assert!(there.orientation.rotate(UP).z < 0.3, "{angle}");
        // It lies there with its whole weight on the body, and no wheel pushes it.
        let last = step(&car, &FLAT, &mut state, &REST).unwrap();
        let up = there.orientation.rotate(last.acceleration);
        assert!(near(up.z, GRAVITY, 0.5) && last.loads == [0.0; 4], "{angle}: {up:?} {:?}", last.loads);
        for _ in 0..10_000 {
            step(&car, &FLAT, &mut state, &ControlInput { throttle: 1.0, steering: 1.0, ..REST }).unwrap();
        }
        assert!((state.chassis.position - there.position).length() < 0.01, "{angle}");
        assert!(state.last_blow.is_none());
    }
}

/// Friction of 0.45 stops it from 20 m/s in 400 / (2 * 0.45 * 9.81) = 45.3 m.
#[test]
fn a_car_slides_on_its_roof_and_its_side() {
    let car = car();
    for angle in [PI, FRAC_PI_2] {
        let mut state = turned(FORWARD, angle, 1.4);
        for _ in 0..3000 {
            step(&car, &FLAT, &mut state, &REST).unwrap();
        }
        let start = state.chassis.position;
        state.chassis.velocity = vec3(20.0, 0.0, 0.0);
        for _ in 0..8000 {
            step(&car, &FLAT, &mut state, &REST).unwrap();
        }
        let way = (state.chassis.position - start).length();
        assert!(state.chassis.velocity.length() < 0.001 && near(way, 45.3, 2.3), "{angle}: {way}");
    }
}

/// Next to a wall that its tail would be in, so it also has to come out of that.
#[test]
fn a_car_that_rolled_over_is_put_back_and_drives_off() {
    let car = car();
    let walls = beside(1.0);
    let yard = Yard { walls: &walls };
    let mut state = turned(FORWARD, 2.4, 1.8);
    for _ in 0..3000 {
        step(&car, &yard, &mut state, &REST).unwrap();
    }
    assert!(has_rolled_over(&state));
    let there = state.chassis;
    state = standing(&car, &yard, there.position, vec3(1.0, -0.2, 0.0));
    assert!(!has_rolled_over(&state) && (state.chassis.position - there.position).z.abs() < 1.0);
    for _ in 0..3000 {
        step(&car, &yard, &mut state, &ControlInput { throttle: 0.5, ..REST }).unwrap();
    }
    assert!(!has_rolled_over(&state) && state.chassis.velocity.x > 5.0, "{:?}", state.chassis);
    assert!(depth(&car, &yard, &state) < 0.01);
}

/// Thrown at the ground in any way, it comes to rest without a fault, and never gets into it by more than 2 cm.
#[test]
fn a_car_that_rolls_over_comes_to_rest() {
    let car = car();
    let mut random = Random(0x1234_5678_9ABC_DEF1);
    let mut upside_down = 0;
    for case in 0..40 {
        let mut state = tumbling(&mut random);
        state.chassis.position = vec3(0.0, 0.0, 3.0);
        neutral(&mut state);
        for _ in 0..20_000 {
            step(&car, &FLAT, &mut state, &ControlInput { brake: 1.0, ..REST }).unwrap();
            assert!(clearance(&car, &state) > -0.02, "{case}: {}", clearance(&car, &state));
        }
        assert!(state.chassis.velocity.length() < 0.01, "{case}: {:?}", state.chassis);
        if state.chassis.orientation.rotate(UP).z < 0.3 {
            upside_down += 1;
        }
    }
    assert!(upside_down > 5 && upside_down < 35, "{upside_down}");
}

/// A ridge across the road, as sharp as a roof: 0.2 m high and 1 m wide.
struct Ridge;

impl Road for Ridge {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let height = (0.2 - 0.4 * (point.x - 10.0).abs()).max(0.0);
        let normal = if height > 0.0 { vec3(0.4 * (point.x - 10.0).signum(), 0.0, 1.0).normalized_or(UP) } else { UP };
        Ground::even(vec3(point.x, point.y, height), normal, Surface::ASPHALT)
    }
}

#[test]
fn a_car_bottoms_out_and_goes_on() {
    let car = car();
    // From 2 m up, which is 6.3 m/s, the floor hits the ground.
    let mut state = at_rest();
    state.chassis.position.z += 2.0;
    let mut least = f64::INFINITY;
    for _ in 0..6000 {
        step(&car, &FLAT, &mut state, &REST).unwrap();
        least = least.min(clearance(&car, &state));
    }
    assert!(least.abs() < 0.005 && near(state.chassis.position.z, 0.46, 0.005), "{least}");

    // Over the ridge at 8 m/s.
    let mut state = moving(0.0, 0.0, 8.0, 0.0);
    for _ in 0..4000 {
        step(&car, &Ridge, &mut state, &REST).unwrap();
    }
    assert!(state.chassis.position.x > 20.0 && near(state.chassis.position.z, 0.46, 0.01));
}

#[test]
fn a_bad_wall_faults() {
    let car = car();
    for (depth, normal) in [(f64::NAN, UP), (-1.0, vec3(0.0, f64::INFINITY, 0.0))] {
        struct Bad(Barrier);
        impl Road for Bad {
            fn ground(&self, point: Vec3, near: &mut Segment) -> Ground {
                FLAT.ground(point, near)
            }
            fn barrier(&self, _point: Vec3, _near: &mut Segment) -> Option<Barrier> {
                Some(self.0)
            }
        }
        let mut state = at_rest();
        let bad = Bad(Barrier { point: ZERO, normal, depth });
        assert!(step(&car, &bad, &mut state, &REST) == Err(Fault::NotFinite));
    }
}

/// A car that is put into a wall is moved out of it, and doesn't shoot away.
#[test]
fn a_car_that_starts_in_a_wall_is_moved_out() {
    let car = car();
    let walls = beside(0.5);
    let yard = Yard { walls: &walls };
    let mut state = at_rest();
    assert!(near(depth(&car, &yard, &state), 0.36, 1e-9));
    for _ in 0..2000 {
        step(&car, &yard, &mut state, &REST).unwrap();
        assert!(state.chassis.velocity.length() < 0.5);
    }
    assert!(depth(&car, &yard, &state) < 0.003 && state.last_blow.is_none());
}

#[test]
fn a_snapshot_tells_of_a_blow() {
    let car = car();
    let walls = ahead(3.0);
    let yard = Yard { walls: &walls };
    let mut observer = Observer::new(&car);
    let mut state = moving(0.0, 0.0, 10.0, 0.0);
    let mut last = observer.begin(&car, &yard, &state);
    assert!(last.last_blow.is_none());
    for _ in 0..200 {
        let feedback = step(&car, &yard, &mut state, &REST).unwrap();
        last = observer.after(&car, &yard, &state, &REST, &feedback);
        assert!(last.last_blow == state.last_blow);
    }
    // The nose has 0.9 m to go: 90 ms.
    let blow = last.last_blow.unwrap();
    assert!(blow.tick > 85 && blow.tick < 95 && near(blow.speed, 10.0, 0.2) && last.tick == 200);
}
