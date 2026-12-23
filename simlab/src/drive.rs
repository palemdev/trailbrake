//! One run of the simulation, and the test driver.

use crate::estimate::{Estimate, SHIFT_POINT};
use crate::report::Report;
use math::{Quat, UP, Vec3, clamp, vec3};
use sim::{Car, Feedback, State};
use tb_types::{Aids, ControlInput, DT, Fault, Road};

pub struct Run<'a, R> {
    pub car: &'a Car,
    pub road: R,
    pub state: State,
    /// Of the last step.
    pub feedback: Feedback,
    pub fault: Option<Fault>,
    steps: u64,
}

impl<'a, R: Road> Run<'a, R> {
    pub fn new(car: &'a Car, road: R, state: State) -> Run<'a, R> {
        Run { car, road, state, feedback: Feedback::NONE, fault: None, steps: 0 }
    }

    /// False once the simulation has reported a fault.
    pub fn step(&mut self, input: &ControlInput) -> bool {
        match sim::step(self.car, &self.road, &mut self.state, input) {
            Ok(feedback) => {
                self.feedback = feedback;
                self.steps += 1;
            }
            Err(fault) => self.fault = Some(fault),
        }
        self.fault.is_none()
    }

    pub fn seconds(&self) -> f64 {
        self.steps as f64 * DT
    }

    /// Any fault is a failure.
    pub fn check_fault(&self, report: &mut Report) {
        let seen = match self.fault {
            Some(fault) => format!("{fault:?} after {:.3} s at {:.1} m/s", self.seconds(), speed(&self.state)),
            None => format!("none in {:.1} s", self.seconds()),
        };
        report.holds("fault", self.fault.is_none(), &seen, "none");
    }

    /// From one side to the other, positive if the left one carries more.
    pub fn load_to_left(&self) -> f64 {
        let loads = &self.feedback.loads;
        loads[0] + loads[2] - loads[1] - loads[3]
    }

    pub fn load(&self) -> f64 {
        let loads = &self.feedback.loads;
        loads[0] + loads[1] + loads[2] + loads[3]
    }
}

/// Along the body's x axis.
pub fn speed(state: &State) -> f64 {
    state.chassis.orientation.inverse().rotate(state.chassis.velocity).x
}

/// About the body's z axis, positive to the left.
pub fn yaw_rate(state: &State) -> f64 {
    state.chassis.orientation.inverse().rotate(state.chassis.angular_velocity).z
}

/// The initial state, turned so that the car stands square on a plane through the origin.
pub fn standing_on(car: &Car, normal: Vec3) -> State {
    let mut state = sim::initial(car);
    let turn = Quat::between(UP, normal);
    state.chassis.position = turn.rotate(state.chassis.position);
    state.chassis.orientation = turn;
    state
}

/// Rolling straight ahead with no slip, in neutral if `gear` is 0.
pub fn rolling(car: &Car, speed: f64, gear: usize) -> State {
    let estimate = Estimate::of(car);
    let mut state = sim::initial(car);
    state.chassis.velocity = vec3(speed, 0.0, 0.0);
    let (front, rear) = (speed / estimate.front_radius, speed / estimate.rear_radius);
    let powertrain = &mut state.powertrain;
    powertrain.wheel_spin = [front, front, rear, rear];
    powertrain.engine_speed = (rear * estimate.ratio(gear)).max(car.powertrain.idle_speed);
    powertrain.gear = gear as i32;
    powertrain.next_gear = gear as i32;
    state
}

/// The highest gear that keeps the engine above a third of its speed limit, or first.
pub fn cruising_gear(car: &Car, speed: f64) -> usize {
    let estimate = Estimate::of(car);
    let mut gear = 1;
    for higher in 2..car.powertrain.gear_ratios.len() + 1 {
        if speed / estimate.rear_radius * estimate.ratio(higher) > car.powertrain.speed_limit / 3.0 {
            gear = higher;
        }
    }
    gear
}

/// A closed-loop driver. It keeps the slip near the tyres' peak and counts its shifts.
pub struct Driver {
    front_slip: f64,
    /// Where the rear tyres push hardest.
    pub rear_slip: f64,
    front_radius: f64,
    rear_radius: f64,
    shift_speed: f64,
    gears: i32,
    wheelbase: f64,
    lock: f64,
    up: u32,
    down: u32,
}

impl Driver {
    pub fn new(car: &Car) -> Driver {
        let estimate = Estimate::of(car);
        Driver {
            front_slip: estimate.front_slip,
            rear_slip: estimate.rear_slip,
            front_radius: estimate.front_radius,
            rear_radius: estimate.rear_radius,
            shift_speed: SHIFT_POINT * car.powertrain.speed_limit,
            gears: car.powertrain.gear_ratios.len() as i32,
            wheelbase: estimate.wheelbase,
            lock: car.chassis.steering_lock.max(1e-3),
            up: 0,
            down: 0,
        }
    }

    pub fn input(&self, steering: f64, throttle: f64, brake: f64) -> ControlInput {
        ControlInput { steering, throttle, brake, shift_up: self.up, shift_down: self.down, ..ControlInput::NONE }
    }

    /// Full throttle, less what would spin the rear wheels past their peak.
    pub fn accelerate(&self, state: &State) -> f64 {
        pedal(self.drive_slip(state), self.rear_slip)
    }

    /// `accelerate` in reverse gear.
    pub fn accelerate_backwards(&self, state: &State) -> f64 {
        let spin = &state.powertrain.wheel_spin;
        pedal(-slip_ratio(state, spin[2].min(spin[3]), self.rear_radius), self.rear_slip)
    }

    /// Of the rear wheel that turns faster.
    pub fn drive_slip(&self, state: &State) -> f64 {
        let spin = &state.powertrain.wheel_spin;
        slip_ratio(state, spin[2].max(spin[3]), self.rear_radius)
    }

    /// Full brakes, less what would lock an axle.
    pub fn brake(&self, state: &State) -> f64 {
        let spin = &state.powertrain.wheel_spin;
        let front = -slip_ratio(state, spin[0].min(spin[1]), self.front_radius);
        let rear = -slip_ratio(state, spin[2].min(spin[3]), self.rear_radius);
        pedal(front, self.front_slip).min(pedal(rear, self.rear_slip))
    }

    /// The throttle that holds a speed in m/s, to within a few tenths.
    pub fn hold(&self, state: &State, target: f64) -> f64 {
        clamp(0.1 + 0.5 * (target - speed(state)), 0.0, 1.0)
    }

    /// `hold` in reverse gear.
    pub fn hold_backwards(&self, state: &State, target: f64) -> f64 {
        clamp(0.1 + 0.5 * (target + speed(state)), 0.0, 1.0)
    }

    /// The steering for a lateral acceleration in m/s^2, by geometry alone.
    pub fn steer(&self, state: &State, acceleration: f64) -> f64 {
        let speed = speed(state).max(6.0);
        clamp(self.wheelbase * acceleration / (speed * speed) / self.lock, -1.0, 1.0)
    }

    pub fn shift_up_if_due(&mut self, state: &State) -> bool {
        let powertrain = &state.powertrain;
        let is_due = powertrain.engine_speed >= self.shift_speed && powertrain.gear < self.gears;
        if is_due && powertrain.gear > 0 && self.is_free(state) {
            self.up = self.up.wrapping_add(1);
            return true;
        }
        false
    }

    pub fn shift_down_if_due(&mut self, state: &State) {
        let powertrain = &state.powertrain;
        if powertrain.engine_speed < 0.45 * self.shift_speed && powertrain.gear > 1 && self.is_free(state) {
            self.down = self.down.wrapping_add(1);
        }
    }

    /// Whether the gearbox has done all that was asked of it.
    fn is_free(&self, state: &State) -> bool {
        let powertrain = &state.powertrain;
        powertrain.next_gear == powertrain.gear
            && powertrain.shift_left <= 0.0
            && powertrain.queued_shift == 0
            && powertrain.seen_up == self.up
            && powertrain.seen_down == self.down
    }
}

/// Of a wheel with this spin and radius, positive if it drives. Below 3 m/s it goes by 3 m/s.
fn slip_ratio(state: &State, spin: f64, radius: f64) -> f64 {
    let speed = speed(state);
    (spin * radius - speed) / speed.abs().max(3.0)
}

/// 1 up to 0.9 of the peak, and 0 from 1.4 of it on. In between, the tyre gives nearly all it has.
fn pedal(slip: f64, peak: f64) -> f64 {
    clamp(2.0 * (1.4 - slip / peak), 0.0, 1.0)
}

/// Twenty seconds of this accelerate through the gears, brake, weave from side to side and coast.
pub fn varied(driver: &mut Driver, state: &State, seconds: f64) -> ControlInput {
    let phase = seconds % 20.0;
    if phase < 9.0 {
        driver.shift_up_if_due(state);
        driver.input(0.0, driver.accelerate(state), 0.0)
    } else if phase < 12.5 {
        driver.shift_down_if_due(state);
        driver.input(0.0, 0.0, driver.brake(state))
    } else if phase < 18.0 {
        driver.shift_down_if_due(state);
        let swing = elementary::sin(seconds * std::f64::consts::PI);
        driver.input(driver.steer(state, 5.0 * swing), driver.hold(state, 20.0), 0.0)
    } else {
        driver.shift_down_if_due(state);
        driver.input(driver.steer(state, -3.0), 0.0, 0.2)
    }
}

/// Twenty seconds of this are what the aids are for: a foot flat on the pedals through bends and shifts, and a car that
/// has both aids most of the time.
pub fn rough(driver: &mut Driver, state: &State, seconds: f64) -> ControlInput {
    let phase = seconds % 20.0;
    let swing = elementary::sin(seconds * std::f64::consts::PI);
    let aids = Aids { has_abs: seconds % 13.0 < 12.0, has_traction_control: seconds % 17.0 < 16.0 };
    let input = if phase < 8.0 {
        driver.shift_up_if_due(state);
        driver.input(driver.steer(state, 3.0 * swing), 1.0, 0.0)
    } else if phase < 11.0 {
        driver.shift_down_if_due(state);
        driver.input(driver.steer(state, 2.0 * swing), 0.0, 1.0)
    } else if phase < 18.0 {
        driver.shift_down_if_due(state);
        let is_slow = speed(state) < 17.0;
        driver.input(driver.steer(state, 6.0 * swing), is_slow as u32 as f64, !is_slow as u32 as f64)
    } else {
        driver.input(0.0, 1.0, if phase < 19.0 { 1.0 } else { 0.0 })
    };
    ControlInput { aids, ..input }
}
