//! The car's data file.
//!
//! A line is `name = value`, a `[section]`, blank, or a comment from `#`. A value is a number, or a
//! list of numbers separated by commas; a table is a list of `x : y` pairs. Units are SI.
//!
//! The sections and their names are the fields of `Car` and of its parts.

use s2_chassis::{AxleParams, ChassisParams};
use s2_math::{Lut, Vec3};
use s2_powertrain::PowertrainParams;
use s2_sim::Car;
use s2_tyre::MagicFormula;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq)]
pub struct DataError {
    /// From 1, or 0 if the error isn't about one line.
    pub line: usize,
    pub message: String,
}

/// Fails on a missing, unknown, repeated or malformed field, and if the car isn't valid. It takes
/// any text without panicking.
pub fn parse_car(text: &str) -> Result<Car, DataError> {
    let car = read_car(text)?;
    let part = if !car.chassis.is_valid() {
        "[chassis], [front_axle] or [rear_axle]"
    } else if !car.powertrain.is_valid() {
        "[powertrain]"
    } else if !car.front_tyre.is_valid() {
        "[front_tyre]"
    } else if !car.rear_tyre.is_valid() {
        "[rear_tyre]"
    } else {
        return Ok(car);
    };
    fail(0, format!("a value in {part} is out of its range"))
}

/// Reads every field, without asking whether the values make a car.
fn read_car(text: &str) -> Result<Car, DataError> {
    let file = File { fields: read_fields(text)? };
    Ok(Car {
        chassis: chassis(&file)?,
        powertrain: powertrain(&file)?,
        front_tyre: tyre(&file, "front_tyre")?,
        rear_tyre: tyre(&file, "rear_tyre")?,
    })
}

fn fail<T>(line: usize, message: String) -> Result<T, DataError> {
    Err(DataError { line, message })
}

/// Whether the file may have this name in this section. A new field goes here and in the function
/// below that reads its section.
fn is_known(section: &str, name: &str) -> bool {
    match section {
        "chassis" => is_chassis_field(name),
        "front_axle" | "rear_axle" => is_axle_field(name),
        "powertrain" => is_powertrain_field(name),
        "front_tyre" | "rear_tyre" => is_tyre_field(name),
        _ => false,
    }
}

fn is_section(name: &str) -> bool {
    match name {
        "chassis" | "front_axle" | "rear_axle" | "powertrain" | "front_tyre" | "rear_tyre" => true,
        _ => false,
    }
}

fn is_chassis_field(name: &str) -> bool {
    match name {
        "sprung_mass" | "inertia" | "mass_height" | "steering_lock" | "steering_trail" | "steering_arm" | "drag"
        | "downforce_front" | "downforce_rear" => true,
        _ => false,
    }
}

fn chassis(file: &File) -> Result<ChassisParams, DataError> {
    let section = "chassis";
    Ok(ChassisParams {
        sprung_mass: file.number(section, "sprung_mass")?,
        inertia: file.vector(section, "inertia")?,
        mass_height: file.number(section, "mass_height")?,
        front: axle(file, "front_axle")?,
        rear: axle(file, "rear_axle")?,
        steering_lock: file.number(section, "steering_lock")?,
        steering_trail: file.number(section, "steering_trail")?,
        steering_arm: file.number(section, "steering_arm")?,
        drag: file.number(section, "drag")?,
        downforce_front: file.number(section, "downforce_front")?,
        downforce_rear: file.number(section, "downforce_rear")?,
    })
}

fn is_axle_field(name: &str) -> bool {
    match name {
        "position" | "track" | "spring" | "bump_damping" | "rebound_damping" | "anti_roll" | "bump_travel"
        | "droop_travel" | "stop_stiffness" | "roll_centre" | "unsprung_mass" | "tyre_radius" | "tyre_stiffness"
        | "tyre_damping" | "camber" | "toe" => true,
        _ => false,
    }
}

fn axle(file: &File, section: &str) -> Result<AxleParams, DataError> {
    Ok(AxleParams {
        position: file.number(section, "position")?,
        track: file.number(section, "track")?,
        spring: file.number(section, "spring")?,
        bump_damping: file.number(section, "bump_damping")?,
        rebound_damping: file.number(section, "rebound_damping")?,
        anti_roll: file.number(section, "anti_roll")?,
        bump_travel: file.number(section, "bump_travel")?,
        droop_travel: file.number(section, "droop_travel")?,
        stop_stiffness: file.number(section, "stop_stiffness")?,
        roll_centre: file.number(section, "roll_centre")?,
        unsprung_mass: file.number(section, "unsprung_mass")?,
        tyre_radius: file.number(section, "tyre_radius")?,
        tyre_stiffness: file.number(section, "tyre_stiffness")?,
        tyre_damping: file.number(section, "tyre_damping")?,
        camber: file.table(section, "camber")?,
        toe: file.table(section, "toe")?,
    })
}

fn is_powertrain_field(name: &str) -> bool {
    match name {
        "torque" | "engine_braking" | "engine_inertia" | "idle_speed" | "speed_limit" | "clutch_capacity"
        | "gear_ratios" | "reverse_ratio" | "final_ratio" | "efficiency" | "shift_time" | "differential_preload"
        | "differential_ramp" | "differential_coast_ramp" | "brake_torque" | "brake_bias" | "wheel_inertia" => true,
        _ => false,
    }
}

fn powertrain(file: &File) -> Result<PowertrainParams, DataError> {
    let section = "powertrain";
    Ok(PowertrainParams {
        torque: file.table(section, "torque")?,
        engine_braking: file.table(section, "engine_braking")?,
        engine_inertia: file.number(section, "engine_inertia")?,
        idle_speed: file.number(section, "idle_speed")?,
        speed_limit: file.number(section, "speed_limit")?,
        clutch_capacity: file.number(section, "clutch_capacity")?,
        gear_ratios: file.list(section, "gear_ratios")?,
        reverse_ratio: file.number(section, "reverse_ratio")?,
        final_ratio: file.number(section, "final_ratio")?,
        efficiency: file.number(section, "efficiency")?,
        shift_time: file.number(section, "shift_time")?,
        differential_preload: file.number(section, "differential_preload")?,
        differential_ramp: file.number(section, "differential_ramp")?,
        differential_coast_ramp: file.number(section, "differential_coast_ramp")?,
        brake_torque: file.number(section, "brake_torque")?,
        brake_bias: file.number(section, "brake_bias")?,
        wheel_inertia: file.number(section, "wheel_inertia")?,
    })
}

fn is_tyre_field(name: &str) -> bool {
    match name {
        "grip_forward" | "grip_left" | "load_sensitivity" | "nominal_load" | "stiffness_forward" | "stiffness_left"
        | "shape_forward" | "shape_left" | "curvature_forward" | "curvature_left" | "camber_thrust" | "trail"
        | "relaxation_forward" | "relaxation_left" | "rolling_resistance" => true,
        _ => false,
    }
}

fn tyre(file: &File, section: &str) -> Result<MagicFormula, DataError> {
    Ok(MagicFormula {
        grip_forward: file.number(section, "grip_forward")?,
        grip_left: file.number(section, "grip_left")?,
        load_sensitivity: file.number(section, "load_sensitivity")?,
        nominal_load: file.number(section, "nominal_load")?,
        stiffness_forward: file.number(section, "stiffness_forward")?,
        stiffness_left: file.number(section, "stiffness_left")?,
        shape_forward: file.number(section, "shape_forward")?,
        shape_left: file.number(section, "shape_left")?,
        curvature_forward: file.number(section, "curvature_forward")?,
        curvature_left: file.number(section, "curvature_left")?,
        camber_thrust: file.number(section, "camber_thrust")?,
        trail: file.number(section, "trail")?,
        relaxation_forward: file.number(section, "relaxation_forward")?,
        relaxation_left: file.number(section, "relaxation_left")?,
        rolling_resistance: file.number(section, "rolling_resistance")?,
    })
}

/// One line `name = value`.
#[derive(Clone, Copy)]
struct Field<'a> {
    line: usize,
    section: &'a str,
    name: &'a str,
    value: &'a str,
}

/// Splits the text into fields, each of them known and none of them twice.
fn read_fields(text: &str) -> Result<Vec<Field<'_>>, DataError> {
    let mut fields: Vec<Field<'_>> = Vec::new();
    let mut section = "";
    let mut line = 0;
    for whole in text.lines() {
        line += 1;
        let content = match whole.split_once('#') {
            Some((before, _)) => before.trim(),
            None => whole.trim(),
        };
        if content.is_empty() {
            continue;
        }
        if let Some(rest) = content.strip_prefix('[') {
            section = read_header(line, content, rest)?;
            continue;
        }
        let Some((name, value)) = content.split_once('=') else {
            return fail(line, format!("expected `name = value` or `[section]`, found `{content}`"));
        };
        let field = Field { line, section, name: name.trim(), value: value.trim() };
        check_field(&fields, &field)?;
        fields.push(field);
    }
    Ok(fields)
}

fn read_header<'a>(line: usize, content: &str, rest: &'a str) -> Result<&'a str, DataError> {
    let Some(inside) = rest.strip_suffix(']') else {
        return fail(line, format!("`{content}` lacks its closing bracket"));
    };
    let name = inside.trim();
    if !is_section(name) {
        return fail(line, format!("unknown section [{name}]"));
    }
    Ok(name)
}

fn check_field(earlier: &[Field<'_>], field: &Field<'_>) -> Result<(), DataError> {
    let (section, name) = (field.section, field.name);
    if section.is_empty() {
        return fail(field.line, format!("`{name}` comes before the first section"));
    }
    if !is_known(section, name) {
        return fail(field.line, format!("unknown field `{name}` in [{section}]"));
    }
    for i in 0..earlier.len() {
        let other = earlier[i];
        if other.section == section && other.name == name {
            return fail(field.line, format!("`{name}` in [{section}] repeats line {}", other.line));
        }
    }
    Ok(())
}

struct File<'a> {
    fields: Vec<Field<'a>>,
}

impl<'a> File<'a> {
    fn find(&self, section: &str, name: &str) -> Result<Field<'a>, DataError> {
        for i in 0..self.fields.len() {
            let field = self.fields[i];
            if field.section == section && field.name == name {
                return Ok(field);
            }
        }
        fail(0, format!("[{section}] lacks `{name}`"))
    }

    fn number(&self, section: &str, name: &str) -> Result<f64, DataError> {
        let field = self.find(section, name)?;
        number_in(&field, field.value)
    }

    fn list(&self, section: &str, name: &str) -> Result<Vec<f64>, DataError> {
        let field = self.find(section, name)?;
        let mut numbers = Vec::new();
        for part in field.value.split(',') {
            numbers.push(number_in(&field, part)?);
        }
        Ok(numbers)
    }

    fn vector(&self, section: &str, name: &str) -> Result<Vec3, DataError> {
        let field = self.find(section, name)?;
        let numbers = self.list(section, name)?;
        if numbers.len() != 3 {
            return fail(field.line, format!("`{name}` needs 3 numbers, found {}", numbers.len()));
        }
        Ok(Vec3 { x: numbers[0], y: numbers[1], z: numbers[2] })
    }

    fn table(&self, section: &str, name: &str) -> Result<Lut, DataError> {
        let field = self.find(section, name)?;
        let mut points = Vec::new();
        for part in field.value.split(',') {
            let Some((x, y)) = part.split_once(':') else {
                return fail(field.line, format!("`{name}` needs pairs `x : y`, found `{}`", part.trim()));
            };
            points.push((number_in(&field, x)?, number_in(&field, y)?));
        }
        match Lut::new(points) {
            Some(table) => Ok(table),
            None => fail(field.line, format!("the first numbers of `{name}` have to increase")),
        }
    }
}

/// A finite number. `parse` also takes `inf`, `nan` and numbers that are too large.
fn number_in(field: &Field<'_>, text: &str) -> Result<f64, DataError> {
    let text = text.trim();
    if text.is_empty() {
        return fail(field.line, format!("`{}` lacks a number", field.name));
    }
    let number = text.parse::<f64>().unwrap_or(f64::NAN);
    if !number.is_finite() {
        return fail(field.line, format!("`{}` needs a finite number, found `{text}`", field.name));
    }
    Ok(number)
}
