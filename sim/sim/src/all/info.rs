//! What the outside needs to know of a car.

use chassis::AxleParams;
use tb_types::{AxleInfo, CarInfo};
use tyre::MagicFormula;

use super::Car;

/// In m. The car's data doesn't have the tyres' width yet, and only the picture needs it.
const TYRE_WIDTH: f64 = 0.2;

/// `car` has to be valid.
pub fn info(car: &Car) -> CarInfo {
    let (front, rear) = chassis::loads_at_rest(&car.chassis);
    CarInfo {
        front: axle(&car.chassis.front, &car.front_tyre, front),
        rear: axle(&car.chassis.rear, &car.rear_tyre, rear),
        mass_height: car.chassis.mass_height,
        steering_lock: car.chassis.steering_lock,
        idle_speed: car.powertrain.idle_speed,
        speed_limit: car.powertrain.speed_limit,
        shift_speeds: car.powertrain.shift_speeds(),
    }
}

fn axle(params: &AxleParams, tyre: &MagicFormula, load: f64) -> AxleInfo {
    let (ratio, tangent) = tyre.peak_slips(&tyre.peak(), load);
    AxleInfo {
        position: params.position,
        track: params.track,
        wheel_radius: params.tyre_radius,
        wheel_width: TYRE_WIDTH,
        load_at_rest: load,
        peak_slip_ratio: ratio,
        peak_slip_tangent: tangent,
    }
}
