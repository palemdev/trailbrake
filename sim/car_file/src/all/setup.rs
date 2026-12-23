//! What a player may change of a car, and how far. docs/M2-SETUP.md has the reasons and the measurements.
//!
//! The car's file says in `[setup]` how far each value may go. A setup holds the values that differ from the car's own.
//! `Garage::fit` makes it one that this car may drive with, and `with_setup` writes that into the car file's text.

use chassis::front_transfer_share;
use sim::Car;
use tb_text::Reader;

#[cfg(test)]
mod tests;

/// How many values there are, in the order of `Value::ALL`.
pub const VALUES: usize = 8;
/// More steps than this between least and most are refused.
const MOST_STEPS: f64 = 100.0;
/// Of a name, in characters.
const LONGEST_NAME: usize = 24;
/// Setups that come with a car, by their section, and their names for people.
const PRESETS: [(&str, &str); 2] = [("steady", "Steady"), ("lively", "Lively")];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    /// Anti-roll bars and springs in N/m, as in `AxleParams`.
    FrontBar,
    RearBar,
    FrontSpring,
    RearSpring,
    /// The differential's locking on the throttle and off it, and the others as in `PowertrainParams`.
    PowerRamp,
    CoastRamp,
    BrakeBias,
    FinalRatio,
}

impl Value {
    pub const ALL: [Value; VALUES] = [
        Value::FrontBar,
        Value::RearBar,
        Value::FrontSpring,
        Value::RearSpring,
        Value::PowerRamp,
        Value::CoastRamp,
        Value::BrakeBias,
        Value::FinalRatio,
    ];

    /// Its section and name in the car's file.
    fn field(self) -> (&'static str, &'static str) {
        match self {
            Value::FrontBar => ("front_axle", "anti_roll"),
            Value::RearBar => ("rear_axle", "anti_roll"),
            Value::FrontSpring => ("front_axle", "spring"),
            Value::RearSpring => ("rear_axle", "spring"),
            Value::PowerRamp => ("powertrain", "differential_ramp"),
            Value::CoastRamp => ("powertrain", "differential_coast_ramp"),
            Value::BrakeBias => ("powertrain", "brake_bias"),
            Value::FinalRatio => ("powertrain", "final_ratio"),
        }
    }

    /// Its name in a setup, such as `front_axle.anti_roll`.
    fn path(self) -> String {
        let (section, name) = self.field();
        format!("{section}.{name}")
    }

    pub fn of(self, car: &Car) -> f64 {
        match self {
            Value::FrontBar => car.chassis.front.anti_roll,
            Value::RearBar => car.chassis.rear.anti_roll,
            Value::FrontSpring => car.chassis.front.spring,
            Value::RearSpring => car.chassis.rear.spring,
            Value::PowerRamp => car.powertrain.differential_ramp,
            Value::CoastRamp => car.powertrain.differential_coast_ramp,
            Value::BrakeBias => car.powertrain.brake_bias,
            Value::FinalRatio => car.powertrain.final_ratio,
        }
    }

    fn set(self, car: &mut Car, value: f64) {
        match self {
            Value::FrontBar => car.chassis.front.anti_roll = value,
            Value::RearBar => car.chassis.rear.anti_roll = value,
            Value::FrontSpring => car.chassis.front.spring = value,
            Value::RearSpring => car.chassis.rear.spring = value,
            Value::PowerRamp => car.powertrain.differential_ramp = value,
            Value::CoastRamp => car.powertrain.differential_coast_ramp = value,
            Value::BrakeBias => car.powertrain.brake_bias = value,
            Value::FinalRatio => car.powertrain.final_ratio = value,
        }
    }
}

/// Values that differ from the car's own, in the order of `Value::ALL`.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    /// For people: 1 to 24 printable ASCII characters without `#`.
    pub name: String,
    pub values: [Option<f64>; VALUES],
}

impl Setup {
    pub fn new(name: &str) -> Setup {
        Setup { name: clean(name), values: [None; VALUES] }
    }
}

/// How far a value may go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub least: f64,
    pub most: f64,
    pub step: f64,
}

/// How a car takes a bend. The lower a number, the sooner the tail comes round, and with more the car runs wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Balance {
    /// The front axle's share of the load that a bend moves, 0 to 1.
    pub on_throttle: f64,
    /// The same, with what brake balance and locking off the throttle do for a car that brakes into a bend.
    pub on_brakes: f64,
}

/// What `[setup]` says besides the ranges. The weights say how much of the load's share one unit of a value is worth.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Limits {
    least: Balance,
    bias_weight: f64,
    coast_weight: f64,
}

/// Why a value goes no further.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// It is at the end of its range, or the car can't be built like that.
    Range,
    /// The tail would come round on the throttle.
    Throttle,
    /// The tail would come round when braking into a bend.
    Brakes,
}

/// A car as its file has it, with what a player may change.
#[derive(Clone, Debug)]
pub struct Garage {
    /// Without a setup.
    car: Car,
    ranges: [Option<Range>; VALUES],
    /// `None` if nothing can be changed.
    limits: Option<Limits>,
    /// Those of the file, after `Standard`, as they stand there.
    presets: Vec<Setup>,
}

/// Steps of each value away from the car's own.
type Steps = [i32; VALUES];

impl Garage {
    /// The car of the file, without a setup.
    pub fn car(&self) -> &Car {
        &self.car
    }

    /// `None` if this car's value can't be changed. Its steps count from the car's own value, which is allowed even if
    /// it lies outside.
    pub fn range(&self, value: Value) -> Option<Range> {
        self.ranges[value as usize]
    }

    /// Standard, which changes nothing, and the others that come with the car, each as `fit` gives it.
    pub fn presets(&self) -> Vec<Setup> {
        let mut presets = vec![Setup::new("Standard")];
        for preset in &self.presets {
            presets.push(self.fit(preset));
        }
        presets
    }

    /// What the car drives with: the setup's value, or its own.
    pub fn value(&self, setup: &Setup, value: Value) -> f64 {
        setup.values[value as usize].unwrap_or(value.of(&self.car))
    }

    /// The car with these values as they are, whether they are allowed or not.
    pub fn car_with(&self, setup: &Setup) -> Car {
        let mut car = self.car.clone();
        for value in Value::ALL {
            if let Some(number) = setup.values[value as usize] {
                value.set(&mut car, number);
            }
        }
        car
    }

    pub fn balance(&self, setup: &Setup) -> Balance {
        self.balance_of(&self.car_with(setup))
    }

    /// How far a setup is from the nearer one of the limits, as a share like those of `Balance`. It is infinite for a car
    /// that has none.
    pub fn margin(&self, setup: &Setup) -> f64 {
        let Some(limits) = self.limits else { return f64::INFINITY };
        let (own, now) = (self.balance_of(&self.car), self.balance(setup));
        let on_throttle = now.on_throttle - limits.least.on_throttle.min(own.on_throttle);
        let on_brakes = now.on_brakes - limits.least.on_brakes.min(own.on_brakes);
        on_throttle.min(on_brakes)
    }

    /// The nearest setup that this car may drive with. A value that can't be changed goes, and the others go to their
    /// nearest step. If that is loose enough to spin, or no valid car, all go back towards the car's own values, a step
    /// each in turn. Fitting twice changes nothing more.
    pub fn fit(&self, setup: &Setup) -> Setup {
        let mut steps = [0; VALUES];
        for value in Value::ALL {
            if let Some(number) = setup.values[value as usize] {
                steps[value as usize] = self.nearest(value, number);
            }
        }
        // Nothing changed is always allowed, so this ends.
        while self.stop(&steps).is_some() {
            for value in Value::ALL {
                let at = value as usize;
                if steps[at] == 0 {
                    continue;
                }
                steps[at] = self.towards(value, steps[at], 0);
                if self.stop(&steps).is_none() {
                    break;
                }
            }
        }
        self.at(&setup.name, &steps)
    }

    /// Takes a value of a fitted setup towards `goal`, a step at a time for as long as that is allowed. It also says
    /// what stopped it short of that.
    pub fn moved(&self, setup: &Setup, value: Value, goal: f64) -> (Setup, Option<Stop>) {
        let mut steps = [0; VALUES];
        for other in Value::ALL {
            steps[other as usize] = self.nearest(other, self.value(setup, other));
        }
        let at = value as usize;
        let end = self.nearest(value, goal);
        let mut stop = None;
        while steps[at] != end {
            let before = steps[at];
            steps[at] = self.towards(value, before, end);
            stop = self.stop(&steps);
            if stop.is_some() {
                steps[at] = before;
                break;
            }
        }
        if stop.is_none() && self.ranges[at].is_none_or(|range| goal < range.least - 0.5 * range.step || goal > range.most + 0.5 * range.step) {
            stop = Some(Stop::Range);
        }
        (self.at(&setup.name, &steps), stop)
    }

    /// One step up, or down if `is_up` is false. It says why there is none.
    pub fn stepped(&self, setup: &Setup, value: Value, is_up: bool) -> Result<Setup, Stop> {
        let now = self.nearest(value, self.value(setup, value));
        let next = if is_up { now.saturating_add(1) } else { now.saturating_sub(1) };
        let Some((first, last)) = self.ends(value) else { return Err(Stop::Range) };
        // From outside its range, a value steps into it.
        let next = if now < first && is_up { first } else if now > last && !is_up { last } else { next };
        if next < first || next > last {
            return Err(Stop::Range);
        }
        let (moved, stop) = self.moved(setup, value, self.number(value, next));
        match stop {
            Some(stop) => Err(stop),
            None => Ok(moved),
        }
    }

    fn balance_of(&self, car: &Car) -> Balance {
        let on_throttle = front_transfer_share(&car.chassis);
        let Some(limits) = self.limits else { return Balance { on_throttle, on_brakes: on_throttle } };
        let above = |value: Value| value.of(car) - value.of(&self.car);
        let help = limits.bias_weight * above(Value::BrakeBias) + limits.coast_weight * above(Value::CoastRamp);
        Balance { on_throttle, on_brakes: on_throttle + help }
    }

    /// Why this can't be driven, or `None` if it can.
    fn stop(&self, steps: &Steps) -> Option<Stop> {
        let limits = self.limits?;
        if *steps == [0; VALUES] {
            return None;
        }
        let car = self.car_with(&self.at("", steps));
        if !car.chassis.is_valid() || !car.powertrain.is_valid() {
            return Some(Stop::Range);
        }
        // A car that is looser than the limits itself may have setups that are no looser. The slack is for the last bits of
        // a sum.
        let (own, now) = (self.balance_of(&self.car), self.balance_of(&car));
        let slack = 1e-9;
        if now.on_brakes < limits.least.on_brakes.min(own.on_brakes) - slack {
            Some(Stop::Brakes)
        } else if now.on_throttle < limits.least.on_throttle.min(own.on_throttle) - slack {
            Some(Stop::Throttle)
        } else {
            None
        }
    }

    /// The first and the last step that lie in the range, or `None` if none does.
    fn ends(&self, value: Value) -> Option<(i32, i32)> {
        let range = self.ranges[value as usize]?;
        let own = value.of(&self.car);
        let first = ((range.least - own) / range.step - 1e-6).ceil() as i32;
        let last = ((range.most - own) / range.step + 1e-6).floor() as i32;
        if first <= last { Some((first, last)) } else { None }
    }

    /// 0 for a value that can't be changed or isn't a number.
    fn nearest(&self, value: Value, number: f64) -> i32 {
        let (Some((first, last)), Some(range)) = (self.ends(value), self.ranges[value as usize]) else { return 0 };
        if !number.is_finite() {
            return 0;
        }
        let steps = (number - value.of(&self.car)) / range.step;
        let inside = (steps.round() as i32).max(first).min(last);
        // The car's own value may lie outside.
        if steps.abs() < (steps - inside as f64).abs() { 0 } else { inside }
    }

    /// The next step on the way to `goal`. Both are steps that `nearest` gives.
    fn towards(&self, value: Value, step: i32, goal: i32) -> i32 {
        let Some((first, last)) = self.ends(value) else { return goal };
        let next = if goal > step { step + 1 } else { step - 1 };
        // Over the gap between the range and the car's own value outside it.
        if next >= first && next <= last { next } else if step == 0 { next.max(first).min(last) } else { 0 }
    }

    fn number(&self, value: Value, step: i32) -> f64 {
        let own = value.of(&self.car);
        match self.ranges[value as usize] {
            Some(range) if step != 0 => tidy(own + step as f64 * range.step),
            _ => own,
        }
    }

    fn at(&self, name: &str, steps: &Steps) -> Setup {
        let mut setup = Setup { name: String::from(name), values: [None; VALUES] };
        for value in Value::ALL {
            let step = steps[value as usize];
            if step != 0 {
                setup.values[value as usize] = Some(self.number(value, step));
            }
        }
        setup
    }
}

/// Without the last bits of a sum, so that 0.7 is written as that.
fn tidy(number: f64) -> f64 {
    let rounded = (number * 1e6).round() / 1e6;
    if rounded.is_finite() { rounded } else { number }
}

/// Reads `[setup]` and the setups that come with the car, all of which may be missing.
pub(super) fn garage(file: &mut Reader<'_>, car: Car) -> Garage {
    let section = "setup";
    let mut garage = Garage { car, ranges: [None; VALUES], limits: None, presets: Vec::new() };
    if file.has_section(section) {
        garage.limits = limits(file, section);
        for value in Value::ALL {
            let path = value.path();
            if file.line_of(section, &path) > 0 {
                garage.ranges[value as usize] = range(file, section, &path);
            }
        }
    }
    for (section, name) in PRESETS {
        if !file.has_section(section) {
            continue;
        }
        let mut preset = Setup::new(name);
        for value in Value::ALL {
            let path = value.path();
            if file.line_of(section, &path) > 0 {
                preset.values[value as usize] = Some(file.number(section, &path));
            }
        }
        garage.presets.push(preset);
    }
    garage
}

fn limits(file: &mut Reader<'_>, section: &str) -> Option<Limits> {
    let numbers = file.list(section, "limits");
    let is_good = numbers.len() == 4 && numbers.iter().all(|number| *number >= 0.0 && *number <= 10.0);
    if !is_good {
        let line = file.line_of(section, "limits");
        file.refuse(line, String::from("`limits` needs two shares and two weights, all from 0 to 10"));
        return None;
    }
    let least = Balance { on_throttle: numbers[0], on_brakes: numbers[1] };
    Some(Limits { least, bias_weight: numbers[2], coast_weight: numbers[3] })
}

fn range(file: &mut Reader<'_>, section: &str, name: &str) -> Option<Range> {
    let numbers = file.list(section, name);
    if numbers.len() == 3 {
        let (least, most, step) = (numbers[0], numbers[1], numbers[2]);
        // The step is one that `tidy` leaves alone.
        if least <= most && step >= 1e-4 && (most - least) / step <= MOST_STEPS + 0.5 {
            return Some(Range { least, most, step });
        }
    }
    let line = file.line_of(section, name);
    file.refuse(line, format!("`{name}` needs least, most and step, with at most {MOST_STEPS} steps between them"));
    None
}

/// The text of a car file that has these values. It is the text that a recording keeps, and `parse_car` takes it if the
/// setup comes from `Garage::fit` for this file.
pub fn with_setup(text: &str, setup: &Setup) -> String {
    let mut result = String::from(text);
    for value in Value::ALL {
        let Some(number) = setup.values[value as usize] else { continue };
        let (section, name) = value.field();
        if let Some(changed) = tb_text::with_number(&result, section, name, number) {
            result = changed;
        }
    }
    result
}

/// For a file of its own. `parse_setup` reads it.
pub fn write_setup(setup: &Setup) -> String {
    let mut text = format!("# A car's setup for Trailbrake: what differs from the car's own values, in SI units.\n[setup]\nname = {}\n\n[values]\n", clean(&setup.name));
    for value in Value::ALL {
        if let Some(number) = setup.values[value as usize] {
            text.push_str(&format!("{} = {number}\n", value.path()));
        }
    }
    text
}

/// A setup from a file that may be damaged, or from another version.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadSetup {
    pub setup: Setup,
    /// What was left out, for people. If there is any, the file should stay as it is.
    pub complaints: Vec<String>,
}

/// Takes what it can read. It never fails, and it takes any text without panicking.
pub fn parse_setup(text: &str) -> ReadSetup {
    let mut read = ReadSetup { setup: Setup::new(""), complaints: Vec::new() };
    let mut has_name = false;
    let mut section = "";
    let mut number = 0;
    for whole in text.lines() {
        number += 1;
        let content = match whole.split_once('#') {
            Some((before, _)) => before.trim(),
            None => whole.trim(),
        };
        if content.is_empty() {
            continue;
        }
        if let Some(rest) = content.strip_prefix('[') {
            section = rest.strip_suffix(']').unwrap_or("").trim();
            continue;
        }
        let Some((name, value)) = content.split_once('=') else {
            read.complain(number, "can't be read");
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if section == "setup" && name == "name" && !has_name {
            has_name = true;
            read.setup.name = clean(value);
            continue;
        }
        let known = if section == "values" { Value::ALL.iter().find(|known| known.path() == name) } else { None };
        match (known, value.parse::<f64>()) {
            (Some(known), Ok(value)) if value.is_finite() && read.setup.values[*known as usize].is_none() => {
                read.setup.values[*known as usize] = Some(value);
            }
            (Some(_), _) => read.complain(number, "can't be used"),
            (None, _) => read.complain(number, "isn't known to this version"),
        }
    }
    read
}

impl ReadSetup {
    fn complain(&mut self, line: usize, what: &str) {
        // A page shows a few lines.
        if self.complaints.len() < 3 {
            self.complaints.push(format!("Line {line} {what}"));
        }
    }
}

/// A name that a page can show.
fn clean(name: &str) -> String {
    let mut result = String::new();
    for sign in name.trim().chars() {
        if result.len() >= LONGEST_NAME {
            break;
        }
        result.push(if sign >= ' ' && sign <= '~' && sign != '#' { sign } else { '?' });
    }
    if result.is_empty() { String::from("Unnamed") } else { result }
}
