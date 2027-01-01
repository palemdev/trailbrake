mod controls;
mod devices;
mod feel;
mod finder;
mod motion;
mod rig;
mod rumble;
mod shifter;

use math::{vec3, IDENTITY, ZERO};
use tb_types::{AidsReport, AxleInfo, Body, CarInfo, ControlInput, Ribs, Snapshot, SurfaceKind, Wheel};

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn axle(position: f64, load_at_rest: f64, peak_slip_tangent: f64) -> AxleInfo {
    AxleInfo {
        position,
        track: 1.5,
        wheel_radius: 0.306,
        wheel_width: 0.2,
        load_at_rest,
        peak_slip_ratio: 0.12,
        peak_slip_tangent,
        warm_from: 30.0,
        warm_to: 80.0,
    }
}

/// The roadster, rounded.
fn car() -> CarInfo {
    CarInfo {
        front: axle(1.245, 2300.0, 0.1669),
        rear: axle(-1.105, 2600.0, 0.1485),
        is_front_driven: false,
        mass_height: 0.47,
        length: 3.96,
        width: 1.74,
        steering_lock: 0.5585,
        turning_grip: 9.4,
        turning_grip_by_square: 0.0,
        locking_pedal: 0.735,
        locking_pedal_by_square: 0.0,
        grip_left: tb_types::GripLeft::ALL,
        idle_speed: 89.0,
        speed_limit: 785.4,
        peak_torque: 215.0,
        cylinders: 4,
        shift_speeds: vec![738.0; 5],
        gear_ratios: vec![13.5, 9.2, 6.9, 5.4, 4.3, 3.3],
    }
}

/// On asphalt, rolling freely.
fn wheel() -> Wheel {
    Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: 0.0,
        load: 2500.0,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        tread_temperature: 50.0,
        wear: 0.0,
        condition: 1.0,
        surface: SurfaceKind::Asphalt,
        ribs: Ribs::NONE,
        bumps: 0.0,
    }
}

/// Straight ahead at `speed`.
fn snapshot(speed: f64) -> Snapshot {
    Snapshot {
        tick: 5000,
        epoch: 0,
        fault: None,
        body: Body { position: ZERO, velocity: vec3(speed, 0.0, 0.0), orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: ZERO,
        wheels: [wheel(); 4],
        engine_speed: 300.0,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 3,
        next_gear: 3,
        control: ControlInput::NONE,
        aids: AidsReport::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
        wall_speed: 0.0,
    }
}
