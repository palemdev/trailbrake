//! Everything that rotates: engine, clutch, gearbox, limited-slip differential, brakes and wheel spin.
//!
//! Wheels are in the order front left, front right, rear left, rear right. The rear ones are driven.

mod driveline;
mod engine;
mod friction;
mod gearbox;
#[cfg(test)]
mod tests;

use math::{clamp, is_within, Lut};

#[derive(Clone, Debug)]
pub struct PowertrainParams {
    /// Full-throttle torque in N m at the crankshaft, by engine speed in rad/s.
    pub torque: Lut,
    /// Torque in N m that a closed throttle takes, by engine speed.
    pub engine_braking: Lut,
    pub engine_inertia: f64,
    /// Only for the sound.
    pub cylinders: u32,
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
    /// Locking torque in N m at rest, and its rise per N m of input torque. The locking torque is
    /// the greatest difference between the torques of the two driveshafts.
    pub differential_preload: f64,
    pub differential_ramp: f64,
    /// The rise for an input that turns the wheels backwards: engine braking, or driving in reverse.
    pub differential_coast_ramp: f64,
    /// Greatest brake torque of all four wheels together, and the front axle's share.
    pub brake_torque: f64,
    pub brake_bias: f64,
    /// Of one wheel with its tyre, disc and hub.
    pub wheel_inertia: f64,
}

impl PowertrainParams {
    pub fn is_valid(&self) -> bool {
        self.has_valid_engine() && self.has_valid_gears() && self.has_valid_differential() && self.has_valid_wheels()
    }

    fn has_valid_engine(&self) -> bool {
        is_within(self.engine_inertia, 0.01, 10.0)
            && self.cylinders >= 1
            && self.cylinders <= 16
            && is_within(self.idle_speed, 20.0, 500.0)
            && is_within(self.speed_limit, 2.0 * self.idle_speed, 3000.0)
            && is_within(self.clutch_capacity, 1.0, 1e5)
            && self.has_valid_tables()
    }

    /// The tables don't show their points, so this looks at them over the engine's speed range.
    fn has_valid_tables(&self) -> bool {
        for i in 0..65 {
            let speed = self.speed_limit * (i as f64) / 60.0;
            if !is_within(self.torque.at(speed), 0.0, 1e4) || !is_within(self.engine_braking.at(speed), 0.0, 1e4) {
                return false;
            }
        }
        true
    }

    fn has_valid_gears(&self) -> bool {
        let count = self.gear_ratios.len();
        if count == 0 || count > 12 {
            return false;
        }
        for i in 0..count {
            if !is_within(self.gear_ratios[i], 0.1, 20.0) || (i > 0 && self.gear_ratios[i] >= self.gear_ratios[i - 1]) {
                return false;
            }
        }
        is_within(self.reverse_ratio, 0.1, 20.0)
            && is_within(self.final_ratio, 0.5, 20.0)
            && is_within(self.efficiency, 0.5, 1.0)
            && is_within(self.shift_time, 0.0, 2.0)
    }

    fn has_valid_differential(&self) -> bool {
        is_within(self.differential_preload, 0.0, 1e4)
            && is_within(self.differential_ramp, 0.0, 0.95)
            && is_within(self.differential_coast_ramp, 0.0, 0.95)
    }

    fn has_valid_wheels(&self) -> bool {
        is_within(self.brake_torque, 0.0, 1e5)
            && is_within(self.brake_bias, 0.0, 1.0)
            && is_within(self.wheel_inertia, 0.1, 50.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowertrainState {
    pub engine_speed: f64,
    pub is_stalled: bool,
    /// -1 is reverse, 0 neutral, 1 first gear.
    pub gear: i32,
    /// Where the current shift goes, and the seconds it still takes. With no shift, that is `gear`
    /// and 0.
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
    /// How far traction control lets the throttle open.
    pub throttle_cap: f64,
    /// The pedal as each wheel's brake gets it.
    pub brake: [f64; 4],
    /// Counts of the requests so far, which wrap. A step acts on the difference.
    pub shift_up: u32,
    pub shift_down: u32,
    /// Moment about each axle in N m that the tyre's forward force puts on the wheel.
    pub ground_torque: [f64; 4],
    /// The greatest moment of rolling resistance on each wheel. It is friction against the ground, so
    /// it holds a wheel at rest as a brake does, but neither the upright nor the body reacts it.
    pub rolling_limit: [f64; 4],
    /// How fast the wheels would turn in rad/s if they all rolled along with the car, below 0 for one that goes
    /// backwards. The gearbox goes by it when wheels are locked.
    pub road_spin: f64,
    pub dt: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PowertrainOutput {
    /// Moment in N m about each axle that acts on the wheel and that its upright or the body reacts.
    pub brake_torque: [f64; 4],
    pub drive_torque: [f64; 4],
    pub clutch_torque: f64,
    /// On the crankshaft without the clutch.
    pub engine_torque: f64,
}

/// The state at rest, idling in first gear.
pub fn initial(params: &PowertrainParams) -> PowertrainState {
    PowertrainState {
        engine_speed: params.idle_speed,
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
/// explicit, and so is that of rolling resistance: a torque that friction can hold brings its two sides to the same speed and no further.
pub fn step(params: &PowertrainParams, state: &mut PowertrainState, input: &PowertrainInput) -> PowertrainOutput {
    let dt = clamp(input.dt, 0.0, 0.1);
    if !(dt > 0.0) {
        return PowertrainOutput { brake_torque: [0.0; 4], drive_torque: [0.0; 4], clutch_torque: 0.0, engine_torque: 0.0 };
    }
    let asked = clamp(input.throttle, 0.0, 1.0);
    gearbox::advance(params, state, input.shift_up, input.shift_down, input.road_spin, dt);
    // Less than what an unloaded engine needs would brake the wheels.
    let cap = clamp(input.throttle_cap, engine::coasting_throttle(params, state.engine_speed), 1.0);
    let throttle = gearbox::throttle(params, state, asked, cap);
    let engine_torque = engine::torque(params, state, throttle, asked);
    let clutch_limit = gearbox::clutch_limit(params, state, asked, cap);

    let turning = driveline::Turning {
        engine_torque,
        clutch_limit,
        brake: input.brake.map(|pedal| clamp(pedal, 0.0, 1.0)),
        ground_torque: input.ground_torque,
        rolling_limit: input.rolling_limit,
        dt,
    };
    let output = driveline::advance(params, state, &turning);
    engine::update_stall(params, state);
    output
}
