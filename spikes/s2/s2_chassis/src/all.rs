//! The body, the suspension and the air. STUB: the types and signatures are fixed, the bodies are not written.
//!
//! Wheels are in the order front left, front right, rear left, rear right.

use s2_math::{Lut, Quat, Vec3, IDENTITY, ZERO};

/// One axle. Its two sides are mirror images.
#[derive(Clone, Debug)]
pub struct AxleParams {
    /// From the centre of mass to the axle in m, positive forward.
    pub position: f64,
    pub track: f64,
    /// Rates at the wheel: N/m and N s/m.
    pub spring: f64,
    pub bump_damping: f64,
    pub rebound_damping: f64,
    pub anti_roll: f64,
    /// Travel in m from the design position to each stop, and the stops' stiffness.
    pub bump_travel: f64,
    pub droop_travel: f64,
    pub stop_stiffness: f64,
    pub roll_centre: f64,
    pub unsprung_mass: f64,
    pub tyre_radius: f64,
    pub tyre_stiffness: f64,
    pub tyre_damping: f64,
    /// Radians by travel in m, up being positive. Negative camber leans the top inwards, and
    /// positive toe points the front inwards.
    pub camber: Lut,
    pub toe: Lut,
}

#[derive(Clone, Debug)]
pub struct ChassisParams {
    /// Of the body without the wheels.
    pub sprung_mass: f64,
    /// About the body's axes through its centre of mass, in kg m^2.
    pub inertia: Vec3,
    /// Of the centre of mass above the ground when the suspension is at its design position.
    pub mass_height: f64,
    pub front: AxleParams,
    pub rear: AxleParams,
    /// Road-wheel angle in rad at full input, positive to the left.
    pub steering_lock: f64,
    /// Mechanical trail in m, from caster.
    pub steering_trail: f64,
    pub steering_arm: f64,
    /// Force coefficients in N/(m/s)^2. Lift ones push down.
    pub drag: f64,
    pub downforce_front: f64,
    pub downforce_rear: f64,
}

impl ChassisParams {
    pub fn is_valid(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChassisState {
    /// Of the body's centre of mass, in the world.
    pub position: Vec3,
    pub velocity: Vec3,
    pub orientation: Quat,
    /// In the world's axes, rad/s.
    pub angular_velocity: Vec3,
    /// Each wheel's travel from its design position along the body's z axis, up being positive.
    pub travel: [f64; 4],
    pub travel_speed: [f64; 4],
}

/// The ground under one wheel. The plane goes through `point`.
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub point: Vec3,
    pub normal: Vec3,
    /// Multiplies the tyre's grip.
    pub grip: f64,
}

/// What the tyre model needs of one wheel, worked out before the forces are known.
#[derive(Clone, Copy, Debug)]
pub struct WheelContact {
    pub load: f64,
    pub point: Vec3,
    /// Unit vectors in the ground plane: where the wheel rolls, and to its left.
    pub forward: Vec3,
    pub left: Vec3,
    pub normal: Vec3,
    /// Of the hub over the ground, along `forward` and `left`.
    pub speed_forward: f64,
    pub speed_left: f64,
    pub camber: f64,
    pub rolling_radius: f64,
}

/// What acts on one wheel, once the tyres and the powertrain have been worked out.
#[derive(Clone, Copy, Debug)]
pub struct WheelForce {
    /// In the ground plane along the contact's axes, in N.
    pub forward: f64,
    pub left: f64,
    pub aligning: f64,
    /// About the axle in N m, that brakes and driveshafts put on the wheel.
    pub axle_torque: f64,
}

/// At rest above the origin, at the design position and facing x.
pub fn initial(_params: &ChassisParams) -> ChassisState {
    ChassisState {
        position: ZERO,
        velocity: ZERO,
        orientation: IDENTITY,
        angular_velocity: ZERO,
        travel: [0.0; 4],
        travel_speed: [0.0; 4],
    }
}

/// Where each wheel's centre is, so that the caller can look up the ground below it.
pub fn wheel_centres(_params: &ChassisParams, _state: &ChassisState) -> [Vec3; 4] {
    [ZERO; 4]
}

/// `steering` is -1 to 1, positive to the left.
pub fn contacts(_params: &ChassisParams, _state: &ChassisState, _steering: f64, ground: &[Ground; 4]) -> [WheelContact; 4] {
    let none = WheelContact {
        load: 0.0,
        point: ground[0].point,
        forward: ZERO,
        left: ZERO,
        normal: ground[0].normal,
        speed_forward: 0.0,
        speed_left: 0.0,
        camber: 0.0,
        rolling_radius: 0.0,
    };
    [none; 4]
}

/// Integrates over `dt` with semi-implicit Euler. Returns the steering rack's force in N, positive
/// if it turns the wheels to the left.
pub fn advance(
    _params: &ChassisParams,
    _state: &mut ChassisState,
    _contacts: &[WheelContact; 4],
    _forces: &[WheelForce; 4],
    _dt: f64,
) -> f64 {
    0.0
}
