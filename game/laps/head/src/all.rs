//! What a lap's file says about the lap, before its path: a text in the format of the game's data files. The path is
//! `trace`'s.
//!
//! The agent's program reads laps too, so this knows no session.

use store::Kind;
use tb_text::{read_leniently, Reader, Writer};
use tb_types::{Aids, AxleInfo, CarInfo, GripLeft, Weather};
use timing::SPLITS;

/// Its file. The name begins with the lap's ticks, so the quickest comes first.
pub const LAP: Kind = Kind { ending: ".lap", most_bytes: 67_108_864 };

/// Of the laps of a car on a track, in the player's own folder.
pub fn folder_of(track: &str, car: &str) -> String {
    format!("laps/{}/{}", plain(track), plain(car))
}

/// The number of a car's file for laps in this weather, before any setup. Laps of cars with different numbers aren't compared.
pub fn number_of_car(text: &str, weather: Weather) -> u64 {
    // What a setup may change, and the setups that come with the car. They don't change the car without one.
    number_of(text, &[("setup", ""), ("steady", ""), ("lively", ""), ("power_steering", "")], ("rain_tyre", ""), weather)
}

/// The number of a track's file, without what a lap in this weather doesn't notice.
pub fn number_of_track(text: &str, weather: Weather) -> u64 {
    number_of(text, &[("track", "name"), ("track", "start"), ("stands", ""), ("trees", "")], ("water", ""), weather)
}

/// Laps in the dry don't notice what is only `for_wet`.
fn number_of(text: &str, unnoticed: &[(&str, &str)], for_wet: (&str, &str), weather: Weather) -> u64 {
    let mut unnoticed = unnoticed.to_vec();
    if !weather.is_wet() {
        unnoticed.push(for_wet);
    }
    tb_text::digest(text, &unnoticed)
}

/// Laps are compared only if all of it is the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub weather: Weather,
    /// `sim::physics` of the program that drove it.
    pub physics: u64,
    /// See `number_of_car` and `number_of_track`.
    pub car: u64,
    pub track: u64,
}

/// A car with the setup that it has.
#[derive(Clone, Debug, PartialEq)]
pub struct Car {
    /// Of its file, without the folder and the ending.
    pub name: String,
    pub number: u64,
    pub info: CarInfo,
    /// The setup as `car_file::write_setup` writes it, which begins with its name.
    pub setup: String,
}

impl Car {
    /// Empty if it has none.
    pub fn setup_name(&self) -> String {
        read_leniently(&self.setup, |from| from.words_if("setup", "name")).value.unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub rules: Rules,
    /// The track's name, as in `Car::name`.
    pub track: String,
    pub car: Car,
    pub setup_name: String,
    pub program: String,
    /// When it ended, in seconds since 1970.
    pub time: u64,
    pub ticks: u64,
    /// Of its sectors, which add up to `ticks` if there are no more than `SPLITS`.
    pub splits: Vec<u64>,
    /// Those that were on in any tick.
    pub aids: Aids,
    pub is_automatic: bool,
}

/// No lap takes longer than two hours.
const MOST_TICKS: f64 = 7_200_000.0;
/// The year 9999.
const LAST_TIME: f64 = 253_402_300_799.0;
const MOST_GEARS: usize = 12;
const ON: [&str; 2] = ["off", "on"];
const DRIVE: [&str; 2] = ["rear", "front"];

impl Head {
    pub fn text(&self) -> String {
        let mut to = Writer::new();
        to.words("lap", "track", &self.track);
        to.words("lap", "car", &self.car.name);
        to.words("lap", "weather", self.rules.weather.name());
        to.words("lap", "physics", &format!("{:016x}", self.rules.physics));
        to.words("lap", "car_number", &format!("{:016x}", self.rules.car));
        to.words("lap", "track_number", &format!("{:016x}", self.rules.track));
        to.words("lap", "program", &self.program);
        to.number("lap", "time", self.time as f64);
        to.number("lap", "ticks", self.ticks as f64);
        let splits: Vec<f64> = self.splits.iter().map(|ticks| *ticks as f64).collect();
        to.words("lap", "sectors", &listed(&splits));
        to.words("lap", "abs", ON[self.aids.has_abs as usize]);
        to.words("lap", "traction_control", ON[self.aids.has_traction_control as usize]);
        to.words("lap", "automatic_shifting", ON[self.is_automatic as usize]);
        // Taken apart, so that a new field doesn't compile before somebody has thought of it here.
        let CarInfo {
            front,
            rear,
            is_front_driven,
            mass_height,
            length,
            width,
            steering_lock,
            turning_grip,
            turning_grip_by_square,
            locking_pedal,
            locking_pedal_by_square,
            // Only whoever drives needs it.
            grip_left: _,
            idle_speed,
            speed_limit,
            peak_torque,
            cylinders,
            shift_speeds,
            gear_ratios,
        } = &self.car.info;
        write_axle(&mut to, "front", front);
        write_axle(&mut to, "rear", rear);
        to.words("car", "drive", DRIVE[*is_front_driven as usize]);
        to.number("car", "mass_height", *mass_height);
        to.number("car", "length", *length);
        to.number("car", "width", *width);
        to.number("car", "steering_lock", *steering_lock);
        to.number("car", "turning_grip", *turning_grip);
        to.number("car", "turning_grip_by_square", *turning_grip_by_square);
        to.number("car", "locking_pedal", *locking_pedal);
        to.number("car", "locking_pedal_by_square", *locking_pedal_by_square);
        to.number("car", "idle_speed", *idle_speed);
        to.number("car", "speed_limit", *speed_limit);
        to.number("car", "peak_torque", *peak_torque);
        to.number("car", "cylinders", *cylinders as f64);
        to.words("car", "shift_speeds", &listed(shift_speeds));
        to.words("car", "gear_ratios", &listed(gear_ratios));
        let mut text = to.finish("A lap of Trailbrake. The path of the car follows this text.");
        text.push_str(&self.car.setup);
        text
    }

    /// Takes any text. `None` if it isn't about a lap that a car can have driven.
    pub fn of(text: &str) -> Option<Head> {
        let read = read_leniently(text, take);
        read.value.filter(|head| head.is_good())
    }

    fn is_good(&self) -> bool {
        let sum: u64 = self.splits.iter().sum();
        let is_whole = if self.splits.len() < SPLITS { sum == self.ticks } else { sum <= self.ticks };
        let info = &self.car.info;
        let gears = info.gear_ratios.len();
        is_whole
            && self.ticks > 0
            && !self.splits.is_empty()
            && self.splits.len() <= SPLITS
            && self.splits.iter().all(|ticks| *ticks > 0)
            && gears > 0
            && gears <= MOST_GEARS
            && info.shift_speeds.len() + 1 == gears
            && info.gear_ratios.iter().chain(&info.shift_speeds).all(|number| *number > 0.0 && *number < 1e5)
            && info.idle_speed < info.speed_limit
            && info.wheelbase() > 0.1
    }
}

fn listed(numbers: &[f64]) -> String {
    numbers.iter().map(|number| format!("{number}")).collect::<Vec<String>>().join(", ")
}

fn take(from: &mut Reader<'_>) -> Option<Head> {
    let rules = Rules {
        // Laps from before there was any other don't say it.
        weather: from.words_if("lap", "weather").map_or(Some(Weather::Dry), |name| Weather::named(&name))?,
        physics: digits(from, "physics")?,
        car: digits(from, "car_number")?,
        track: digits(from, "track_number")?,
    };
    let info = CarInfo {
        front: read_axle(from, "front")?,
        rear: read_axle(from, "rear")?,
        // Laps from before there was a car that is driven in front don't say it.
        is_front_driven: from.choice_or("car", "drive", &DRIVE, 0) == 1,
        mass_height: number(from, "car", "mass_height", 0.01, 10.0)?,
        // Laps from before there was a second car don't say these. They are the roadster's.
        length: from.number_or("car", "length", 3.96, 0.2, 20.0),
        width: from.number_or("car", "width", 1.74, 0.2, 5.0),
        steering_lock: number(from, "car", "steering_lock", 0.01, 1.5)?,
        turning_grip: from.number_or("car", "turning_grip", 9.4, 0.1, 100.0),
        turning_grip_by_square: from.number_or("car", "turning_grip_by_square", 0.0002, -1.0, 1.0),
        locking_pedal: from.number_or("car", "locking_pedal", 0.735, 0.0, 10.0),
        locking_pedal_by_square: from.number_or("car", "locking_pedal_by_square", 0.0, -1.0, 1.0),
        grip_left: GripLeft::ALL,
        idle_speed: number(from, "car", "idle_speed", 1.0, 1e4)?,
        speed_limit: number(from, "car", "speed_limit", 1.0, 1e4)?,
        peak_torque: number(from, "car", "peak_torque", 1e-3, 1e5)?,
        cylinders: number(from, "car", "cylinders", 1.0, 64.0)? as u32,
        shift_speeds: list(from, "car", "shift_speeds")?,
        gear_ratios: list(from, "car", "gear_ratios")?,
    };
    let setup_name = from.words_if("setup", "name").unwrap_or_default();
    let ticks = number(from, "lap", "ticks", 1.0, MOST_TICKS)? as u64;
    let splits = list(from, "lap", "sectors")?;
    if splits.iter().any(|ticks| !(*ticks >= 1.0 && *ticks <= MOST_TICKS)) {
        return None;
    }
    let is_on = |from: &mut Reader<'_>, name: &str| from.choice_or("lap", name, &ON, 0) == 1;
    Some(Head {
        rules,
        track: from.words_if("lap", "track")?,
        car: Car { name: from.words_if("lap", "car")?, number: rules.car, info, setup: String::new() },
        setup_name,
        program: from.words_if("lap", "program").unwrap_or_default(),
        time: number(from, "lap", "time", 0.0, LAST_TIME)? as u64,
        ticks,
        splits: splits.iter().map(|ticks| *ticks as u64).collect(),
        aids: Aids { has_abs: is_on(from, "abs"), has_traction_control: is_on(from, "traction_control") },
        is_automatic: is_on(from, "automatic_shifting"),
    })
}

fn digits(from: &mut Reader<'_>, name: &str) -> Option<u64> {
    from.words_if("lap", name).and_then(|digits| u64::from_str_radix(&digits, 16).ok())
}

/// `None` without the field, or if it is out of range.
fn number(from: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> Option<f64> {
    let number = from.number_or(section, name, f64::NAN, least, most);
    if number.is_finite() { Some(number) } else { None }
}

/// Empty words are an empty list, as of a car with a single gear.
fn list(from: &mut Reader<'_>, section: &str, name: &str) -> Option<Vec<f64>> {
    let Some(words) = from.words_if(section, name) else { return Some(Vec::new()) };
    let mut numbers = Vec::new();
    for word in words.split(',') {
        let number = word.trim().parse::<f64>().ok().filter(|number| number.is_finite())?;
        numbers.push(number);
    }
    Some(numbers)
}

fn write_axle(to: &mut Writer, section: &str, axle: &AxleInfo) {
    let AxleInfo {
        position,
        track,
        wheel_radius,
        wheel_width,
        load_at_rest,
        peak_slip_ratio,
        peak_slip_tangent,
        warm_from,
        warm_to,
    } = axle;
    to.number(section, "position", *position);
    to.number(section, "track", *track);
    to.number(section, "wheel_radius", *wheel_radius);
    to.number(section, "wheel_width", *wheel_width);
    to.number(section, "load_at_rest", *load_at_rest);
    to.number(section, "peak_slip_ratio", *peak_slip_ratio);
    to.number(section, "peak_slip_tangent", *peak_slip_tangent);
    to.number(section, "warm_from", *warm_from);
    to.number(section, "warm_to", *warm_to);
}

fn read_axle(from: &mut Reader<'_>, section: &str) -> Option<AxleInfo> {
    Some(AxleInfo {
        position: number(from, section, "position", -10.0, 10.0)?,
        track: number(from, section, "track", 0.1, 10.0)?,
        wheel_radius: number(from, section, "wheel_radius", 0.05, 2.0)?,
        wheel_width: number(from, section, "wheel_width", 0.01, 2.0)?,
        load_at_rest: number(from, section, "load_at_rest", 1.0, 1e6)?,
        peak_slip_ratio: number(from, section, "peak_slip_ratio", 1e-4, 10.0)?,
        peak_slip_tangent: number(from, section, "peak_slip_tangent", 1e-4, 10.0)?,
        warm_from: number(from, section, "warm_from", -1e3, 1e4)?,
        warm_to: number(from, section, "warm_to", -1e3, 1e4)?,
    })
}

/// A part of a file's name that `store` takes. A name that isn't one gets a number, so that two never share a folder.
fn plain(name: &str) -> String {
    let mut plain = String::new();
    let mut digest: u32 = 0x811c_9dc5;
    for byte in name.bytes() {
        digest = (digest ^ byte as u32).wrapping_mul(0x0100_0193);
    }
    for letter in name.chars() {
        if plain.len() < 40 {
            plain.push(if letter.is_ascii_alphanumeric() { letter.to_ascii_lowercase() } else { '-' });
        }
    }
    // Windows has devices of these names.
    let is_reserved = ["con", "prn", "aux", "nul"].contains(&plain.as_str())
        || plain.len() == 4 && (plain.starts_with("com") || plain.starts_with("lpt"));
    if plain == name && !plain.is_empty() && !is_reserved { plain } else { format!("{plain}-{digest:08x}") }
}
