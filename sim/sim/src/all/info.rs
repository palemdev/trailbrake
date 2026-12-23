//! What the outside needs to know of a car.

use chassis::AxleParams;
use tb_types::{AxleInfo, CarInfo};
use tyre::{MagicFormula, Rubber};

use super::Car;

/// `car` has to be valid.
pub fn info(car: &Car) -> CarInfo {
    let (front, rear) = chassis::loads_at_rest(&car.chassis);
    CarInfo {
        front: axle(&car.chassis.front, &car.front_tyre, &car.rubber, front),
        rear: axle(&car.chassis.rear, &car.rear_tyre, &car.rubber, rear),
        mass_height: car.chassis.mass_height,
        steering_lock: car.chassis.steering_lock,
        idle_speed: car.powertrain.idle_speed,
        speed_limit: car.powertrain.speed_limit,
        peak_torque: car.powertrain.peak_torque(),
        cylinders: car.powertrain.cylinders,
        shift_speeds: car.powertrain.shift_speeds(),
        gear_ratios: car.powertrain.overall_ratios(),
    }
}

/// A tyre counts as warm while heat and cold leave it this share of its grip.
const WARM: f64 = 0.97;

fn axle(params: &AxleParams, tyre: &MagicFormula, rubber: &Rubber, load: f64) -> AxleInfo {
    let (warm_from, warm_to) = rubber.range_of(WARM);
    let (ratio, tangent) = tyre.peak_slips(&tyre.peak(), load);
    AxleInfo {
        position: params.position,
        track: params.track,
        wheel_radius: params.tyre_radius,
        wheel_width: params.tyre_width,
        load_at_rest: load,
        peak_slip_ratio: ratio,
        peak_slip_tangent: tangent,
        warm_from,
        warm_to,
    }
}
