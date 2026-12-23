//! Which parameters the model can work with.

use math::{is_within, Lut, Vec3};

use super::geometry::{sprung_load, static_squash};
use super::{AxleParams, ChassisParams};

/// The longest step in seconds that valid parameters are stable at.
const LONGEST_STEP: f64 = 0.001;

impl ChassisParams {
    /// Whether every parameter is finite and in a range that `contacts` and `advance` can work with.
    pub fn is_valid(&self) -> bool {
        is_within(self.sprung_mass, 50.0, 10_000.0)
            && is_inertia(self.inertia)
            && is_within(self.mass_height, 0.05, 3.0)
            && is_within(self.front.position, 0.1, 10.0)
            && is_within(self.rear.position, -10.0, -0.1)
            && self.front.is_valid()
            && self.rear.is_valid()
            && self.is_axle_stable(&self.front, 0)
            && self.is_axle_stable(&self.rear, 2)
            && is_within(self.steering_lock, 0.0, 1.5)
            && is_within(self.ackermann, -2.0, 2.0)
            && is_within(self.steering_trail, -0.5, 0.5)
            && is_within(self.steering_arm, 0.01, 1.0)
            && is_within(self.drag, 0.0, 100.0)
            && is_within(self.side_drag, 0.0, 100.0)
            && is_within(self.drag_height, 0.0, 3.0)
            && is_within(self.downforce_front, -100.0, 100.0)
            && is_within(self.downforce_rear, -100.0, 100.0)
    }

    /// Whether the tyres carry the car at rest without being pressed flat, and whether the wheel is
    /// heavy enough for its springs and dampers. Semi-implicit Euler diverges at 4 here.
    fn is_axle_stable(&self, axle: &AxleParams, wheel: usize) -> bool {
        let stiffness = axle.spring + 2.0 * axle.anti_roll + axle.stop_stiffness + axle.tyre_stiffness;
        let damping = axle.bump_damping.max(axle.rebound_damping) + axle.tyre_damping;
        let rate = (stiffness * LONGEST_STEP + 2.0 * damping) * LONGEST_STEP / axle.unsprung_mass;
        rate < 1.0 && static_squash(self, wheel) < 0.3 * axle.tyre_radius && sprung_load(self, wheel) > 0.0
    }
}

impl AxleParams {
    fn is_valid(&self) -> bool {
        is_within(self.track, 0.2, 5.0)
            && is_within(self.spring, 1.0, 1e7)
            && is_within(self.bump_damping, 0.0, 1e6)
            && is_within(self.rebound_damping, 0.0, 1e6)
            && is_within(self.anti_roll, 0.0, 1e7)
            && is_within(self.bump_travel, 0.0, 0.5)
            && is_within(self.droop_travel, 0.0, 0.5)
            && is_within(self.stop_stiffness, 0.0, 1e7)
            && is_within(self.roll_centre, -1.0, 1.0)
            && is_within(self.brake_slope, -0.5, 0.5)
            && is_within(self.drive_slope, -0.5, 0.5)
            && is_within(self.unsprung_mass, 1.0, 1000.0)
            && is_within(self.tyre_radius, 0.05, 2.0)
            && is_within(self.tyre_width, 0.02, 1.0)
            && is_within(self.tyre_stiffness, 1000.0, 1e7)
            && is_within(self.tyre_damping, 0.0, 1e6)
            && is_small_angle(&self.camber)
            && is_small_angle(&self.toe)
    }
}

/// No solid body has a principal moment that is larger than the other two together.
fn is_inertia(inertia: Vec3) -> bool {
    is_within(inertia.x, 1.0, 1e6)
        && is_within(inertia.y, 1.0, 1e6)
        && is_within(inertia.z, 1.0, 1e6)
        && inertia.x <= inertia.y + inertia.z
        && inertia.y <= inertia.z + inertia.x
        && inertia.z <= inertia.x + inertia.y
}

/// Looks every 5 mm of travel, so it can miss a spike between two of them.
fn is_small_angle(table: &Lut) -> bool {
    for i in 0..201 {
        if !is_within(table.at(-0.5 + 0.005 * i as f64), -0.5, 0.5) {
            return false;
        }
    }
    true
}
