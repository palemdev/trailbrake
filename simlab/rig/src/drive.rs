//! The whole car on a plane.

use crate::report::Report;
use math::vec3;
use sim::{Car, Feedback, State};
use tb_types::{ControlInput, DT, Fault, Plane};

pub struct Run<'a> {
    pub car: &'a Car,
    pub ground: Plane,
    pub state: State,
    /// Of the last step.
    pub feedback: Feedback,
    fault: Option<Fault>,
    steps: u64,
}

impl<'a> Run<'a> {
    pub fn new(car: &'a Car, ground: Plane, state: State) -> Run<'a> {
        Run { car, ground, state, feedback: Feedback::NONE, fault: None, steps: 0 }
    }

    /// False once the simulation has reported a fault.
    pub fn step(&mut self, input: &ControlInput) -> bool {
        match sim::step(self.car, &self.ground, &mut self.state, input) {
            Ok(feedback) => {
                self.feedback = feedback;
                self.steps += 1;
            }
            Err(fault) => self.fault = Some(fault),
        }
        self.fault.is_none()
    }

    pub fn steps(&self) -> u64 {
        self.steps
    }

    pub fn seconds(&self) -> f64 {
        self.steps as f64 * DT
    }

    /// Only a fault takes a line.
    pub fn check_fault(&self, report: &mut Report) {
        if let Some(fault) = self.fault {
            report.holds("fault", false, &format!("{fault:?} after {:.3} s", self.seconds()));
        }
    }
}

/// Along the body's x axis.
pub fn speed(state: &State) -> f64 {
    state.chassis.orientation.inverse().rotate(state.chassis.velocity).x
}

/// Speed of a loaded tyre's tread for each rad/s. It follows a third of what the tyre sinks.
pub fn rolling_radius(car: &Car) -> f64 {
    let (_, rear) = chassis::loads_at_rest(&car.chassis);
    let axle = &car.chassis.rear;
    axle.tyre_radius - rear / axle.tyre_stiffness / 3.0
}

/// Of one wheel, positive if it drives. Below 3 m/s it goes by 3 m/s.
pub fn slip_ratio(car: &Car, state: &State, wheel: usize) -> f64 {
    let speed = speed(state);
    (state.powertrain.wheel_spin[wheel] * rolling_radius(car) - speed) / speed.abs().max(3.0)
}

/// Rolling straight ahead with no slip. Gear 0 is neutral.
pub fn rolling(car: &Car, speed: f64, gear: i32) -> State {
    let mut state = sim::initial(car);
    state.chassis.velocity = vec3(speed, 0.0, 0.0);
    let spin = speed / rolling_radius(car);
    let powertrain = &mut state.powertrain;
    powertrain.wheel_spin = [spin; 4];
    powertrain.engine_speed = (spin * overall_ratio(car, gear)).max(car.powertrain.idle_speed);
    powertrain.gear = gear;
    powertrain.next_gear = gear;
    state
}

/// Engine speed over wheel speed, 0 in neutral.
pub fn overall_ratio(car: &Car, gear: i32) -> f64 {
    let parts = &car.powertrain;
    if gear < 0 {
        return -parts.reverse_ratio * parts.final_ratio;
    }
    let index = gear as usize;
    if index == 0 || index > parts.gear_ratios.len() {
        return 0.0;
    }
    parts.gear_ratios[index - 1] * parts.final_ratio
}
