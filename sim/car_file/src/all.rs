//! The car's data file, in the format of `tb_text`.
//!
//! Its sections and their names are the fields of `Car` and of its parts. `[setup]` and the sections after it say what a
//! player may change, and a car may lack them.

use aids::{AidsParams, Slips};
use chassis::{AxleParams, ChassisParams};
use powertrain::PowertrainParams;
use sim::{BodyParams, Car};
use tb_text::{Reader, TextError};
use tyre::{MagicFormula, Rubber};

mod setup;
#[cfg(test)]
mod tests;

pub use setup::{parse_setup, with_setup, write_setup, Balance, Garage, Range, ReadSetup, Setup, Stop, Value, VALUES};

/// Fails on a missing, unknown, repeated or malformed field, and if the car isn't valid. It takes any text without
/// panicking.
pub fn parse_car(text: &str) -> Result<Car, TextError> {
    Ok(parse_garage(text)?.car().clone())
}

/// The same, with what a player may change of the car.
pub fn parse_garage(text: &str) -> Result<Garage, TextError> {
    let garage = read_garage(text)?;
    let car = garage.car();
    let part = if !car.chassis.is_valid() {
        "[chassis], [front_axle] or [rear_axle]"
    } else if !car.body.is_valid() {
        "[body]"
    } else if !car.powertrain.is_valid() {
        "[powertrain]"
    } else if !car.front_tyre.is_valid() {
        "[front_tyre]"
    } else if !car.rear_tyre.is_valid() {
        "[rear_tyre]"
    } else if !car.rubber.is_valid() {
        "[tyre_heat] or [tyre_wear]"
    } else if !car.aids.abs.is_valid() {
        "[abs]"
    } else if !car.aids.traction_control.is_valid() {
        "[traction_control]"
    } else {
        return Ok(garage);
    };
    Err(TextError { line: 0, message: format!("a value in {part} is out of its range") })
}

/// Reads every field, without asking whether the values make a car.
fn read_garage(text: &str) -> Result<Garage, TextError> {
    tb_text::read(text, |file| {
        let car = car(file);
        setup::garage(file, car)
    })
}

fn car(file: &mut Reader<'_>) -> Car {
    Car {
        chassis: chassis(file),
        body: body(file),
        powertrain: powertrain(file),
        front_tyre: tyre(file, "front_tyre"),
        rear_tyre: tyre(file, "rear_tyre"),
        rubber: rubber(file),
        aids: AidsParams { abs: slips(file, "abs"), traction_control: slips(file, "traction_control") },
        held: None,
    }
}

fn rubber(file: &mut Reader<'_>) -> Rubber {
    let (heat, wear) = ("tyre_heat", "tyre_wear");
    Rubber {
        start_surface: file.number(heat, "start_surface"),
        start_core: file.number(heat, "start_core"),
        surface_capacity: file.number(heat, "surface_capacity"),
        core_capacity: file.number(heat, "core_capacity"),
        conduction: file.number(heat, "conduction"),
        heat_share: file.number(heat, "heat_share"),
        air_area: file.number(heat, "air_area"),
        road_conduction: file.number(heat, "road_conduction"),
        grip: file.table(heat, "grip"),
        wear_energy: file.number(wear, "energy"),
        wear_heat: file.number(wear, "heat"),
        wear_span: file.number(wear, "span"),
        worn_grip: file.table(wear, "grip"),
    }
}

fn slips(file: &mut Reader<'_>, section: &str) -> Slips {
    Slips { slip: file.number(section, "slip"), slip_turning: file.number(section, "slip_turning") }
}

fn chassis(file: &mut Reader<'_>) -> ChassisParams {
    let section = "chassis";
    ChassisParams {
        sprung_mass: file.number(section, "sprung_mass"),
        inertia: file.vector(section, "inertia"),
        mass_height: file.number(section, "mass_height"),
        front: axle(file, "front_axle"),
        rear: axle(file, "rear_axle"),
        steering_lock: file.number(section, "steering_lock"),
        ackermann: file.number(section, "ackermann"),
        steering_trail: file.number(section, "steering_trail"),
        steering_arm: file.number(section, "steering_arm"),
        drag: file.number(section, "drag"),
        side_drag: file.number(section, "side_drag"),
        drag_height: file.number(section, "drag_height"),
        downforce_front: file.number(section, "downforce_front"),
        downforce_rear: file.number(section, "downforce_rear"),
    }
}

fn axle(file: &mut Reader<'_>, section: &str) -> AxleParams {
    AxleParams {
        position: file.number(section, "position"),
        track: file.number(section, "track"),
        spring: file.number(section, "spring"),
        bump_damping: file.number(section, "bump_damping"),
        rebound_damping: file.number(section, "rebound_damping"),
        anti_roll: file.number(section, "anti_roll"),
        bump_travel: file.number(section, "bump_travel"),
        droop_travel: file.number(section, "droop_travel"),
        stop_stiffness: file.number(section, "stop_stiffness"),
        roll_centre: file.number(section, "roll_centre"),
        brake_slope: file.number(section, "brake_slope"),
        drive_slope: file.number(section, "drive_slope"),
        unsprung_mass: file.number(section, "unsprung_mass"),
        tyre_radius: file.number(section, "tyre_radius"),
        tyre_width: file.number(section, "tyre_width"),
        tyre_stiffness: file.number(section, "tyre_stiffness"),
        tyre_damping: file.number(section, "tyre_damping"),
        camber: file.table(section, "camber"),
        toe: file.table(section, "toe"),
    }
}

fn body(file: &mut Reader<'_>) -> BodyParams {
    let section = "body";
    BodyParams {
        nose: file.number(section, "nose"),
        tail: file.number(section, "tail"),
        width: file.number(section, "width"),
        floor: file.number(section, "floor"),
        deck: file.number(section, "deck"),
        roof: file.number(section, "roof"),
        roof_position: file.number(section, "roof_position"),
        roof_width: file.number(section, "roof_width"),
    }
}

fn powertrain(file: &mut Reader<'_>) -> PowertrainParams {
    let section = "powertrain";
    PowertrainParams {
        torque: file.table(section, "torque"),
        engine_braking: file.table(section, "engine_braking"),
        engine_inertia: file.number(section, "engine_inertia"),
        cylinders: count(file, section, "cylinders"),
        idle_speed: file.number(section, "idle_speed"),
        speed_limit: file.number(section, "speed_limit"),
        clutch_capacity: file.number(section, "clutch_capacity"),
        gear_ratios: file.list(section, "gear_ratios"),
        reverse_ratio: file.number(section, "reverse_ratio"),
        final_ratio: file.number(section, "final_ratio"),
        efficiency: file.number(section, "efficiency"),
        shift_time: file.number(section, "shift_time"),
        differential_preload: file.number(section, "differential_preload"),
        differential_ramp: file.number(section, "differential_ramp"),
        differential_coast_ramp: file.number(section, "differential_coast_ramp"),
        brake_torque: file.number(section, "brake_torque"),
        brake_bias: file.number(section, "brake_bias"),
        wheel_inertia: file.number(section, "wheel_inertia"),
    }
}

fn count(file: &mut Reader<'_>, section: &str, name: &str) -> u32 {
    let number = file.number(section, name);
    let whole = number as u32;
    if whole as f64 != number {
        let line = file.line_of(section, name);
        file.refuse(line, format!("{name} has to be a whole number"));
    }
    whole
}

fn tyre(file: &mut Reader<'_>, section: &str) -> MagicFormula {
    MagicFormula {
        grip_forward: file.number(section, "grip_forward"),
        grip_left: file.number(section, "grip_left"),
        load_sensitivity: file.number(section, "load_sensitivity"),
        nominal_load: file.number(section, "nominal_load"),
        stiffness_forward: file.number(section, "stiffness_forward"),
        stiffness_left: file.number(section, "stiffness_left"),
        shape_forward: file.number(section, "shape_forward"),
        shape_left: file.number(section, "shape_left"),
        curvature_forward: file.number(section, "curvature_forward"),
        curvature_left: file.number(section, "curvature_left"),
        camber_thrust: file.number(section, "camber_thrust"),
        trail: file.number(section, "trail"),
        relaxation_forward: file.number(section, "relaxation_forward"),
        relaxation_left: file.number(section, "relaxation_left"),
        rolling_resistance: file.number(section, "rolling_resistance"),
    }
}
