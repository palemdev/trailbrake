//! A car on its way, a driver who follows a line, and the worst that was seen of both.

use math::{clamp, vec3, Vec3};
use sim::{Car, Feedback, State};
use tb_types::{Aids, ControlInput, Road, SurfaceKind, GRAVITY};

use crate::field::{RADIUS, STRAIGHT};

/// Beside the straight, and then around the bend. Offsets are from the centreline to the left.
#[derive(Clone, Copy)]
pub struct Line {
    pub offset: f64,
}

struct Beside {
    off: f64,
    way: f64,
    curvature: f64,
}

impl Line {
    fn at(&self, point: Vec3) -> Beside {
        if point.x < STRAIGHT && point.y < RADIUS {
            return Beside { off: point.y - self.offset, way: 0.0, curvature: 0.0 };
        }
        let radius = RADIUS - self.offset;
        let (x, y) = (point.x - STRAIGHT, RADIUS - point.y);
        let distance = (x * x + y * y).sqrt();
        Beside { off: radius - distance, way: elementary::atan2(x, y), curvature: 1.0 / radius }
    }
}

pub struct Trip<'a, R> {
    car: &'a Car,
    road: &'a R,
    pub state: State,
    pub aids: Aids,
    tick: f64,
    pub seconds: f64,
    pub has_fault: bool,
    /// Along its path in m.
    pub distance: f64,
    pub least: f64,
    pub most: f64,
    /// The longest that one wheel was in the air, and that all were, in s.
    pub air: f64,
    pub flight: f64,
    air_now: [f64; 4],
    /// The longest that a wheel stood while the car went faster than 15 km/h, in s.
    pub locked: f64,
    locked_now: [f64; 4],
    /// Up or down against rest, in m/s^2.
    pub jolt: f64,
    /// In degrees: leaning to a side, turned from where it pointed at first, and sliding.
    pub leaned: f64,
    pub turned: f64,
    pub slid: f64,
    /// From the line in m.
    pub off: f64,
    /// By how much more the driver aims to the other side, having been off for a while.
    trim: f64,
    /// How often it looked what is below the wheels, and how often two of them were on a kerb.
    looks: u32,
    kerbs: u32,
    pub feedback: Feedback,
    first_way: f64,
}

/// In the gear that the speed asks for.
pub fn gear_for(speed: f64) -> i32 {
    1 + [12.0, 20.0, 28.0, 40.0, 52.0].iter().filter(|&&least| speed >= least).count() as i32
}

pub fn pedals(steering: f64, throttle: f64, brake: f64) -> ControlInput {
    ControlInput { steering, throttle, brake, ..ControlInput::NONE }
}

impl<'a, R: Road> Trip<'a, R> {
    /// Rolling towards `facing`, which is level and of length 1.
    pub fn new(car: &'a Car, road: &'a R, place: Vec3, facing: Vec3, speed: f64, tick: f64) -> Trip<'a, R> {
        let mut state = sim::standing(car, road, place, facing);
        let gear = gear_for(speed);
        let spin = speed / (car.chassis.rear.tyre_radius - 0.004);
        state.chassis.velocity = facing * speed;
        state.powertrain.wheel_spin = [spin; 4];
        state.powertrain.gear = gear;
        state.powertrain.next_gear = gear;
        let ratio = car.powertrain.gear_ratios[gear as usize - 1] * car.powertrain.final_ratio;
        state.powertrain.engine_speed = (spin * ratio).max(car.powertrain.idle_speed);
        Trip {
            car,
            road,
            state,
            aids: Aids::NONE,
            tick,
            seconds: 0.0,
            has_fault: false,
            distance: 0.0,
            least: f64::INFINITY,
            most: 0.0,
            air: 0.0,
            flight: 0.0,
            air_now: [0.0; 4],
            locked: 0.0,
            locked_now: [0.0; 4],
            jolt: 0.0,
            leaned: 0.0,
            turned: 0.0,
            slid: 0.0,
            off: 0.0,
            trim: 0.0,
            looks: 0,
            kerbs: 0,
            feedback: Feedback::NONE,
            first_way: elementary::atan2(facing.y, facing.x),
        }
    }

    /// Forgets what was seen up to now, but not a fault.
    pub fn look_anew(&mut self) {
        (self.distance, self.least, self.most, self.air, self.flight) = (0.0, f64::INFINITY, 0.0, 0.0, 0.0);
        (self.locked, self.jolt, self.leaned, self.turned, self.slid, self.off) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        (self.looks, self.kerbs) = (0, 0);
    }

    /// False once the simulation has reported a fault.
    pub fn step(&mut self, input: ControlInput, line: Option<&Line>) -> bool {
        let input = ControlInput { aids: self.aids, ..input };
        let Ok(feedback) = sim::step_by(self.car, self.road, &mut self.state, &input, self.tick) else {
            self.has_fault = true;
            // A row that fails says only by how much, and tools/check_setups lets some of them pass.
            println!("  a fault {:.3} s into the next row's drive", self.seconds);
            return false;
        };
        self.feedback = feedback;
        self.seconds += self.tick;
        self.distance += self.speed() * self.tick;
        let grow = |now: f64, is_so: bool| if is_so { now + self.tick } else { 0.0 };
        let is_fast = self.speed() > 15.0 / 3.6;
        for wheel in 0..4 {
            let load = feedback.loads[wheel];
            (self.least, self.most) = (self.least.min(load), self.most.max(load));
            self.air_now[wheel] = grow(self.air_now[wheel], load <= 0.0);
            self.air = self.air.max(self.air_now[wheel]);
            self.locked_now[wheel] = grow(self.locked_now[wheel], is_fast && load > 0.0 && self.slip(wheel) < -0.6);
            self.locked = self.locked.max(self.locked_now[wheel]);
        }
        let [a, b, c, d] = self.air_now;
        self.flight = self.flight.max(a.min(b).min(c.min(d)));
        self.jolt = self.jolt.max((feedback.acceleration.z - GRAVITY).abs());
        let chassis = &self.state.chassis;
        self.leaned = self.leaned.max(chassis.orientation.rotate(vec3(0.0, 1.0, 0.0)).z.abs().to_degrees());
        let nose = chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
        let turned = math::wrap_half(elementary::atan2(nose.y, nose.x) - self.first_way);
        self.turned = self.turned.max(turned.to_degrees().abs());
        let own = chassis.orientation.inverse().rotate(chassis.velocity);
        if self.speed() > 1.0 {
            self.slid = self.slid.max(elementary::atan2(own.y, own.x).to_degrees().abs());
        }
        if let Some(line) = line {
            let off = line.at(chassis.position).off;
            self.off = self.off.max(off.abs());
            self.trim = clamp(self.trim + 1.0 * off * self.tick, -1.0, 1.0);
        }
        if self.state.tick % 10 == 0 {
            let mut near = self.state.segments;
            let mut count = 0;
            for (wheel, centre) in chassis::wheel_centres(&self.car.chassis, chassis).into_iter().enumerate() {
                count += (self.road.ground(centre, &mut near[wheel]).surface.kind == SurfaceKind::Kerb) as u32;
            }
            self.looks += 1;
            self.kerbs += (count >= 2) as u32;
        }
        true
    }

    /// The share of the time in which the wheels of a side were on a kerb.
    pub fn on_kerb(&self) -> f64 {
        self.kerbs as f64 / self.looks.max(1) as f64
    }

    pub fn speed(&self) -> f64 {
        self.state.chassis.velocity.length()
    }

    fn slip(&self, wheel: usize) -> f64 {
        let chassis = &self.car.chassis;
        let radius = if wheel < 2 { chassis.front.tyre_radius } else { chassis.rear.tyre_radius };
        let forward = self.state.chassis.orientation.inverse().rotate(self.state.chassis.velocity).x;
        (self.state.powertrain.wheel_spin[wheel] * radius - forward) / forward.abs().max(2.0)
    }

    pub fn hold(&self, speed: f64) -> f64 {
        clamp(0.1 + 0.5 * (speed - self.speed()), 0.0, 1.0)
    }

    /// The steering of a driver who wants to be on `line` again after 0.7 s, much as in `simlab/src/aided.rs`.
    pub fn steer(&self, line: &Line) -> f64 {
        let at = line.at(self.state.chassis.position);
        let body = &self.state.chassis;
        let speed = self.speed().max(3.0);
        let error = math::wrap_half(elementary::atan2(body.velocity.y, body.velocity.x) - at.way);
        let near = (0.7 * speed).max(4.0);
        let most = 16.0 / (speed * speed);
        let wanted = clamp(at.curvature - 2.0 * (at.off + self.trim + near * error) / (near * near), -most, most);
        let chassis = &self.car.chassis;
        let wheelbase = chassis.front.position - chassis.rear.position;
        let turning = body.orientation.inverse().rotate(body.angular_velocity).z;
        let angle = wanted * (wheelbase + 0.0055 * speed * speed) + 0.12 * (wanted * speed - turning);
        clamp(angle / chassis.steering_lock, -1.0, 1.0)
    }
}
