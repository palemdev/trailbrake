//! The body, the suspension and the air.
//!
//! The body is rigid. Each wheel is a point mass that slides along the body's z axis and otherwise
//! moves with it, so whatever the ground does to a wheel sideways goes straight into the body, and
//! what it does along that axis goes through the suspension. Wheel spin belongs to the powertrain.
//!
//! Wheels are in the order front left, front right, rear left, rear right.

use math::{vec3, Lut, Quat, Vec3, IDENTITY, ZERO};

mod balance;
mod contact;
mod dynamics;
mod geometry;
mod suspension;
#[cfg(test)]
mod tests;
mod valid;

pub use balance::front_transfer_share;
pub use contact::contacts;
pub use dynamics::advance;
pub use geometry::{loads_at_rest, wheel_centres, wheel_poses, WheelPose};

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
    /// Force at each wheel per metre that one side's travel differs from the other's.
    pub anti_roll: f64,
    /// Travel in m from the design position to each stop, and the stops' stiffness.
    pub bump_travel: f64,
    pub droop_travel: f64,
    pub stop_stiffness: f64,
    /// Height above the ground.
    pub roll_centre: f64,
    /// The suspension as seen from the side, which gives anti-dive and anti-squat: how far a wheel
    /// moves away from the car's middle per metre of bump. `brake_slope` is for its contact point while
    /// it turns with its upright, and `drive_slope` for its centre. They are the slopes of the lines
    /// from these points to the side-view swing centre, and 0 is none. docs/physics/chassis.md has the
    /// percentages.
    pub brake_slope: f64,
    pub drive_slope: f64,
    pub unsprung_mass: f64,
    pub tyre_radius: f64,
    /// In m. The model rolls on a line, so only others go by it.
    pub tyre_width: f64,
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
    /// Road-wheel angle in rad at full input, positive to the left. It is the angle of a single wheel
    /// in the middle of the axle.
    pub steering_lock: f64,
    /// How much more the inner wheel turns than the outer one: 0 is parallel, and with 1 both roll about
    /// one centre without slip at walking pace.
    pub ackermann: f64,
    /// Mechanical trail in m, from caster.
    pub steering_trail: f64,
    pub steering_arm: f64,
    /// Force coefficients in N/(m/s)^2. Lift ones push down at the axles. `side_drag` is the drag of the
    /// car's flank, and gives the side force at small angles too.
    pub drag: f64,
    pub side_drag: f64,
    /// Above the ground, where drag and side force act. It is 0 if the lift was measured at the wheels in
    /// a wind tunnel, since that has the drag's moment in it.
    pub drag_height: f64,
    pub downforce_front: f64,
    pub downforce_rear: f64,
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

/// What the tyre model needs of one wheel, worked out before the forces are known.
#[derive(Clone, Copy, Debug)]
pub struct WheelContact {
    pub load: f64,
    pub point: Vec3,
    /// Unit vectors in the ground plane: where the wheel rolls, and to its left.
    pub forward: Vec3,
    pub left: Vec3,
    pub normal: Vec3,
    /// Of the contact point over the ground along `forward` and `left`, if the wheel didn't turn
    /// about its axle. Without camber, `speed_forward` is the hub's.
    pub speed_forward: f64,
    pub speed_left: f64,
    /// Against the ground, positive if the top leans to the wheel's left.
    pub camber: f64,
    /// The way that a wheel without slip rolls per radian. The slip goes by it, and so does the torque
    /// of `WheelForce::forward` about the axle, so that slip only takes power. It is more than the
    /// hub's height, since a tyre that sinks hardly gets a shorter tread. The load then acts a few mm
    /// off `point`, which makes up for the difference.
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
    /// The part of `axle_torque` that the upright reacts: that of a brake on the upright, and the drive
    /// of a live axle or a motor in the hub. The body reacts the rest directly.
    pub upright_torque: f64,
    /// Of the wheel about its axle in kg m^2/s, positive when rolling forward.
    pub angular_momentum: f64,
}

/// At rest above the origin, at the design position and facing x. On level ground through the
/// origin this is the equilibrium.
pub fn initial(params: &ChassisParams) -> ChassisState {
    ChassisState {
        position: vec3(0.0, 0.0, params.mass_height),
        velocity: ZERO,
        orientation: IDENTITY,
        angular_velocity: ZERO,
        travel: [0.0; 4],
        travel_speed: [0.0; 4],
    }
}
