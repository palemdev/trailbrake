//! What the tests of ABS and traction control share: ground that changes, a car with or without its aids, and a driver
//! who follows a line.

use crate::drive::{speed, yaw_rate};
use crate::estimate::{Estimate, KMH};
use math::{UP, Vec3, clamp, vec3};
use sim::{Car, State};
use tb_types::{Aids, ControlInput, DT, Ground, Road, Segment, Surface, SurfaceKind, Weather};

pub const DRY: Surface = Surface::ASPHALT;
pub const DAMP: Surface = Surface { grip: 0.75, ..Surface::ASPHALT };
pub const KERB: Surface = Surface { kind: SurfaceKind::Kerb, grip: 0.95, rolling_resistance: 0.0, water: 0.0 };
pub const GRASS: Surface = Surface { kind: SurfaceKind::Grass, grip: 0.4, rolling_resistance: 0.06, water: 0.0 };
pub const GRAVEL: Surface = Surface { kind: SurfaceKind::Gravel, grip: 0.6, rolling_resistance: 0.23, water: 0.0 };

/// Even ground through the origin.
#[derive(Clone, Copy)]
pub struct Patch {
    /// To the left and to the right of y = 0.
    pub left: Surface,
    pub right: Surface,
    /// Up to this x, and what comes from there on.
    pub until: f64,
    pub beyond: Surface,
    pub normal: Vec3,
    pub weather: Weather,
}

impl Patch {
    pub fn of(surface: Surface) -> Patch {
        Patch { left: surface, right: surface, until: f64::INFINITY, beyond: DRY, normal: UP, weather: Weather::Dry }
    }

    /// The left wheels are on this, and the others on asphalt.
    pub fn split(left: Surface) -> Patch {
        Patch { left, ..Patch::of(DRY) }
    }
}

impl Road for Patch {
    fn ground(&self, point: Vec3, _near: &mut Segment) -> Ground {
        let surface = if point.x > self.until {
            self.beyond
        } else if point.y > 0.0 {
            self.left
        } else {
            self.right
        };
        Ground::even(point - self.normal * point.dot(self.normal), self.normal, surface)
    }

    fn weather(&self) -> Weather {
        self.weather
    }
}

pub fn pedals(steering: f64, throttle: f64, brake: f64) -> ControlInput {
    ControlInput { steering, throttle, brake, ..ControlInput::NONE }
}

/// A car on its way, and the worst that was seen of it.
pub struct Trip<'a, R> {
    car: &'a Car,
    road: R,
    pub aids: Aids,
    pub state: State,
    pub tick: f64,
    pub seconds: f64,
    pub has_fault: bool,
    /// Along its path in m.
    pub distance: f64,
    /// By how much the control unit was wrong about the speed, in m/s.
    pub lost: f64,
    /// For how long a wheel stood still, or nearly, while the car went faster than 15 km/h, in s.
    pub locked: f64,
    locked_now: [f64; 4],
    /// Between where the car points and where it goes, in degrees.
    pub slid: f64,
    /// To either side from where it pointed at first, in degrees.
    pub turned: f64,
    /// From y = 0 in m.
    pub aside: f64,
    radius: [f64; 2],
    /// The hardest turn that its driver steers for, in m/s^2: nearly what the tyres hold, which is more for slicks.
    firm: f64,
}

impl<'a, R: Road> Trip<'a, R> {
    pub fn new(car: &'a Car, road: R, state: State, aids: Aids) -> Trip<'a, R> {
        let estimate = Estimate::of(car);
        Trip {
            car,
            road,
            aids,
            state,
            tick: DT,
            seconds: 0.0,
            has_fault: false,
            distance: 0.0,
            lost: 0.0,
            locked: 0.0,
            locked_now: [0.0; 4],
            slid: 0.0,
            turned: 0.0,
            aside: 0.0,
            radius: [estimate.front_radius, estimate.rear_radius],
            firm: garage::expected(car, 9.0, 13.0),
        }
    }

    /// `input` with this trip's aids. False once the simulation has reported a fault.
    pub fn step(&mut self, input: ControlInput) -> bool {
        let input = ControlInput { aids: self.aids, ..input };
        if sim::step_by(self.car, &self.road, &mut self.state, &input, self.tick).is_err() {
            // Not every row asks for it, and tools/check_setups lets some of them pass.
            if !self.has_fault {
                println!("  a fault {:.3} s into the next row's drive", self.seconds);
            }
            self.has_fault = true;
            return false;
        }
        self.seconds += self.tick;
        self.distance += self.speed() * self.tick;
        self.lost = self.lost.max((self.state.aids.forward - speed(&self.state)).abs());
        self.slid = self.slid.max(self.sideways().abs());
        self.turned = self.turned.max(self.heading().to_degrees().abs());
        self.aside = self.aside.max(self.state.chassis.position.y.abs());
        for wheel in 0..4 {
            let is_locked = self.slip(wheel) < -0.6 && self.speed() > 15.0 * KMH;
            self.locked_now[wheel] = if is_locked { self.locked_now[wheel] + self.tick } else { 0.0 };
            self.locked = self.locked.max(self.locked_now[wheel]);
        }
        true
    }

    /// With this input until the car goes no faster than `to` in m/s, or for 30 s.
    pub fn brake_to(&mut self, to: f64, input: impl Fn(&Trip<'a, R>) -> ControlInput) {
        let until = self.seconds + 30.0;
        while self.speed() > to && self.seconds < until {
            let input = input(self);
            if !self.step(input) {
                return;
            }
        }
    }

    /// With this input up to `time` since the start.
    pub fn go_on(&mut self, time: f64, input: impl Fn(&Trip<'a, R>) -> ControlInput) {
        while self.seconds < time {
            let input = input(self);
            if !self.step(input) {
                return;
            }
        }
    }

    /// Forgets what was seen up to now.
    pub fn look_anew(&mut self) {
        (self.distance, self.lost, self.locked, self.slid) = (0.0, 0.0, 0.0, 0.0);
    }

    /// In whichever way it goes.
    pub fn speed(&self) -> f64 {
        self.state.chassis.velocity.length()
    }

    /// How much faster a wheel turns than it would by rolling, by the car's speed.
    pub fn slip(&self, wheel: usize) -> f64 {
        let forward = speed(&self.state);
        (self.state.powertrain.wheel_spin[wheel] * self.radius[wheel / 2] - forward) / forward.abs().max(2.0)
    }

    /// Between where the body points and where it goes, in degrees. It is 0 for a car that hardly goes anywhere.
    pub fn sideways(&self) -> f64 {
        let own = self.state.chassis.orientation.inverse().rotate(self.state.chassis.velocity);
        if self.speed() < 1.0 { 0.0 } else { elementary::atan2(own.y, own.x).to_degrees() }
    }

    fn heading(&self) -> f64 {
        let nose = self.state.chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
        elementary::atan2(nose.y, nose.x)
    }

    /// The steering of a driver who wants to be on `line` again after 0.7 s.
    pub fn steer(&self, line: &Line) -> f64 {
        let at = line.at(self.state.chassis.position);
        let velocity = self.state.chassis.velocity;
        let speed = self.speed().max(3.0);
        // The way goes from 0 to pi, so this can jump by a full turn only for a car that goes backwards.
        let error = elementary::atan2(velocity.y, velocity.x) - at.way;
        let near = (0.7 * speed).max(4.0);
        let most = self.firm / (speed * speed);
        let wanted = clamp(at.curvature - 2.0 * (at.off + near * error) / (near * near), -most, most);
        let chassis = &self.car.chassis;
        let wheelbase = chassis.front.position - chassis.rear.position;
        let angle = wanted * (wheelbase + 0.0025 * speed * speed) + 0.12 * (wanted * speed - yaw_rate(&self.state));
        clamp(angle / chassis.steering_lock, -1.0, 1.0)
    }
}

/// A line to follow: along x at `aside`, and from `begins` on a circle to the left, if `radius` isn't 0.
pub struct Line {
    pub aside: f64,
    pub begins: f64,
    pub radius: f64,
}

/// Where a point is beside a line.
pub struct Beside {
    /// To the left of it, in m.
    pub off: f64,
    /// Where the line goes, in rad from x.
    way: f64,
    curvature: f64,
}

impl Line {
    pub const STRAIGHT: Line = Line { aside: 0.0, begins: 0.0, radius: 0.0 };

    pub fn at(&self, point: Vec3) -> Beside {
        if self.radius == 0.0 || point.x < self.begins {
            return Beside { off: point.y - self.aside, way: 0.0, curvature: 0.0 };
        }
        let (x, y) = (point.x - self.begins, self.radius + self.aside - point.y);
        let distance = (x * x + y * y).sqrt();
        Beside { off: self.radius - distance, way: elementary::atan2(x, y), curvature: 1.0 / self.radius }
    }
}
