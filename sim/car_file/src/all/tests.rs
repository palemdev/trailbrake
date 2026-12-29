//! These test `read_car` for what a file has to look like, since `parse_car` also asks the physics crates whether its
//! values make sense.

use super::*;
use sim::Car;
use tb_text::TextError;

const VALID: &str = "\
# A car.
[chassis]
sprung_mass = 880   # kg
inertia = 270, 1050, 1.2e3
mass_height = 0.47
steering_lock = 0.55
ackermann = 0.47
steering_trail = 0.02
steering_arm = 0.12
drag = 0.39
side_drag = 1.9
drag_height = 0.5
downforce_front = 0.05
downforce_rear = 0.10

[body]
nose = 2.1
tail = -1.8
width = 1.74
floor = 0.12
deck = 0.7
roof = 1.2
roof_position = -0.6
roof_width = 1.1

[front_axle]
position = 1.245
track = 1.48
spring = 26500
bump_damping = 2340
rebound_damping = 3750
anti_roll = 12000
bump_travel = 0.06
droop_travel = 0.07
stop_stiffness = 200000
roll_centre = 0.04
brake_slope = 0.05
drive_slope = -0.042
unsprung_mass = 28
tyre_radius = 0.306
tyre_width = 0.205
tyre_stiffness = 200000
tyre_damping = 300
camber = -0.07 : -0.010, 0 : -0.035, 0.06 : -0.059
toe = 0 : 0

[rear_axle]
position = -1.105
track = 1.50
spring = 36800
bump_damping = 2930
rebound_damping = 4690
anti_roll = 3000
bump_travel = 0.06
droop_travel = 0.07
stop_stiffness = 200000
roll_centre = 0.08
brake_slope = 0.148
drive_slope = 0.03
unsprung_mass = 32
tyre_radius = 0.306
tyre_width = 0.205
tyre_stiffness = 210000
tyre_damping = 300
camber = 0 : -0.026
toe = -0.07 : 0.001, 0.06 : 0.003

[powertrain]
cylinders = 4
torque = 0 : 60, 576 : 215, 838 : 150
engine_braking = 0 : 0, 105 : 12, 785 : 55
engine_inertia = 0.12
idle_speed = 89
speed_limit = 785
clutch_capacity = 320
gear_ratios = 3.30, 2.25, 1.68
reverse_ratio = 3.2
final_ratio = 4.1
efficiency = 0.92
shift_time = 0.15
differential_preload = 60
differential_ramp = 0.35
differential_coast_ramp = 0.2
brake_torque = 4500
brake_bias = 0.70
wheel_inertia = 1.0

[front_tyre]
grip_forward = 1.15
grip_left = 1.1
load_sensitivity = 0.08
nominal_load = 2500
stiffness_forward = 24
stiffness_left = 15
shape_forward = 1.6
shape_left = 1.35
curvature_forward = 0.1
curvature_left = -1
camber_thrust = 0.9
trail = 0.035
relaxation_forward = 0.15
relaxation_left = 0.45
rolling_resistance = 0.013

[rear_tyre]
grip_forward = 1.16
grip_left = 1.12
load_sensitivity = 0.081
nominal_load = 2501
stiffness_forward = 25
stiffness_left = 17
shape_forward = 1.61
shape_left = 1.36
curvature_forward = 0.11
curvature_left = -1.1
camber_thrust = 0.91
trail = 0.036
relaxation_forward = 0.16
relaxation_left = 0.46
rolling_resistance = 0.014

[tyre_heat]
start_surface = 45
start_core = 55
surface_capacity = 900
core_capacity = 11000
conduction = 70
heat_share = 0.5
air_area = 0.36
road_conduction = 640
grip = 20 : 0.90, 35 : 1, 70 : 1, 90 : 0.94, 110 : 0.87, 140 : 0.76, 180 : 0.65

[tyre_wear]
energy = 110e6
heat = 71
span = 20
grip = 0 : 1, 0.5 : 0.98, 1 : 0.92

[abs]
slip = 0.1
slip_turning = 0.05

[traction_control]
slip = 0.14
slip_turning = 0.085
";

fn read_car(text: &str) -> Result<Car, TextError> {
    Ok(read_garage(text)?.car().clone())
}

fn error_of(text: &str) -> TextError {
    match read_car(text) {
        Ok(_) => panic!("the text was accepted"),
        Err(error) => error,
    }
}

/// `VALID` with one line, counted from 1, replaced.
fn with_line(line: usize, content: &str) -> String {
    let mut text = String::new();
    let mut at = 0;
    for old in VALID.lines() {
        at += 1;
        text.push_str(if at == line { content } else { old });
        text.push('\n');
    }
    text
}

fn line_of(content: &str) -> usize {
    let mut at = 0;
    for line in VALID.lines() {
        at += 1;
        if line == content {
            return at;
        }
    }
    panic!("no such line");
}

fn assert_fails(line: usize, content: &str, message: &str) {
    let error = error_of(&with_line(line, content));
    assert!(error.line == line, "line {} in place of {line}: {}", error.line, error.message);
    assert!(error.message.contains(message), "`{}` lacks `{message}`", error.message);
}

#[test]
fn reads_every_field() {
    let car = read_car(VALID).unwrap();
    let (chassis, powertrain) = (&car.chassis, &car.powertrain);
    assert!(chassis.sprung_mass == 880.0 && chassis.inertia.x == 270.0);
    assert!(chassis.inertia.y == 1050.0 && chassis.inertia.z == 1200.0);
    assert!(chassis.mass_height == 0.47 && chassis.steering_lock == 0.55);
    assert!(chassis.steering_trail == 0.02 && chassis.steering_arm == 0.12 && chassis.ackermann == 0.47);
    assert!(chassis.side_drag == 1.9 && chassis.drag_height == 0.5);
    assert!(chassis.drag == 0.39 && chassis.downforce_front == 0.05 && chassis.downforce_rear == 0.10);

    let body = &car.body;
    assert!(body.nose == 2.1 && body.tail == -1.8 && body.width == 1.74 && body.floor == 0.12);
    assert!(body.deck == 0.7 && body.roof == 1.2 && body.roof_position == -0.6 && body.roof_width == 1.1);

    let axle = &chassis.rear;
    assert!(chassis.front.position == 1.245 && axle.position == -1.105 && axle.track == 1.5);
    assert!(axle.spring == 36800.0 && axle.bump_damping == 2930.0 && axle.rebound_damping == 4690.0);
    assert!(axle.anti_roll == 3000.0 && axle.bump_travel == 0.06 && axle.droop_travel == 0.07);
    assert!(axle.stop_stiffness == 200000.0 && axle.roll_centre == 0.08 && axle.unsprung_mass == 32.0);
    assert!(axle.brake_slope == 0.148 && axle.drive_slope == 0.03);
    assert!(axle.tyre_width == 0.205 && axle.tyre_radius == 0.306 && axle.tyre_stiffness == 210000.0 && axle.tyre_damping == 300.0);
    assert!(axle.camber.at(0.02) == -0.026 && axle.toe.at(-0.07) == 0.001 && axle.toe.at(1.0) == 0.003);
    assert!(chassis.front.camber.at(0.0) == -0.035 && chassis.front.toe.at(0.0) == 0.0);

    assert!(powertrain.torque.at(576.0) == 215.0 && powertrain.engine_braking.at(785.0) == 55.0);
    assert!(powertrain.engine_inertia == 0.12 && powertrain.idle_speed == 89.0);
    assert!(powertrain.speed_limit == 785.0 && powertrain.clutch_capacity == 320.0);
    assert!(powertrain.gear_ratios.len() == 3 && powertrain.gear_ratios[2] == 1.68);
    assert!(powertrain.reverse_ratio == 3.2 && powertrain.final_ratio == 4.1);
    assert!(powertrain.efficiency == 0.92 && powertrain.shift_time == 0.15);
    assert!(powertrain.differential_preload == 60.0 && powertrain.differential_ramp == 0.35);
    assert!(powertrain.differential_coast_ramp == 0.2);
    assert!(powertrain.brake_torque == 4500.0 && powertrain.brake_bias == 0.7);
    assert!(powertrain.wheel_inertia == 1.0);

    let tyre = &car.rear_tyre;
    assert!(car.front_tyre.grip_left == 1.1 && tyre.grip_forward == 1.16 && tyre.grip_left == 1.12);
    assert!(tyre.load_sensitivity == 0.081 && tyre.nominal_load == 2501.0);
    assert!(tyre.stiffness_forward == 25.0 && tyre.stiffness_left == 17.0);
    assert!(tyre.shape_forward == 1.61 && tyre.shape_left == 1.36);
    assert!(tyre.curvature_forward == 0.11 && tyre.curvature_left == -1.1);
    assert!(tyre.camber_thrust == 0.91 && tyre.trail == 0.036 && tyre.relaxation_forward == 0.16);
    assert!(tyre.relaxation_left == 0.46 && tyre.rolling_resistance == 0.014);

    let rubber = &car.rubber;
    assert!(rubber.start_surface == 45.0 && rubber.start_core == 55.0);
    assert!(rubber.surface_capacity == 900.0 && rubber.core_capacity == 11000.0 && rubber.conduction == 70.0);
    assert!(rubber.heat_share == 0.5 && rubber.air_area == 0.36 && rubber.road_conduction == 640.0);
    assert!(rubber.grip.at(27.5) == 0.95 && rubber.grip.at(90.0) == 0.94 && rubber.grip.at(500.0) == 0.65);
    assert!(rubber.wear_energy == 110e6 && rubber.wear_heat == 71.0 && rubber.wear_span == 20.0);
    assert!(rubber.worn_grip.at(0.5) == 0.98 && rubber.worn_grip.at(1.0) == 0.92);
    assert!(car.held.is_none());

    let aids = &car.aids;
    assert!(aids.abs.slip == 0.1 && aids.abs.slip_turning == 0.05);
    assert!(aids.traction_control.slip == 0.14 && aids.traction_control.slip_turning == 0.085);
}

#[test]
fn counts_only_whole_cylinders() {
    assert!(parse_car(VALID).unwrap().powertrain.cylinders == 4);
    for text in ["4.5", "-4", "1e12"] {
        let error = error_of(&VALID.replace("cylinders = 4", &format!("cylinders = {text}")));
        assert!(error.line > 0 && error.message.contains("whole"), "{}", error.message);
    }
    assert!(parse_car(&VALID.replace("cylinders = 4", "cylinders = 0")).is_err());
}

/// Slicks have their full grip where road tyres already lose some.
#[test]
fn takes_tyres_that_are_best_when_hot() {
    let mut text = String::from(VALID);
    for (road, slick) in [
        ("start_surface = 45", "start_surface = 85"),
        ("start_core = 55", "start_core = 80"),
        ("grip = 20 : 0.90, 35 : 1, 70 : 1", "grip = 20 : 0.75, 75 : 1, 89 : 1"),
    ] {
        assert!(text.contains(road));
        text = text.replace(road, slick);
    }
    let rubber = parse_car(&text).unwrap().rubber;
    assert!(rubber.reference == rubber.start() && rubber.grip_of(&rubber.reference) == 1.0);
}

#[test]
fn refuses_tyres_that_cannot_be() {
    for (sound, broken) in [
        // Full grip begins above the temperature at which the tyre's own data hold.
        ("grip = 20 : 0.90, 35 : 1, 70 : 1", "grip = 20 : 0.90, 60 : 1, 70 : 1"),
        ("grip = 0 : 1, 0.5 : 0.98", "grip = 0 : 0.99, 0.5 : 0.98"),
        ("start_core = 55", "start_core = 1000"),
        ("surface_capacity = 900", "surface_capacity = 1"),
        ("energy = 110e6", "energy = 0"),
    ] {
        assert!(VALID.contains(sound));
        let error = parse_car(&VALID.replace(sound, broken)).unwrap_err();
        assert!(error.line == 0 && error.message.contains("[tyre_heat] or [tyre_wear]"), "{}", error.message);
    }
}

/// Its front wheels are smaller, by which the free ones count.
#[test]
fn a_car_may_be_driven_by_its_front_wheels() {
    let text = with_line(line_of("tyre_radius = 0.306"), "tyre_radius = 0.29");
    let of = |drive: &str| read_car(&text.replace("[powertrain]", &format!("[powertrain]\ndrive = {drive}")));
    for car in [read_car(VALID).unwrap(), of("rear").unwrap()] {
        assert!(!car.powertrain.is_front_driven && car.powertrain.free_ratio == 1.0);
    }
    let front = of("front").unwrap();
    assert!(front.powertrain.is_front_driven);
    assert!(front.powertrain.free_ratio == 0.306 / 0.29);
    assert!(of("all").is_err());
}

#[test]
fn a_car_may_keep_its_front_brakes_closer_together() {
    assert!(read_car(VALID).unwrap().aids.first_apart == 0.15);
    let with = |share: &str| read_car(&VALID.replace("[abs]", &format!("[abs]\nfirst_apart = {share}")));
    assert!(with("0.05").unwrap().aids.first_apart == 0.05);
    assert!(with("1.5").is_err() && with("0.02").is_err());
}

#[test]
fn a_car_may_have_power_steering() {
    assert!(read_car(VALID).unwrap().chassis.steering_feel == 1.0);
    let with = |feel: &str| read_car(&format!("{VALID}\n[power_steering]\nfeel = {feel}\n"));
    assert!(with("0.4").unwrap().chassis.steering_feel == 0.4);
    assert!(with("1.5").is_err() && with("light").is_err());
    assert!(with("0.4").unwrap().chassis.steering_offset == 0.0);
    assert!(with("0.4\noffset = 0.02").unwrap().chassis.steering_offset == 0.02);
    assert!(with("0.4\noffset = 0.5").is_err());
}

#[test]
fn reports_each_missing_field() {
    let mut line = 0;
    let mut fields = 0;
    for content in VALID.lines() {
        line += 1;
        if let Some((name, _)) = content.split_once('=') {
            fields += 1;
            let error = error_of(&with_line(line, ""));
            assert!(error.line == 0 && error.message.contains("lacks"), "{}", error.message);
            assert!(error.message.contains(name.trim()), "{}", error.message);
        }
    }
    assert!(fields == 12 + 8 + 2 * 19 + 18 + 2 * 15 + 9 + 4 + 4);
}

#[test]
fn reports_each_repeated_field() {
    let mut line = 0;
    for content in VALID.lines() {
        line += 1;
        if content.contains("=") {
            let error = error_of(&with_line(line, &format!("{content}\n{content}")));
            assert!(error.line == line + 1, "{}", error.message);
            assert!(error.message.contains(&format!("repeats line {line}")), "{}", error.message);
        }
    }
}

#[test]
fn reports_malformed_lines() {
    let mass = line_of("mass_height = 0.47");
    for value in ["", "abc", "1.2.3", "1 2", "inf", "-inf", "nan", "1e999", "0x10", "1,2", "½", "1_000"] {
        assert_fails(mass, &format!("mass_height = {value}"), "`mass_height`");
    }
    assert_fails(mass, "mass_height 0.47", "expected `name = value`");
    assert_fails(mass, "mass_hieght = 0.47", "unknown field `mass_hieght` in [chassis]");
    assert_fails(mass, "track = 1.5", "unknown field `track` in [chassis]");
    assert_fails(mass, "= 0.47", "unknown field ``");
    assert_fails(mass, "[engine]", "unknown section [engine]");
    assert_fails(mass, "[powertrain", "closing bracket");
    assert_fails(1, "drag = 1", "before the first section");

    let inertia = line_of("inertia = 270, 1050, 1.2e3");
    assert_fails(inertia, "inertia = 270, 1050", "needs 3 numbers, found 2");
    assert_fails(inertia, "inertia = 270, 1050,", "lacks a number");

    let toe = line_of("toe = 0 : 0");
    assert_fails(toe, "toe = 0", "needs pairs");
    assert_fails(toe, "toe = 0 : 0,", "needs pairs");
    assert_fails(toe, "toe = 0 : 0 : 0", "finite number");
    assert_fails(toe, "toe = 1 : 0, 1 : 0", "have to increase");
}

#[test]
fn accepts_layout() {
    assert!(read_car(&VALID.replace("\n", "\r\n")).is_ok());
    assert!(read_car(&VALID.replace(" = ", "=")).is_ok());
    assert!(read_car(&VALID.replace("[", "  [ ")).is_ok());
}

/// Marsaglia's xorshift, so that a failure repeats.
struct Random(u64);

impl Random {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound.max(1) as u64) as usize
    }
}

const ODD: [char; 24] = [
    '=', '[', ']', '#', ',', ':', '.', '-', '+', 'e', '0', '9', ' ', '\n', '\r', '\t', '\0', 'a', '_', 'é', '€',
    '😀', '\u{feff}', '\u{2028}',
];

/// Overwrites, inserts, deletes, repeats or swaps a few characters or stretches.
fn mutate(valid: &[char], random: &mut Random) -> String {
    let mut text: Vec<char> = Vec::new();
    text.extend_from_slice(valid);
    for _ in 0..1 + random.below(4) {
        if text.is_empty() {
            break;
        }
        let at = random.below(text.len());
        let end = (at + random.below(60)).min(text.len());
        let odd = ODD[random.below(ODD.len())];
        match random.below(6) {
            0 => text[at] = odd,
            1 => text = joined(&text[..at], &[odd], &text[at..]),
            2 => text = joined(&text[..at], &[], &text[end..]),
            3 => text = joined(&text[..end], &text[at..end], &text[end..]),
            4 => text.truncate(at),
            _ => {
                let other = random.below(text.len());
                text.swap(at, other);
            }
        }
    }
    let mut string = String::new();
    for i in 0..text.len() {
        string.push(text[i]);
    }
    string
}

fn joined(a: &[char], b: &[char], c: &[char]) -> Vec<char> {
    let mut all = Vec::new();
    all.extend_from_slice(a);
    all.extend_from_slice(b);
    all.extend_from_slice(c);
    all
}

fn check_result(text: &str, result: Result<Car, TextError>) -> bool {
    match result {
        Ok(car) => {
            assert!(car.chassis.mass_height.is_finite() && !car.powertrain.gear_ratios.is_empty());
            true
        }
        Err(error) => {
            assert!(error.line <= text.lines().count() && !error.message.is_empty());
            false
        }
    }
}

#[test]
fn survives_mutations() {
    let valid: Vec<char> = VALID.chars().collect();
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut accepted = 0;
    for _ in 0..20000 {
        let text = mutate(&valid, &mut random);
        if check_result(&text, read_car(&text)) {
            accepted += 1;
        }
        check_result(&text, parse_car(&text));
    }
    // Changes in comments, spaces and digits leave a readable file, and most others don't.
    assert!(accepted > 100 && accepted < 10000, "{accepted} accepted");
}

const RAIN_TYRE: &str = "\n[rain_tyre]\ngrip = 0.95\nfilm = 0.29\nfloat_speed = 21\nleast = 0.2\nstart_surface = 40\nstart_core = 35\nheat_grip = 5 : 0.95, 20 : 1, 65 : 1, 90 : 0.9\n";

/// Recordings hold car files from before there was rain.
#[test]
fn a_car_may_lack_rain_tyres() {
    let without = read_car(VALID).unwrap();
    assert!(without.rain_tyres.is_none());
    let with = read_car(&format!("{VALID}{RAIN_TYRE}")).unwrap();
    assert!(Car { rain_tyres: None, ..with.clone() } == without);
    let tyres = with.rain_tyres.unwrap();
    assert!(tyres.water == Water { grip: 0.95, film: 0.29, float_speed: 21.0, least: 0.2 });
    assert!(tyres.rubber.start() == Tread { surface: 40.0, core: 35.0, wear: 0.0 } && tyres.rubber.grip.at(5.0) == 0.95);
    assert!(tyres.rubber.wear_energy == without.rubber.wear_energy);
    assert!(tyres.is_valid());
    assert!(read_car(&format!("{VALID}{}", RAIN_TYRE.replace("least = 0.2\n", ""))).is_err());
}

/// The roadster's own, with a value that no tyre has.
#[test]
fn rain_tyres_that_cannot_be_are_refused() {
    let roadster = include_str!("setup/tests/roadster.car");
    assert!(parse_car(roadster).unwrap().rain_tyres.is_some());
    for (from, to) in [("\nfilm = 0.29", "\nfilm = 0.95"), ("\nstart_core = 30", "\nstart_core = 150")] {
        assert!(roadster.contains(from));
        assert!(parse_car(&roadster.replace(from, to)).unwrap_err().message.contains("[rain_tyre]"));
    }
}
