//! Everything that rotates: engine, clutch, gearbox, limited-slip differential, brakes and wheel spin.
//! STUB: the types and signatures are fixed, the bodies are not written.
//!
//! Wheels are in the order front left, front right, rear left, rear right. The rear ones are driven.

use s2_math::Lut;

#[derive(Clone, Debug)]
pub struct PowertrainParams {
    /// Full-throttle torque in N m at the crankshaft, by engine speed in rad/s.
    pub torque: Lut,
    /// Torque in N m that a closed throttle takes, by engine speed.
    pub engine_braking: Lut,
    pub engine_inertia: f64,
    pub idle_speed: f64,
    /// Fuel is cut above this, in rad/s.
    pub speed_limit: f64,
    pub clutch_capacity: f64,
    /// Overall ratios of the forward gears without `final_ratio`, first gear first.
    pub gear_ratios: Vec<f64>,
    pub reverse_ratio: f64,
    pub final_ratio: f64,
    pub efficiency: f64,
    pub shift_time: f64,
    /// Locking torque in N m at rest, and its rise per N m of input torque.
    pub differential_preload: f64,
    pub differential_ramp: f64,
    /// Greatest brake torque of all four wheels together, and the front axle's share.
    pub brake_torque: f64,
    pub brake_bias: f64,
    /// Of one wheel with its tyre, disc and hub.
    pub wheel_inertia: f64,
}

impl PowertrainParams {
    pub fn is_valid(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowertrainState {
    pub engine_speed: f64,
    pub is_stalled: bool,
    /// -1 is reverse, 0 neutral, 1 first gear.
    pub gear: i32,
    /// Where the current shift goes, and the seconds it still takes; 0 if there is none.
    pub next_gear: i32,
    pub shift_left: f64,
    /// One request may wait for the current shift to end: -1, 0 or 1.
    pub queued_shift: i32,
    /// The counters of `PowertrainInput` as last seen.
    pub seen_up: u32,
    pub seen_down: u32,
    /// Rad/s, positive when rolling forward.
    pub wheel_spin: [f64; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct PowertrainInput {
    /// 0 to 1.
    pub throttle: f64,
    pub brake: f64,
    /// Counts of the requests so far, which wrap. A step acts on the difference.
    pub shift_up: u32,
    pub shift_down: u32,
    /// Moment about each axle in N m that the tyre and rolling resistance put on the wheel.
    pub ground_torque: [f64; 4],
    pub dt: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowertrainOutput {
    /// Moment in N m about each axle that acts on the wheel and that its upright or the body reacts.
    pub brake_torque: [f64; 4],
    pub drive_torque: [f64; 4],
    pub clutch_torque: f64,
}

/// The state at rest, idling in first gear.
pub fn initial(_params: &PowertrainParams) -> PowertrainState {
    PowertrainState {
        engine_speed: 0.0,
        is_stalled: false,
        gear: 1,
        next_gear: 1,
        shift_left: 0.0,
        queued_shift: 0,
        seen_up: 0,
        seen_down: 0,
        wheel_spin: [0.0; 4],
    }
}

/// Advances every rotating part. Stick-slip of the clutch, the differential and the brakes is
/// explicit: a torque that friction can hold brings its two sides to the same speed and no further.
pub fn step(_params: &PowertrainParams, _state: &mut PowertrainState, _input: &PowertrainInput) -> PowertrainOutput {
    PowertrainOutput { brake_torque: [0.0; 4], drive_torque: [0.0; 4], clutch_torque: 0.0 }
}
