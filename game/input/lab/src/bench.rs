//! The car with the filter in front of it, and what one sees of it from outside.

use feel::Filter;
use play::{RawInput, Snapshot, Source};
use s2_math::{Vec3, vec3};
use s2_sim::{Car, ControlInput, DT, Feedback, Plane, State};

pub const KMH: f64 = 1.0 / 3.6;
const FLAT: Plane = Plane { normal: Vec3 { x: 0.0, y: 0.0, z: 1.0 }, grip: 1.0 };
/// That the tyres roll on at rest, in m. The car's data has it.
const RADIUS: f64 = 0.302;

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

pub struct Bench<'a> {
    car: &'a Car,
    pub state: State,
    pub filter: Filter,
    /// The driver's hands.
    pub raw: RawInput,
    pub control: ControlInput,
    feedback: Feedback,
    pub ticks: u32,
    pub has_fault: bool,
}

impl<'a> Bench<'a> {
    /// Rolling straight ahead, in the highest gear that keeps the engine above a third of its limit, or in first.
    pub fn new(car: &'a Car, source: Source, speed: f64) -> Bench<'a> {
        let mut gear = 1;
        for higher in 2..car.powertrain.gear_ratios.len() + 1 {
            if engine_speed(car, speed / RADIUS, higher) > car.powertrain.speed_limit / 3.0 {
                gear = higher;
            }
        }
        Bench::in_gear(car, source, speed, gear)
    }

    /// `gear` is a forward one that the car has.
    pub fn in_gear(car: &'a Car, source: Source, speed: f64, gear: usize) -> Bench<'a> {
        let spin = speed / RADIUS;
        let mut state = s2_sim::initial(car);
        state.chassis.velocity = vec3(speed, 0.0, 0.0);
        state.powertrain.wheel_spin = [spin; 4];
        state.powertrain.engine_speed = engine_speed(car, spin, gear).max(car.powertrain.idle_speed);
        state.powertrain.gear = gear as i32;
        state.powertrain.next_gear = gear as i32;
        Bench {
            car,
            state,
            filter: Filter::new(),
            raw: RawInput { source, ..RawInput::NONE },
            control: ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 },
            feedback: Feedback { rack_force: 0.0, loads: [0.0; 4], acceleration: vec3(0.0, 0.0, 0.0) },
            ticks: 0,
            has_fault: false,
        }
    }

    pub fn seconds(&self) -> f64 {
        self.ticks as f64 * DT
    }

    /// One tick with the driver's hands as they are in `raw`.
    pub fn step(&mut self) {
        self.control = self.filter.step(&self.raw, self.state.chassis.velocity.length(), DT);
        self.advance();
    }

    /// One tick with `control` as it is, past the filter.
    pub fn advance(&mut self) {
        match s2_sim::step(self.car, &FLAT, &mut self.state, &self.control) {
            Ok(feedback) => self.feedback = feedback,
            Err(_) => self.has_fault = true,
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
        feel::rumble(&Snapshot {
            state: self.state,
            epoch: 0,
            wheel_angle: [0.0; 4],
            control: self.control,
            feedback: self.feedback,
        })
    }

    /// The throttle that about holds a speed.
    pub fn holding(&self, speed: f64) -> f64 {
        s2_math::clamp(0.1 + 0.5 * (speed - self.look().speed), 0.0, 1.0)
    }
}

fn engine_speed(car: &Car, spin: f64, gear: usize) -> f64 {
    spin * car.powertrain.gear_ratios[gear - 1] * car.powertrain.final_ratio
}
