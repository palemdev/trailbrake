//! The car with the filter in front of it, and what one sees of it from outside.

use input::{Filter, Motion, Rumbler, Shifter};
use math::vec3;
use sim::{Car, Observer, State};
use std::sync::atomic::Ordering;
use tb_types::{ControlInput, RawInput, Snapshot, Source, DT};

use crate::report::FAULTS;
use crate::road::{stick, weather, TestRoad};

pub const KMH: f64 = 1.0 / 3.6;

/// That the front and the rear tyres roll on at rest, in m: the tread keeps its length, so it follows a third of what they
/// sink.
fn radii(car: &Car) -> (f64, f64) {
    let (front, rear) = chassis::loads_at_rest(&car.chassis);
    let radius = |axle: &chassis::AxleParams, load: f64| axle.tyre_radius - load / axle.tyre_stiffness / 3.0;
    (radius(&car.chassis.front, front), radius(&car.chassis.rear, rear))
}

/// Everything is positive to the left. Angles are in degrees, since people read them.
#[derive(Clone, Copy)]
pub struct Look {
    /// Along the body, in m/s.
    pub speed: f64,
    /// Of the road wheels.
    pub steering: f64,
    pub yaw_rate: f64,
    /// Yaw rate by speed in m/s^2, which is the lateral acceleration in a steady turn.
    pub turning: f64,
    /// From where the car goes to where it points. In a slide in a left turn it is positive.
    pub tail: f64,
    /// Slip angles of the axles.
    pub front_slip: f64,
    pub rear_slip: f64,
    /// The slip ratio that is furthest below 0, for each axle. -1 is a locked wheel.
    pub front_drag: f64,
    pub rear_drag: f64,
    pub x: f64,
    pub y: f64,
    pub heading: f64,
}

/// The brake pedal at a share of where the first axle locks on asphalt at this speed in m/s. A good driver without ABS
/// goes to 0.9 of it.
pub fn pedal(car: &Car, share: f64, speed: f64) -> f64 {
    let info = sim::info_in(car, weather());
    math::clamp(share * info.grip_left.at(speed) * (info.locking_pedal + info.locking_pedal_by_square * speed * speed), 0.0, 1.0)
}

/// How fast the car goes through a bend in this weather that it takes at `kmh` in the dry: a driver slows down so far that
/// the same bend takes the same share of the grip.
pub fn in_this_weather(car: &Car, kmh: f64) -> f64 {
    kmh * sim::info_in(car, weather()).grip_left.at(kmh * KMH).sqrt()
}

/// How far the pedal goes down in this weather where it does all the way in the dry, for the engine to push as hard by the
/// grip. Without traction control, a driver on a wet road has to do that.
pub fn throttle_here(car: &Car, kmh: f64) -> f64 {
    sim::info_in(car, weather()).grip_left.at(kmh * KMH)
}

pub struct Bench<'a> {
    car: &'a Car,
    road: TestRoad,
    pub state: State,
    pub filter: Filter,
    shifter: Shifter,
    /// The driver's hands.
    pub raw: RawInput,
    pub control: ControlInput,
    observer: Observer,
    rumbler: Rumbler,
    pub latest: Snapshot,
    pub ticks: u32,
    pub has_fault: bool,
}

impl<'a> Bench<'a> {
    /// Rolling straight ahead, in the highest gear that keeps the engine above a third of its limit, or in first.
    pub fn new(car: &'a Car, source: Source, speed: f64) -> Bench<'a> {
        let mut gear = 1;
        let (_, radius) = radii(car);
        for higher in 2..car.powertrain.gear_ratios.len() + 1 {
            if engine_speed(car, speed / radius, higher) > car.powertrain.speed_limit / 3.0 {
                gear = higher;
            }
        }
        Bench::in_gear(car, source, speed, gear)
    }

    /// `gear` is a forward one that the car has.
    pub fn in_gear(car: &'a Car, source: Source, speed: f64, gear: usize) -> Bench<'a> {
        Bench::on(car, TestRoad::FLAT, source, speed, gear)
    }

    /// Where the car begins, the road has to be level and at height 0.
    pub fn on(car: &'a Car, road: TestRoad, source: Source, speed: f64, gear: usize) -> Bench<'a> {
        let (front, rear) = radii(car);
        let spin = speed / rear;
        let mut state = sim::initial(car);
        state.chassis.velocity = vec3(speed, 0.0, 0.0);
        state.powertrain.wheel_spin = [speed / front, speed / front, spin, spin];
        state.powertrain.engine_speed = engine_speed(car, spin, gear).max(car.powertrain.idle_speed);
        state.powertrain.gear = gear as i32;
        state.powertrain.next_gear = gear as i32;
        let mut observer = Observer::new(car);
        let latest = observer.begin(car, &road, &state);
        let info = sim::info_in(car, weather());
        Bench {
            car,
            road,
            state,
            filter: Filter::new(&info),
            shifter: Shifter::new(&info),
            rumbler: Rumbler::new(&info),
            raw: RawInput { source, stick: stick(), ..RawInput::NONE },
            control: ControlInput::NONE,
            observer,
            latest,
            ticks: 0,
            has_fault: false,
        }
    }

    pub fn seconds(&self) -> f64 {
        self.ticks as f64 * DT
    }

    /// One tick with the driver's hands as they are in `raw`.
    pub fn step(&mut self) {
        let motion = Motion::of(&self.latest);
        let (shift_up, shift_down) = self.shifter.step(&self.raw, &self.latest, &motion, DT);
        self.control = ControlInput { shift_up, shift_down, ..self.filter.step(&self.raw, &motion, DT) };
        self.advance();
    }

    /// One tick with `control` as it is, past the filter.
    pub fn advance(&mut self) {
        match sim::step(self.car, &self.road, &mut self.state, &self.control) {
            Ok(feedback) => {
                self.latest = self.observer.after(self.car, &self.road, &self.state, &self.control, &feedback);
            }
            Err(_) => {
                if !self.has_fault {
                    FAULTS.fetch_add(1, Ordering::Relaxed);
                    println!("  a fault {:.3} s into the next row's drive", self.seconds());
                }
                self.has_fault = true;
            }
        }
        self.ticks += 1;
    }

    pub fn lock(&self) -> f64 {
        self.car.chassis.steering_lock.to_degrees()
    }

    pub fn look(&self) -> Look {
        let chassis = &self.state.chassis;
        let body = chassis.orientation.inverse();
        let velocity = body.rotate(chassis.velocity);
        let yaw_rate = body.rotate(chassis.angular_velocity).z;
        let nose = chassis.orientation.rotate(vec3(1.0, 0.0, 0.0));
        let tyres = &self.state.tyres;
        Look {
            speed: velocity.x,
            steering: self.control.steering * self.lock(),
            yaw_rate: yaw_rate.to_degrees(),
            turning: yaw_rate * velocity.x,
            tail: -velocity.y.atan2(velocity.x).to_degrees(),
            front_slip: (0.5 * (tyres[0].slip_tangent + tyres[1].slip_tangent)).atan().to_degrees(),
            rear_slip: (0.5 * (tyres[2].slip_tangent + tyres[3].slip_tangent)).atan().to_degrees(),
            front_drag: tyres[0].slip_ratio.min(tyres[1].slip_ratio),
            rear_drag: tyres[2].slip_ratio.min(tyres[3].slip_ratio),
            x: chassis.position.x,
            y: chassis.position.y,
            heading: nose.y.atan2(nose.x).to_degrees(),
        }
    }

    /// The strengths of the gamepad's motors.
    pub fn rumble(&self) -> (f64, f64) {
        self.rumbler.strengths(&self.latest)
    }

    /// The throttle that about holds a speed.
    pub fn holding(&self, speed: f64) -> f64 {
        math::clamp(0.1 + 0.5 * (speed - self.look().speed), 0.0, 1.0)
    }
}

fn engine_speed(car: &Car, spin: f64, gear: usize) -> f64 {
    spin * car.powertrain.gear_ratios[gear - 1] * car.powertrain.final_ratio
}
