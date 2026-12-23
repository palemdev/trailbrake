//! ABS and traction control, as a car's control unit would do them: from its sensors alone.
//!
//! They only ever take away from what the driver asks for. `reference.rs` works out how fast the car goes, which is what
//! both need to know of a wheel whether it slips.

mod brakes;
mod drive;
mod reference;
#[cfg(test)]
mod tests;

use tb_types::Aids;

/// The slip ratio that an aid lets a wheel have on firm ground, above 0 whichever way it slips.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slips {
    /// In a straight line.
    pub slip: f64,
    /// What is left of it in the hardest turn, where the tyre has to push to the side too.
    pub slip_turning: f64,
}

impl Slips {
    pub fn is_valid(&self) -> bool {
        math::is_within(self.slip, 0.005, 0.5) && math::is_within(self.slip_turning, 0.005, self.slip)
    }
}

/// What the car's data says about the aids.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AidsParams {
    pub abs: Slips,
    pub traction_control: Slips,
}

impl AidsParams {
    pub fn is_valid(&self) -> bool {
        self.abs.is_valid() && self.traction_control.is_valid()
    }
}

/// What the control unit knows of the car that it is in.
#[derive(Clone, Copy, Debug)]
pub struct Build {
    /// Of the wheels from the centre of mass in m, forward and to the left.
    pub ahead: [f64; 2],
    pub aside: [f64; 2],
    /// On which the tyres of each axle roll.
    pub radius: [f64; 2],
    /// Of the front wheels in rad at full steering.
    pub steering_lock: f64,
    pub wheel_inertia: f64,
    /// Greatest torque of one brake of each axle.
    pub brake_torque: [f64; 2],
    /// Of the whole car.
    pub mass: f64,
    /// The air's force in N by the square of the speed.
    pub drag: f64,
}

/// What the sensors show at the start of a tick.
#[derive(Clone, Copy, Debug)]
pub struct Sensors {
    /// In rad/s, with the sign.
    pub wheel_spin: [f64; 4],
    /// About the body's z axis in rad/s, positive to the left.
    pub yaw_rate: f64,
    /// -1 to 1.
    pub steering: f64,
    /// The driver's pedals, 0 to 1.
    pub throttle: f64,
    pub brake: f64,
    /// -1 is reverse.
    pub gear: i32,
    pub is_shifting: bool,
}

/// How far each pedal may go, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caps {
    pub brakes: [f64; 4],
    pub throttle: f64,
}

impl Caps {
    /// They take nothing away.
    pub const OPEN: Caps = Caps { brakes: [1.0; 4], throttle: 1.0 };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AidsState {
    /// False until the first tick, which takes the speed of the wheels.
    pub is_awake: bool,
    /// What the accelerometer showed in the last tick, forward and to the left in m/s^2.
    pub push_forward: f64,
    pub push_left: f64,
    /// How fast the car goes, forward and to the left in m/s.
    pub forward: f64,
    pub left: f64,
    /// What the accelerometer shows forward of a slope.
    pub slope: f64,
    /// Of the last tick.
    pub wheel_spin: [f64; 4],
    /// What the engine put on both driven wheels in the last tick, in N m.
    pub drive_torque: f64,
    /// For how long each front brake has been open, in s.
    pub freed: [f64; 2],
    /// Seconds since a wheel last told how fast the car goes. Braked ones don't.
    pub blind: f64,
    /// By how much the car has slowed down since all wheels stand, in m/s.
    pub stuck: f64,
    /// Seconds for which the rear brakes still stay open to find out how fast the car goes.
    pub probing: f64,
    /// How much the ground gives way, from 0 to 1.
    pub looseness: f64,
    /// How much further one front brake may open than the other.
    pub apart: f64,
    /// What turns each wheel against its brake, in N m.
    pub turning: [f64; 4],
    pub is_braking: bool,
    /// Of the driven wheels in the last tick.
    pub drive_slip: f64,
    pub caps: Caps,
}

pub fn initial() -> AidsState {
    AidsState {
        is_awake: false,
        push_forward: 0.0,
        push_left: 0.0,
        forward: 0.0,
        left: 0.0,
        slope: 0.0,
        wheel_spin: [0.0; 4],
        drive_torque: 0.0,
        freed: [0.0; 2],
        blind: 0.0,
        stuck: 0.0,
        probing: 0.0,
        looseness: 0.0,
        apart: 0.0,
        turning: [0.0; 4],
        is_braking: false,
        drive_slip: 0.0,
        caps: Caps::OPEN,
    }
}

/// One tick. It keeps track of the car's speed also while both aids are off, so that one that is switched on knows it.
pub fn step(
    params: &AidsParams,
    build: &Build,
    state: &mut AidsState,
    settings: Aids,
    sensors: &Sensors,
    dt: f64,
) -> Caps {
    let ground = reference::advance(build, state, sensors, dt);
    brakes::weigh(build, state, sensors, &ground, dt);
    let brakes = brakes::advance(params, build, state, settings, sensors, &ground, dt);
    let throttle = drive::advance(params, build, state, settings, sensors, &ground, dt);
    state.wheel_spin = sensors.wheel_spin;
    state.caps = Caps { brakes, throttle };
    state.caps
}

/// The slip at which gravel pushes hardest.
const LOOSE_SLIP: f64 = 0.32;

/// How hard the car turns, from 0 to 1 for about as hard as it can.
fn turning_share(state: &AidsState) -> f64 {
    /// In m/s^2.
    const MOST: f64 = 9.5;
    math::clamp(state.push_left.abs() / MOST, 0.0, 1.0)
}

/// From the slip for a straight line to the one for the hardest turn, along a circle.
fn target(slips: &Slips, share: f64) -> f64 {
    slips.slip_turning + (slips.slip - slips.slip_turning) * (1.0 - share * share).max(0.0).sqrt()
}
