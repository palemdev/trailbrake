//! What to listen to while the volume is set, since a car at rest has no sound of its tyres.

use math::{vec3, IDENTITY};
use tb_types::{AidsReport, AxleInfo, Body, CarInfo, ControlInput, Ribs, Snapshot, SurfaceKind, Wheel, GRAVITY};

/// In m/s.
const SPEED: f64 = 22.0;
/// How far the tyres slide aside, and how much of their grip that is.
const SLIP_TANGENT: f64 = 0.2;
const GRIP_USED: f64 = 1.4;
/// Of the engine's highest speed and torque.
const REVS: f64 = 0.55;
const TORQUE: f64 = 0.5;

/// The car in a slide that never ends, with the engine at steady revs.
pub fn example(car: &CarInfo) -> Snapshot {
    let wheel = |axle: &AxleInfo, side: f64| Wheel {
        centre: vec3(axle.position, side * 0.5 * axle.track, axle.wheel_radius - car.mass_height),
        steer: 0.0,
        lean: 0.0,
        spin: math::divide_or(SPEED, axle.wheel_radius, 0.0),
        angle: 0.0,
        load: axle.load_at_rest,
        slip_ratio: 0.0,
        slip_tangent: SLIP_TANGENT,
        grip_used: GRIP_USED,
        tread_temperature: 0.5 * (axle.warm_from + axle.warm_to),
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    };
    Snapshot {
        tick: 0,
        // No drive gets there, so the sound of one never glides into this.
        epoch: u64::MAX,
        fault: None,
        body: Body {
            position: vec3(0.0, 0.0, car.mass_height),
            velocity: vec3(SPEED, 0.0, 0.0),
            orientation: IDENTITY,
            angular_velocity: math::ZERO,
        },
        acceleration: vec3(0.0, 0.0, GRAVITY),
        wheels: [wheel(&car.front, 1.0), wheel(&car.front, -1.0), wheel(&car.rear, 1.0), wheel(&car.rear, -1.0)],
        engine_speed: REVS * car.speed_limit,
        engine_torque: TORQUE * car.peak_torque,
        is_stalled: false,
        gear: 2,
        next_gear: 2,
        control: ControlInput { throttle: TORQUE, ..ControlInput::NONE },
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}
