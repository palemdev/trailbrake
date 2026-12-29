//! What the outside needs to know of a car.

use chassis::AxleParams;
use math::{clamp, divide_or};
use tb_types::{AxleInfo, CarInfo, GripLeft, Weather, GRAVITY};
use tyre::{MagicFormula, Rubber};

use super::Car;

/// `car` has to be valid. For one on a wet road there is `info_in`.
pub fn info(car: &Car) -> CarInfo {
    info_in(car, Weather::Dry)
}

/// The car as `Car::for_weather` gives it for this weather.
pub fn info_in(car: &Car, weather: Weather) -> CarInfo {
    let (front, rear) = chassis::loads_at_rest(&car.chassis);
    let (turning_grip, turning_grip_by_square) = turning_grip(car);
    let (locking_pedal, locking_pedal_by_square) = locking_pedal(car);
    CarInfo {
        front: axle(&car.chassis.front, &car.front_tyre, &car.rubber, front),
        rear: axle(&car.chassis.rear, &car.rear_tyre, &car.rubber, rear),
        is_front_driven: car.powertrain.is_front_driven,
        mass_height: car.chassis.mass_height,
        length: car.body.nose - car.body.tail,
        width: car.body.width,
        steering_lock: car.chassis.steering_lock,
        turning_grip,
        turning_grip_by_square,
        locking_pedal,
        locking_pedal_by_square,
        grip_left: grip_left(car, weather),
        idle_speed: car.powertrain.idle_speed,
        speed_limit: car.powertrain.speed_limit,
        peak_torque: car.powertrain.peak_torque(),
        cylinders: car.powertrain.cylinders,
        shift_speeds: car.powertrain.shift_speeds(),
        gear_ratios: car.powertrain.overall_ratios(),
    }
}

fn grip_left(car: &Car, weather: Weather) -> GripLeft {
    let mut left = GripLeft::ALL;
    if weather.is_wet() {
        for (step, share) in left.shares.iter_mut().enumerate() {
            *share = car.water.share(weather.water(), step as f64 * GripLeft::STEP);
        }
    }
    left
}

/// A steady turn gets so much out of the axle that gives way first, since the car's weight moves to the outer wheels, and
/// the driven ones push too. `driver::Limits` calculates it and comes to this share for the roadster at any speed.
const STEADY: f64 = 0.87;
/// Downforce counts as it does at this speed in m/s.
const FAST: f64 = 50.0;

/// `CarInfo::turning_grip` and `turning_grip_by_square`.
pub(super) fn turning_grip(car: &Car) -> (f64, f64) {
    let (front, rear) = chassis::loads_at_rest(&car.chassis);
    // By the load of each wheel, of which the axle carries its share of the car.
    let holds = |tyre: &MagicFormula, load: f64, downforce: f64| {
        let pressed = load + 0.5 * downforce;
        let excess = divide_or(pressed, tyre.nominal_load, 1.0) - 1.0;
        let friction = tyre.grip_left * clamp(1.0 - tyre.load_sensitivity * excess, 0.2, 2.0);
        divide_or(friction * pressed, load, 0.0) * GRAVITY
    };
    let at = |speed: f64| {
        let square = speed * speed;
        let front = holds(&car.front_tyre, front, car.chassis.downforce_front * square);
        STEADY * front.min(holds(&car.rear_tyre, rear, car.chassis.downforce_rear * square))
    };
    let slow = at(0.0);
    (slow, (at(FAST) - slow) / (FAST * FAST))
}

/// `CarInfo::locking_pedal` and `locking_pedal_by_square`. The pedal and the weight that it moves forward depend on each
/// other, and settle.
fn locking_pedal(car: &Car) -> (f64, f64) {
    const ROUNDS: usize = 40;
    let (chassis, parts) = (&car.chassis, &car.powertrain);
    let (front, rear) = chassis::loads_at_rest(chassis);
    let wheelbase = chassis.front.position - chassis.rear.position;
    let holds = |tyre: &MagicFormula, load: f64| {
        let excess = divide_or(0.5 * load, tyre.nominal_load, 1.0) - 1.0;
        tyre.grip_forward * clamp(1.0 - tyre.load_sensitivity * excess, 0.2, 2.0) * load
    };
    // What the whole pedal pushes with at each axle.
    let by_front = divide_or(parts.brake_torque * parts.brake_bias, chassis.front.tyre_radius, 0.0);
    let by_rear = divide_or(parts.brake_torque * (1.0 - parts.brake_bias), chassis.rear.tyre_radius, 0.0);
    let at = |speed: f64| {
        let square = speed * speed;
        let mut pedal = 0.0;
        for _ in 0..ROUNDS {
            let moved = divide_or(pedal * (by_front + by_rear) * chassis.mass_height, wheelbase, 0.0);
            let front = (2.0 * front + chassis.downforce_front * square + moved).max(0.0);
            let rear = (2.0 * rear + chassis.downforce_rear * square - moved).max(0.0);
            let locks = divide_or(holds(&car.front_tyre, front), by_front, 1.0)
                .min(divide_or(holds(&car.rear_tyre, rear), by_rear, 1.0));
            pedal = 0.5 * (pedal + clamp(locks, 0.0, 10.0));
        }
        pedal
    };
    let slow = at(0.0);
    (slow, (at(FAST) - slow) / (FAST * FAST))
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
