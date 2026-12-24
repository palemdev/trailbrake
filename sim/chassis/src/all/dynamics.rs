//! Newton's and Euler's equations for the body and its four sliding wheels.
//!
//! Everything here is in the body's axes. Gravity pulls on every part alike, so the equations are
//! solved without it and it is added to the body's acceleration at the end.

use math::{divide_or, vec3, Vec3, UP, ZERO};
use tb_types::GRAVITY;

use super::geometry::{axle_of, hub, lean_rate_of, recession_of, scrub_of, upright_turn_of};
use super::suspension::strut_forces;
use super::{ChassisParams, ChassisState, WheelContact, WheelForce};

/// A force through some point, and a moment.
#[derive(Clone, Copy)]
struct Wrench {
    force: Vec3,
    moment: Vec3,
}

/// One wheel, as the equations of motion see it.
#[derive(Clone, Copy)]
struct Corner {
    mass: f64,
    /// From the body's centre of mass.
    arm: Vec3,
    /// What the ground does to the wheel at its centre. The moment leaves out what turns the wheel
    /// about its axle, and has what brakes and driveshafts do to the body in return.
    ground: Wrench,
    /// What the spinning wheel does to its bearing by not wanting to turn with it. The body's moment
    /// has it in it.
    gyroscopic: Vec3,
    /// The body's force on the wheel along z, through the strut and the links.
    link: f64,
    /// The acceleration that the wheel would have if the body's and its own speeds stayed the same.
    drift: Vec3,
}

/// A symmetric matrix by its rows.
#[derive(Clone, Copy)]
struct Symmetric {
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

/// Accelerations of the body, without gravity.
#[derive(Clone, Copy)]
struct Response {
    linear: Vec3,
    angular: Vec3,
}

/// Integrates over `dt` with semi-implicit Euler. `air` is the share of its drag that the car feels: 1 on its own, and less
/// in the tow of another one. Returns the steering rack's force in N, positive
/// if it turns the wheels to the left.
pub fn advance(
    params: &ChassisParams,
    state: &mut ChassisState,
    contacts: &[WheelContact; 4],
    forces: &[WheelForce; 4],
    air: f64,
    dt: f64,
) -> f64 {
    let struts = strut_forces(params, state);
    let corners = [
        corner(params, state, &contacts[0], &forces[0], struts[0], 0),
        corner(params, state, &contacts[1], &forces[1], struts[1], 1),
        corner(params, state, &contacts[2], &forces[2], struts[2], 2),
        corner(params, state, &contacts[3], &forces[3], struts[3], 3),
    ];
    let response = respond(params, state, &corners, air);
    integrate(state, &corners, response, dt);
    rack_force(params, forces, &corners)
}

fn corner(
    params: &ChassisParams,
    state: &ChassisState,
    contact: &WheelContact,
    force: &WheelForce,
    strut: f64,
    wheel: usize,
) -> Corner {
    let to_body = state.orientation.inverse();
    let arm = hub(params, state, wheel);
    let lever = contact.point - state.position - state.orientation.rotate(arm);
    let grip = contact.forward * force.forward + contact.left * force.left;
    let (lean_sin, lean_cos) = elementary::sin_cos(contact.camber);
    let axis = contact.left * lean_cos - contact.normal * lean_sin;
    // About the axle the wheel turns freely, so all that comes through it is what brakes and shafts do.
    // The first term's part about it is taken out again.
    let height = -lever.dot(contact.normal) * lean_cos;
    let moment = lever.cross(grip)
        + contact.normal * force.aligning
        + axis * (force.forward * height - force.axle_torque);
    let spin = to_body.rotate(state.angular_velocity);
    let push = to_body.rotate(grip);
    // The bearing turns with the body, and leans about where the wheel points as the camber changes.
    let axis_in_body = to_body.rotate(axis);
    let leaning = axis_in_body.cross(UP) * -lean_rate_of(params, state, wheel);
    let bearing = spin + leaning * state.travel_speed[wheel];
    let gyroscopic = axis_in_body.cross(bearing) * force.angular_momentum;
    // By virtual work: what each force and moment does as the wheel moves up by a metre.
    let through_links = scrub_of(params, wheel) * push.y + recession_of(params, wheel) * push.x
        - upright_turn_of(params, wheel) * force.upright_torque
        + gyroscopic.dot(leaning);
    Corner {
        mass: axle_of(params, wheel).unsprung_mass,
        arm,
        ground: Wrench {
            force: push + to_body.rotate(contact.normal) * contact.load,
            moment: to_body.rotate(moment) + gyroscopic,
        },
        gyroscopic,
        link: through_links - strut,
        drift: spin.cross(spin.cross(arm)) + spin.cross(UP * (2.0 * state.travel_speed[wheel])),
    }
}

/// Drag above or below the centre of mass, and downforce at the axles. The car's shape presses it down
/// only when it drives forwards. `share` is that of the drag along the car.
fn air(params: &ChassisParams, velocity: Vec3, share: f64) -> Wrench {
    let speed = velocity.length();
    let pressure = if velocity.x > 0.0 { velocity.x * velocity.x } else { 0.0 };
    let front = params.downforce_front * pressure;
    let rear = params.downforce_rear * pressure;
    let drag = vec3(params.drag * share * velocity.x, params.side_drag * velocity.y, params.drag * velocity.z) * -speed;
    let lift = vec3(0.0, front * params.front.position + rear * params.rear.position, 0.0);
    Wrench {
        force: drag - UP * (front + rear),
        moment: (UP * (params.drag_height - params.mass_height)).cross(drag) + lift,
    }
}

/// Solves for the body's accelerations. Along x and y the wheels add to its mass; along z they don't,
/// since they slide.
fn respond(params: &ChassisParams, state: &ChassisState, corners: &[Corner; 4], share_of_air: f64) -> Response {
    let to_body = state.orientation.inverse();
    let spin = to_body.rotate(state.angular_velocity);
    let total = total_wrench(params, corners, air(params, to_body.rotate(state.velocity), share_of_air), spin);

    let mut mass = params.sprung_mass;
    let mut lever = ZERO;
    for corner in corners {
        mass += corner.mass;
        lever += corner.arm * corner.mass;
    }
    // Per unit of angular acceleration, the wheels' reaction along x and along y.
    let along_x = vec3(0.0, lever.z, -lever.y);
    let along_y = vec3(-lever.z, 0.0, lever.x);

    let share = divide_or(1.0, mass, 0.0);
    let inertia = inertia_of(params, corners).less(along_x, share).less(along_y, share);
    let moment = total.moment - along_x * (total.force.x * share) - along_y * (total.force.y * share);
    let angular = inertia.solve(moment);
    let linear = vec3(
        (total.force.x - along_x.dot(angular)) * share,
        (total.force.y - along_y.dot(angular)) * share,
        divide_or(total.force.z, params.sprung_mass, 0.0),
    );
    Response { linear, angular }
}

/// Everything that acts on the body, about its centre of mass.
fn total_wrench(params: &ChassisParams, corners: &[Corner; 4], air: Wrench, spin: Vec3) -> Wrench {
    let inertia = params.inertia;
    let momentum = vec3(inertia.x * spin.x, inertia.y * spin.y, inertia.z * spin.z);
    let mut force = air.force;
    let mut moment = air.moment - spin.cross(momentum);
    for corner in corners {
        let sideways = corner.ground.force - corner.drift * corner.mass;
        let on_body = vec3(sideways.x, sideways.y, -corner.link);
        force += on_body;
        moment += corner.arm.cross(on_body) + corner.ground.moment;
    }
    Wrench { force, moment }
}

/// Of the body with its wheels, which resist only across the z axis.
fn inertia_of(params: &ChassisParams, corners: &[Corner; 4]) -> Symmetric {
    let mut x = vec3(params.inertia.x, 0.0, 0.0);
    let mut y = vec3(0.0, params.inertia.y, 0.0);
    let mut z = vec3(0.0, 0.0, params.inertia.z);
    for corner in corners {
        let arm = corner.arm;
        x += vec3(arm.z * arm.z, 0.0, -arm.x * arm.z) * corner.mass;
        y += vec3(0.0, arm.z * arm.z, -arm.y * arm.z) * corner.mass;
        z += vec3(-arm.x * arm.z, -arm.y * arm.z, arm.x * arm.x + arm.y * arm.y) * corner.mass;
    }
    Symmetric { x, y, z }
}

impl Symmetric {
    /// Subtracts `scale` times the outer product of `v` with itself.
    fn less(self, v: Vec3, scale: f64) -> Symmetric {
        Symmetric {
            x: self.x - v * (v.x * scale),
            y: self.y - v * (v.y * scale),
            z: self.z - v * (v.z * scale),
        }
    }

    /// The vector that this matrix takes to `v`, by Cramer's rule. Zero if there is none.
    fn solve(self, v: Vec3) -> Vec3 {
        let x = self.y.cross(self.z);
        let y = self.z.cross(self.x);
        let z = self.x.cross(self.y);
        (x * v.x + y * v.y + z * v.z) * divide_or(1.0, self.x.dot(x), 0.0)
    }
}

fn integrate(state: &mut ChassisState, corners: &[Corner; 4], response: Response, dt: f64) {
    for wheel in 0..4 {
        let corner = corners[wheel];
        let carried = response.linear + response.angular.cross(corner.arm) + corner.drift;
        let own = divide_or(corner.ground.force.z + corner.link, corner.mass, 0.0);
        state.travel_speed[wheel] += (own - carried.z) * dt;
        state.travel[wheel] += state.travel_speed[wheel] * dt;
    }
    state.velocity += (state.orientation.rotate(response.linear) - UP * GRAVITY) * dt;
    state.angular_velocity += state.orientation.rotate(response.angular) * dt;
    state.position += state.velocity * dt;
    state.orientation = state.orientation.advanced(state.angular_velocity, dt);
}

/// The steering axis meets the ground ahead of the contact point, so a side force turns the wheel
/// away from it.
fn rack_force(params: &ChassisParams, forces: &[WheelForce; 4], corners: &[Corner; 4]) -> f64 {
    let left = forces[0].aligning - params.steering_trail * forces[0].left + corners[0].gyroscopic.z;
    let right = forces[1].aligning - params.steering_trail * forces[1].left + corners[1].gyroscopic.z;
    divide_or(left + right, params.steering_arm, 0.0)
}
