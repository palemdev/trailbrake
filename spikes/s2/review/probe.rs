//! The S2 review's own manoeuvres and invariants. Shares nothing with s2_simlab.

use s2_chassis::{advance, contacts, Ground, WheelForce};
use s2_math::{vec3, Quat, Vec3, ZERO};
use s2_sim::{step, Car, ControlInput, Feedback, Plane, State, DT};

const FLAT: Plane = Plane { normal: Vec3 { x: 0.0, y: 0.0, z: 1.0 }, grip: 1.0 };
const KMH: f64 = 1.0 / 3.6;

struct Sim<'a> {
    car: &'a Car,
    s: State,
    f: Feedback,
    i: ControlInput,
    t: f64,
    sum: f64,
}

impl<'a> Sim<'a> {
    fn new(car: &'a Car, v: f64, gear: i32) -> Sim<'a> {
        let mut s = s2_sim::initial(car);
        s.chassis.velocity = vec3(v, 0.0, 0.0);
        let r = [0.2945, 0.2945, 0.2936, 0.2936];
        for w in 0..4 {
            s.powertrain.wheel_spin[w] = v / r[w];
        }
        s.powertrain.gear = gear;
        s.powertrain.next_gear = gear;
        if gear > 0 {
            let ratio = car.powertrain.gear_ratios[gear as usize - 1] * car.powertrain.final_ratio;
            s.powertrain.engine_speed = (v / r[2] * ratio).max(car.powertrain.idle_speed);
        }
        let i = ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 };
        let f = Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: ZERO };
        Sim { car, s, f, i, t: 0.0, sum: 0.0 }
    }
    fn go(&mut self) {
        self.f = step(self.car, &FLAT, &mut self.s, &self.i).expect("fault");
        self.t += DT;
    }
    fn v(&self) -> f64 {
        self.s.chassis.velocity.length()
    }
    fn body(&self, v: Vec3) -> Vec3 {
        self.s.chassis.orientation.inverse().rotate(v)
    }
    fn hold(&mut self, target: f64) {
        let e = target - self.v();
        self.sum = (self.sum + 0.5 * e * DT).clamp(0.0, 1.0);
        self.i.throttle = (self.sum + 0.5 * e).clamp(0.0, 1.0);
    }
    fn steer(&mut self, angle: f64) {
        self.i.steering = angle / self.car.chassis.steering_lock;
    }
}

fn load_car() -> Car {
    s2_data::parse_car(&std::fs::read_to_string("data/roadster.car").unwrap()).ok().unwrap()
}

fn at_rest(car: &Car) {
    println!("REST");
    let mut s = Sim::new(car, 0.0, 0);
    s.i.brake = 1.0;
    while s.t < 5.0 {
        s.go();
    }
    let nose = s.s.chassis.orientation.rotate(vec3(1.0, 0.0, 0.0)).z;
    println!("  height {:.5} m, nose up {:.3} mrad, loads {:.1?}, travel {:.5?}", s.s.chassis.position.z, nose * 1e3, s.f.loads, s.s.chassis.travel);
}

fn launch(car: &Car, shift_at: f64, is_verbose: bool) -> f64 {
    let mut s = Sim::new(car, 0.0, 1);
    s.i.throttle = 1.0;
    let (mut shifts, mut next) = (String::new(), 0.0);
    while s.v() < 100.0 * KMH {
        let p = &s.s.powertrain;
        if p.engine_speed > shift_at && p.gear == p.next_gear && p.gear < 6 && s.i.shift_up == p.seen_up {
            s.i.shift_up += 1;
            shifts += &format!(" gear {} at {:.1} km/h, {:.2} s;", p.gear, s.v() / KMH, s.t);
        }
        if is_verbose && s.t >= next && s.t < 1.05 {
            let p = &s.s.powertrain;
            let cage = 0.5 * (p.wheel_spin[2] + p.wheel_spin[3]);
            println!("    t {:.2} v {:5.2} engine {:5.1} gearbox {:5.1} rad/s, wheel slip speed {:.2} m/s, felt ax {:.2}", s.t, s.v(), p.engine_speed, cage * 13.53, cage * 0.2945 - s.v(), s.f.acceleration.x);
            next += 0.1;
        }
        s.go();
    }
    println!("  shift at {shift_at:.0} rad/s: {:.3} s, {:.1} m;{shifts}", s.t, s.s.chassis.position.x);
    s.t
}

fn top_speed(car: &Car) {
    let mut s = Sim::new(car, 62.0, 6);
    s.i.throttle = 1.0;
    while s.t < 120.0 {
        s.go();
    }
    let p = &s.s.powertrain;
    println!("TOP SPEED {:.2} m/s = {:.1} km/h, engine {:.1} rad/s = {:.0} rpm", s.v(), s.v() / KMH, p.engine_speed, p.engine_speed * 9.5493);
}

/// Pedal in proportion to the front axle's load, from a neutral cruise at 100 km/h, as in predict.py.
fn braking(car: &Car) {
    let mut best = (1e9, 0.0);
    for k in 28..46 {
        let p = k as f64 / 50.0;
        let mut s = Sim::new(car, 100.0 * KMH, 0);
        while s.v() > 0.05 && s.t < 20.0 {
            s.i.brake = if s.t < DT { p * 0.7 } else { (p * (s.f.loads[0] + s.f.loads[1]) / 6639.0).min(1.0) };
            s.go();
        }
        if s.s.chassis.position.x < best.0 {
            best = (s.s.chassis.position.x, p);
        }
    }
    println!("BRAKING 100 to 0, threshold driver: {:.2} m at pedal {:.2}", best.0, best.1);
}

fn steady_turn(car: &Car, angle: f64) -> (f64, f64) {
    let mut s = Sim::new(car, 20.0, 4);
    let (mut ay, mut n) = (0.0, 0.0);
    while s.t < 12.0 {
        s.hold(20.0);
        s.steer(angle * (s.t / 0.5).min(1.0));
        s.go();
        if s.t > 10.0 {
            ay += s.v() * s.s.chassis.angular_velocity.z;
            n += 1.0;
        }
    }
    let v = s.body(s.s.chassis.velocity);
    (ay / n, v.y.atan2(v.x))
}

fn skidpad(name: &str, car: &Car) {
    let radius = 50.0;
    let mut s = Sim::new(car, 14.0, 3);
    s.s.chassis.angular_velocity = vec3(0.0, 0.0, 14.0 / radius);
    let (mut integral, mut last) = (0.0, 0.0);
    let mut best = (0.0, String::new());
    let (mut mean, mut course) = (0.0, f64::NAN);
    while s.t < 150.0 {
        let p = s.s.chassis.position;
        let e = ((p.x * p.x) + (p.y - radius) * (p.y - radius)).sqrt() - radius;
        let rate = if s.t < 2.0 * DT { 0.0 } else { (e - last) / DT };
        last = e;
        integral += 0.02 * e * DT;
        let angle = 2.35 / radius + 0.004 * 9.0 * (s.v() / 20.0).powi(2) + integral + 0.02 * e + 0.03 * rate;
        s.steer(angle.min(0.5));
        s.hold(14.0 + 0.08 * s.t);
        s.go();
        let v = s.s.chassis.velocity;
        let now = v.y.atan2(v.x);
        if !course.is_nan() {
            let mut turn = now - course;
            if turn < -3.0 {
                turn += 2.0 * std::f64::consts::PI;
            }
            mean += (s.v() * turn / DT - mean) * DT / 0.4;
        }
        course = now;
        if e.abs() > 1.0 && s.t > 5.0 {
            break;
        }
        if s.t > 5.0 && mean > best.0 && e.abs() < 0.5 {
            let b = s.body(v);
            let w = s.s.powertrain.wheel_spin;
            best = (mean, format!("at {:.2} m/s, radius {:.2}, steer {:.3}, sideslip {:.3}, loads {:.0?}, rear spin l {:.1} r {:.1}", s.v(), radius + e, s.i.steering * car.chassis.steering_lock, b.y.atan2(b.x), s.f.loads, w[2], w[3]));
        }
    }
    println!("  {name:18} {:.2} m/s^2 = {:.3} g {}", best.0, best.0 / 9.81, best.1);
}

fn step_steer(name: &str, car: &Car, v: f64, angle: f64) {
    let mut s = Sim::new(car, v, 4);
    while s.t < 6.0 {
        s.hold(v);
        s.go();
    }
    let start = s.t;
    s.steer(angle);
    let mut trace: Vec<f64> = Vec::new();
    while s.t < start + 4.0 {
        s.go();
        trace.push(s.s.chassis.angular_velocity.z);
    }
    let end = trace[1400..1600].iter().sum::<f64>() / 200.0;
    let at = |share: f64| trace.iter().position(|r| *r >= share * end).unwrap() as f64;
    let most = trace.iter().cloned().fold(0.0, f64::max);
    println!("  {name:8} {v:.0} m/s {angle:.3} rad: gain {:.3} 1/s, rise 10-90% {:.0} ms, t90 {:.0} ms, over {:.1}%", end / angle, at(0.9) - at(0.1), at(0.9), (most / end - 1.0) * 100.0);
}

struct Dice(u64);
impl Dice {
    fn roll(&mut self, size: f64) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0) * size
    }
    fn vec(&mut self, size: f64) -> Vec3 {
        vec3(self.roll(size), self.roll(size), self.roll(size))
    }
}

/// Newton and Euler for the whole car as five bodies, from outside: the change of its linear and angular momentum
/// over a tiny step against the forces at the contact points, gravity, air and the moments from the axles.
fn momentum(car: &Car) {
    let p = &car.chassis;
    let mut dice = Dice(88172645463325252);
    let masses = [p.front.unsprung_mass, p.front.unsprung_mass, p.rear.unsprung_mass, p.rear.unsprung_mass];
    let measure = |s: &s2_chassis::ChassisState| {
        let hubs = s2_chassis::wheel_centres(p, s);
        let up = s.orientation.rotate(vec3(0.0, 0.0, 1.0));
        let mut linear = s.velocity * p.sprung_mass;
        let w = s.orientation.inverse().rotate(s.angular_velocity);
        let own = s.orientation.rotate(vec3(p.inertia.x * w.x, p.inertia.y * w.y, p.inertia.z * w.z));
        let mut angular = own + s.position.cross(linear);
        for i in 0..4 {
            let v = s.velocity + s.angular_velocity.cross(hubs[i] - s.position) + up * s.travel_speed[i];
            linear += v * masses[i];
            angular += hubs[i].cross(v * masses[i]);
        }
        (linear, angular)
    };
    let (mut worst_force, mut worst_moment) = (0.0_f64, 0.0_f64);
    for _ in 0..2000 {
        let mut s = s2_chassis::initial(p);
        s.orientation = Quat::about(dice.vec(1.0).normalized_or(vec3(0.0, 0.0, 1.0)), dice.roll(0.4));
        s.velocity = dice.vec(30.0);
        s.angular_velocity = dice.vec(2.0);
        for i in 0..4 {
            s.travel[i] = dice.roll(0.05);
            s.travel_speed[i] = dice.roll(1.0);
        }
        let normal = vec3(dice.roll(0.1), dice.roll(0.1), 1.0).normalized_or(vec3(0.0, 0.0, 1.0));
        let hubs = s2_chassis::wheel_centres(p, &s);
        let ground = |i: usize| Ground { point: hubs[i] - normal * (0.25 + 0.01 * i as f64), normal, grip: 1.0 };
        let c = contacts(p, &s, dice.roll(1.0), &[ground(0), ground(1), ground(2), ground(3)]);
        let mut f = [WheelForce { forward: 0.0, left: 0.0, aligning: 0.0, axle_torque: 0.0 }; 4];
        for one in &mut f {
            *one = WheelForce { forward: dice.roll(4e3), left: dice.roll(4e3), aligning: dice.roll(100.0), axle_torque: dice.roll(1e3) };
        }
        let v = s.orientation.inverse().rotate(s.velocity);
        let (lf, lr) = (p.downforce_front * v.x * v.x, p.downforce_rear * v.x * v.x);
        let (nose, up) = (s.orientation.rotate(vec3(1.0, 0.0, 0.0)), s.orientation.rotate(vec3(0.0, 0.0, 1.0)));
        let weight = vec3(0.0, 0.0, -9.81);
        let mut force = s.velocity * (-p.drag * s.velocity.length()) - up * (lf + lr) + weight * p.sprung_mass;
        let mut moment = s.position.cross(force) + nose.cross(up * -1.0) * (lf * p.front.position + lr * p.rear.position);
        for i in 0..4 {
            let here = c[i].forward * f[i].forward + c[i].left * f[i].left + normal * c[i].load;
            let axis = c[i].left * c[i].camber.cos() - normal * c[i].camber.sin();
            // What spins the wheel doesn't reach the chassis, and what the shaft gives it comes back.
            let spun = axis * (axis.dot((c[i].point - hubs[i]).cross(here)) + f[i].axle_torque);
            force += here + weight * masses[i];
            moment += c[i].point.cross(here) + normal * f[i].aligning - spun + hubs[i].cross(weight * masses[i]);
        }
        let dt = 1e-7;
        let before = measure(&s);
        advance(p, &mut s, &c, &f, dt);
        let after = measure(&s);
        worst_force = worst_force.max(((after.0 - before.0) * (1.0 / dt) - force).length());
        worst_moment = worst_moment.max(((after.1 - before.1) * (1.0 / dt) - moment).length());
    }
    println!("MOMENTUM of the five bodies, 2000 random states: worst residual {worst_force:.4} N, {worst_moment:.4} N m");
}

/// The same from the side of energy, which also sees the forces inside the suspension: what the ground, the air and
/// gravity put in at the speeds that `contacts` reports, less what struts store and dampers burn.
fn power(car: &Car) {
    let p = &car.chassis;
    let mut dice = Dice(1234567890123457);
    let energy = |s: &s2_chassis::ChassisState| {
        let hubs = s2_chassis::wheel_centres(p, s);
        let up = s.orientation.rotate(vec3(0.0, 0.0, 1.0));
        let w = s.orientation.inverse().rotate(s.angular_velocity);
        let mut e = 0.5 * p.sprung_mass * s.velocity.dot(s.velocity);
        e += 0.5 * (p.inertia.x * w.x * w.x + p.inertia.y * w.y * w.y + p.inertia.z * w.z * w.z);
        for i in 0..4 {
            let v = s.velocity + s.angular_velocity.cross(hubs[i] - s.position) + up * s.travel_speed[i];
            e += 0.5 * if i < 2 { p.front.unsprung_mass } else { p.rear.unsprung_mass } * v.dot(v);
        }
        e
    };
    let mut worst = 0.0_f64;
    for _ in 0..2000 {
        let mut s = s2_chassis::initial(p);
        s.orientation = Quat::about(dice.vec(1.0).normalized_or(vec3(0.0, 0.0, 1.0)), dice.roll(0.3));
        s.velocity = dice.vec(5.0);
        s.angular_velocity = dice.vec(2.0);
        for i in 0..4 {
            s.travel[i] = dice.roll(0.05);
            s.travel_speed[i] = dice.roll(1.0);
        }
        let normal = vec3(dice.roll(0.1), dice.roll(0.1), 1.0).normalized_or(vec3(0.0, 0.0, 1.0));
        let hubs = s2_chassis::wheel_centres(p, &s);
        let ground = |i: usize| Ground { point: hubs[i] - normal * (0.25 + 0.01 * i as f64), normal, grip: 1.0 };
        let c = contacts(p, &s, dice.roll(1.0), &[ground(0), ground(1), ground(2), ground(3)]);
        let mut f = [WheelForce { forward: 0.0, left: 0.0, aligning: 0.0, axle_torque: 0.0 }; 4];
        for one in &mut f {
            *one = WheelForce { forward: dice.roll(4e3), left: dice.roll(4e3), aligning: dice.roll(100.0), axle_torque: dice.roll(1e3) };
        }
        let up = s.orientation.rotate(vec3(0.0, 0.0, 1.0));
        let nose = s.orientation.rotate(vec3(1.0, 0.0, 0.0));
        let v = s.velocity.dot(nose);
        let mut watts = -p.drag * s.velocity.length().powi(3) - 9.81 * p.sprung_mass * s.velocity.z;
        for (a, lift) in [(&p.front, p.downforce_front), (&p.rear, p.downforce_rear)] {
            let there = s.velocity + s.angular_velocity.cross(nose * a.position);
            watts -= lift * v * v * there.dot(up);
        }
        for i in 0..4 {
            let a = if i < 2 { &p.front } else { &p.rear };
            let hub = s.velocity + s.angular_velocity.cross(hubs[i] - s.position) + up * s.travel_speed[i];
            let axis = c[i].left * c[i].camber.cos() - normal * c[i].camber.sin();
            watts += f[i].forward * c[i].speed_forward + f[i].left * c[i].speed_left + c[i].load * hub.dot(normal);
            watts += f[i].aligning * s.angular_velocity.dot(normal) - f[i].axle_torque * s.angular_velocity.dot(axis);
            watts -= 9.81 * a.unsprung_mass * hub.z;
            let share = if i < 2 { 1.105 / 2.35 } else { 1.245 / 2.35 };
            let rate = if s.travel_speed[i] > 0.0 { a.bump_damping } else { a.rebound_damping };
            let mut strut = 0.5 * share * p.sprung_mass * 9.81 + a.spring * s.travel[i] + rate * s.travel_speed[i];
            strut += a.anti_roll * (s.travel[i] - s.travel[i ^ 1]);
            watts -= strut * s.travel_speed[i];
        }
        let dt = 1e-7;
        let before = energy(&s);
        advance(p, &mut s, &c, &f, dt);
        worst = worst.max(((energy(&s) - before) / dt - watts).abs());
    }
    println!("POWER into the five bodies, 2000 random states: worst residual {worst:.3} W");
}

/// What the rear axle does in a steady turn: slips, forces, and the moment against the turn.
fn differential(name: &str, car: &Car, angle: f64) {
    let mut s = Sim::new(car, 20.0, 4);
    while s.t < 12.0 {
        s.hold(20.0);
        s.steer(angle * (s.t / 0.5).min(1.0));
        s.go();
    }
    let hubs = s2_chassis::wheel_centres(&car.chassis, &s.s.chassis);
    let up = vec3(0.0, 0.0, 1.0);
    let g = |i: usize| Ground { point: vec3(hubs[i].x, hubs[i].y, 0.0), normal: up, grip: 1.0 };
    let c = contacts(&car.chassis, &s.s.chassis, s.i.steering, &[g(0), g(1), g(2), g(3)]);
    let mut forward = [0.0; 4];
    for i in 0..4 {
        let t = if i < 2 { &car.front_tyre } else { &car.rear_tyre };
        let y = s.s.tyres[i];
        forward[i] = t.stiffness_forward * c[i].load * y.slip_ratio;
    }
    let torque = |i: usize| (forward[i] + 0.013 * c[i].load) * c[i].rolling_radius;
    let roll = -s.s.chassis.orientation.rotate(vec3(0.0, 1.0, 0.0)).z;
    println!("  {name:8} {angle:.4} rad, ay {:.3}: rear slip ratios {:.5} {:.5}, forces {:.0} {:.0} N, shafts {:.1} {:.1} N m, their difference {:.1}, limit {:.1}, moment {:.0} N m; spins {:.4} {:.4}; throttle {:.3}; roll {:.2} deg, height {:.5}, travel {:.4?}, loads {:.0?}, rack {:.0} N",
        s.v() * s.s.chassis.angular_velocity.z, s.s.tyres[2].slip_ratio, s.s.tyres[3].slip_ratio, forward[2], forward[3], torque(2), torque(3), torque(2) - torque(3),
        car.powertrain.differential_preload + car.powertrain.differential_ramp * (torque(2) + torque(3)) / car.powertrain.efficiency,
        (forward[2] - forward[3]) * 0.75, s.s.powertrain.wheel_spin[2], s.s.powertrain.wheel_spin[3], s.i.throttle, roll.asin().to_degrees(), s.s.chassis.position.z, s.s.chassis.travel, s.f.loads, s.f.rack_force);
}

/// The locking torque when the engine drives and when it brakes, on a stand: wheels at 60 and 61 rad/s in third.
fn stand(car: &Car) {
    let p = &car.powertrain;
    for throttle in [1.0, 0.0] {
        let mut s = s2_powertrain::initial(p);
        s.gear = 3;
        s.next_gear = 3;
        s.wheel_spin = [60.0, 60.0, 60.0, 61.0];
        s.engine_speed = 60.5 * 1.68 * 4.1;
        let i = s2_powertrain::PowertrainInput { throttle, brake: 0.0, shift_up: 0, shift_down: 0, ground_torque: [0.0; 4], rolling_limit: [0.0; 4], dt: 1e-6 };
        let o = s2_powertrain::step(p, &mut s, &i);
        println!("  throttle {throttle}: clutch {:.1} N m, cage {:.1}, shafts {:.1?}, difference {:.1}", o.clutch_torque, o.clutch_torque * 1.68 * 4.1, &o.drive_torque[2..], o.drive_torque[2] - o.drive_torque[3]);
    }
}

/// The same drive from another heading has to give the same motion.
fn headings(car: &Car) {
    let run = |heading: f64| {
        let mut s = Sim::new(car, 25.0, 3);
        let q = Quat::about(vec3(0.0, 0.0, 1.0), heading);
        s.s.chassis.velocity = q.rotate(s.s.chassis.velocity);
        s.s.chassis.orientation = q;
        while s.t < 5.0 {
            s.i.throttle = 0.6;
            s.steer(0.05 * (s.t * 3.0).sin());
            s.i.brake = if s.t > 4.0 { 0.5 } else { 0.0 };
            s.go();
        }
        q.inverse().rotate(s.s.chassis.position)
    };
    println!("HEADING: 5 s weave from 0 and from 2 rad end {:.2e} m apart", (run(0.0) - run(2.0)).length());
}

/// In neutral, with wheels locked or free and any steering, nothing can feed energy in.
fn energy(car: &Car) {
    let p = &car.chassis;
    let mut worst = 0.0_f64;
    for (angle, brake) in [(0.0, 0.0), (0.05, 0.0), (0.3, 0.0), (0.05, 0.5), (0.2, 1.0)] {
        let mut s = Sim::new(car, 25.0, 0);
        let mut last = f64::INFINITY;
        while s.t < 8.0 {
            s.steer(angle);
            s.i.brake = brake;
            s.go();
            if (s.t * 1000.0).round() as u64 % 500 != 0 {
                continue;
            }
            let c = &s.s.chassis;
            let w = s.body(c.angular_velocity);
            let mut e = 500.0 * c.velocity.dot(c.velocity) + 9810.0 * c.position.z;
            e += 0.5 * (p.inertia.x * w.x * w.x + p.inertia.y * w.y * w.y + (p.inertia.z + 232.0) * w.z * w.z);
            for spin in s.s.powertrain.wheel_spin {
                e += 0.5 * spin * spin;
            }
            for (i, a) in [(0, &p.front), (2, &p.rear)] {
                let (l, r) = (c.travel[i], c.travel[i + 1]);
                e += 0.5 * a.spring * (l * l + r * r) + 0.5 * a.anti_roll * (l - r) * (l - r);
            }
            worst = worst.max(e - last);
            last = e;
        }
    }
    println!("ENERGY in neutral: greatest rise over 0.5 s {worst:.1} J");
}

fn coast(car: &Car) {
    let mut s = Sim::new(car, 30.0, 0);
    s.go();
    while s.t < 1.0 {
        s.go();
    }
    let v0 = s.v();
    while s.t < 2.0 {
        s.go();
    }
    let spin = 2.0 / 0.2945_f64.powi(2) + 2.0 / 0.2936_f64.powi(2);
    let v = 0.5 * (v0 + s.v());
    let load = 9810.0 + 0.15 * v * v;
    println!("COAST at {v:.1} m/s in neutral: {:.1} N of resistance, by hand {:.1} N", (v0 - s.v()) * (1000.0 + spin), 0.39 * v * v + 0.013 * load);
}

fn main() {
    let car = load_car();
    at_rest(&car);
    println!("LAUNCH, full throttle, no traction control");
    launch(&car, 0.998 * 785.4, true);
    launch(&car, 0.97 * 785.4, false);
    launch(&car, 0.95 * 785.4, false);
    top_speed(&car);
    braking(&car);
    let mut open = load_car();
    open.powertrain.differential_preload = 0.0;
    open.powertrain.differential_ramp = 0.0;
    let mut no_trail = load_car();
    no_trail.front_tyre.trail = 0.0;
    no_trail.rear_tyre.trail = 0.0;
    let mut neither = load_car();
    neither.powertrain.differential_preload = 0.0;
    neither.powertrain.differential_ramp = 0.0;
    neither.front_tyre.trail = 0.0;
    neither.rear_tyre.trail = 0.0;
    println!("STEADY TURN at 20 m/s");
    for (name, one) in [("as built", &car), ("open", &open), ("no trail", &no_trail), ("neither", &neither)] {
        let mut last = (0.0, 0.0);
        for angle in [0.005, 0.01, 0.011527, 0.02, 0.03, 0.04, 0.05, 0.06] {
            let (ay, beta) = steady_turn(one, angle);
            let k = ((angle - last.0) - 2.35 * (ay - last.1) / 400.0) / (ay - last.1) * 9.81_f64.to_degrees();
            println!("  {name:9} {angle:.4} rad: ay {ay:.3}, sideslip {beta:.4}, local understeer {k:.2} deg/g");
            last = (angle, ay);
        }
    }
    println!("SKIDPAD 50 m");
    skidpad("as built", &car);
    skidpad("open differential", &open);
    skidpad("no trail", &no_trail);
    skidpad("open, no trail", &neither);
    let mut stiff = load_car();
    stiff.chassis.front.anti_roll *= 2.0;
    skidpad("front bar doubled", &stiff);
    // The hub's height serves as the rolling radius too, so the outer wheel's shrinks with its load. Tyres three
    // times as stiff cut that to a third, which is nearer to a real tyre, and change little else in a steady turn.
    let mut round = load_car();
    round.chassis.front.tyre_stiffness *= 3.0;
    round.chassis.rear.tyre_stiffness *= 3.0;
    assert!(round.chassis.is_valid());
    skidpad("radius sinks 1/3", &round);
    for angle in [0.005, 0.01, 0.02] {
        println!("  radius sinks 1/3, 20 m/s, {angle} rad: ay {:.3}", steady_turn(&round, angle).0);
    }
    round.powertrain.differential_preload = 0.0;
    round.powertrain.differential_ramp = 0.0;
    skidpad("same, open", &round);
    println!("STEP STEER");
    for (name, one) in [("as built", &car), ("open", &open)] {
        step_steer(name, one, 20.0, 0.02);
        step_steer(name, one, 30.0, 0.012);
    }
    println!("DIFFERENTIAL in a steady turn at 20 m/s");
    differential("as built", &car, 0.011527);
    differential("open", &open, 0.011527);
    differential("as built", &car, 0.04);
    println!("DIFFERENTIAL on a stand, the right wheel faster");
    stand(&car);
    momentum(&car);
    power(&car);
    headings(&car);
    energy(&car);
    coast(&car);
}
