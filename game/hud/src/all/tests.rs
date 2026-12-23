use super::canvas::Canvas;
use super::face;
use super::messages::CONTROLS;
use super::number::fixed;
use super::sheet::{Cell, Sheet, Size, WIDTH};
use super::tyre::{grip, Grip, Limits};
use super::{letters, Hud};
use play::{Phase, Snapshot};
use s2_chassis::{AxleParams, ChassisParams};
use s2_math::{vec3, Lut};
use s2_powertrain::PowertrainParams;
use s2_sim::{Car, ControlInput, Feedback};
use s2_tyre::MagicFormula;
use tb_backend::{Quad, WHITE};

const FULL_HD: (u32, u32) = (1920, 1080);
/// Turns per minute into rad/s.
const RPM: f64 = std::f64::consts::PI / 30.0;

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

fn flat(value: f64) -> Lut {
    Lut::new(vec![(0.0, value)]).unwrap()
}

fn axle(position: f64, unsprung_mass: f64) -> AxleParams {
    AxleParams {
        position,
        track: 1.5,
        spring: 3e4,
        bump_damping: 2e3,
        rebound_damping: 4e3,
        anti_roll: 1e4,
        bump_travel: 0.06,
        droop_travel: 0.07,
        stop_stiffness: 2e5,
        roll_centre: 0.05,
        unsprung_mass,
        tyre_radius: 0.306,
        tyre_stiffness: 2e5,
        tyre_damping: 300.0,
        camber: flat(0.0),
        toe: flat(0.0),
    }
}

fn front_tyre() -> MagicFormula {
    MagicFormula {
        grip_forward: 1.15,
        grip_left: 1.10,
        load_sensitivity: 0.08,
        nominal_load: 2500.0,
        stiffness_forward: 24.0,
        stiffness_left: 15.0,
        shape_forward: 1.6,
        shape_left: 1.35,
        curvature_forward: 0.1,
        curvature_left: -1.0,
        camber_thrust: 0.9,
        trail: 0.025,
        relaxation_forward: 0.15,
        relaxation_left: 0.45,
        rolling_resistance: 0.013,
    }
}

/// The numbers of spikes/s2/data/roadster.car that the display uses, but with the same torque at every speed.
fn car() -> Car {
    Car {
        chassis: ChassisParams {
            sprung_mass: 880.0,
            inertia: vec3(270.0, 1050.0, 1200.0),
            mass_height: 0.47,
            front: axle(1.245, 28.0),
            rear: axle(-1.105, 32.0),
            steering_lock: 0.5585,
            steering_trail: 0.021,
            steering_arm: 0.12,
            drag: 0.39,
            downforce_front: 0.05,
            downforce_rear: 0.10,
        },
        powertrain: PowertrainParams {
            torque: flat(200.0),
            engine_braking: flat(30.0),
            engine_inertia: 0.12,
            idle_speed: 850.0 * RPM,
            speed_limit: 7500.0 * RPM,
            clutch_capacity: 320.0,
            gear_ratios: vec![3.30, 2.25, 1.68, 1.32, 1.04, 0.80],
            reverse_ratio: 3.20,
            final_ratio: 4.1,
            efficiency: 0.92,
            shift_time: 0.15,
            differential_preload: 60.0,
            differential_ramp: 0.35,
            differential_coast_ramp: 0.20,
            brake_torque: 4500.0,
            brake_bias: 0.70,
            wheel_inertia: 1.0,
        },
        front_tyre: front_tyre(),
        rear_tyre: front_tyre(),
    }
}

fn standing() -> Snapshot {
    Snapshot {
        state: s2_sim::initial(&car()),
        epoch: 0,
        wheel_angle: [0.0; 4],
        control: ControlInput { steering: 0.0, throttle: 0.0, brake: 0.0, shift_up: 0, shift_down: 0 },
        feedback: Feedback { rack_force: 0.0, loads: [2300.0, 2300.0, 2600.0, 2600.0], acceleration: vec3(0.0, 0.0, 9.81) },
    }
}

/// 120 km/h in third with 4000 rpm, half throttle and half steering to the left.
fn driving() -> Snapshot {
    let mut snapshot = standing();
    snapshot.state.chassis.velocity = vec3(120.0 / 3.6, 0.0, 0.0);
    snapshot.state.powertrain.gear = 3;
    snapshot.state.powertrain.next_gear = 3;
    snapshot.state.powertrain.engine_speed = 4000.0 * RPM;
    snapshot.state.powertrain.wheel_spin = [110.0; 4];
    snapshot.control.throttle = 0.5;
    snapshot.control.steering = 0.5;
    snapshot
}

/// Nothing in it is a sensible number.
fn broken(value: f64) -> Snapshot {
    let mut snapshot = driving();
    snapshot.state.chassis.velocity = vec3(value, value, value);
    snapshot.state.powertrain.engine_speed = value;
    snapshot.state.powertrain.gear = i32::MIN;
    snapshot.state.powertrain.next_gear = i32::MAX;
    snapshot.state.powertrain.wheel_spin = [value; 4];
    for wheel in 0..4 {
        snapshot.state.tyres[wheel].slip_ratio = value;
        snapshot.state.tyres[wheel].slip_tangent = -value;
    }
    snapshot.feedback.loads = [value; 4];
    snapshot.feedback.acceleration = vec3(value, -value, value);
    snapshot.control = ControlInput { steering: value, throttle: value, brake: value, shift_up: 0, shift_down: 0 };
    snapshot
}

fn quads(snapshot: &Snapshot) -> Vec<Quad> {
    Hud::new(&car(), WHITE).quads(snapshot, Phase::Running, 144.0, FULL_HD)
}

fn is_at(quad: &Quad, x: f64, y: f64, w: f64, h: f64) -> bool {
    near(quad.x as f64, x, 0.01) && near(quad.y as f64, y, 0.01) && near(quad.w as f64, w, 0.01) && near(quad.h as f64, h, 0.01)
}

fn count_at(quads: &[Quad], x: f64, y: f64, w: f64, h: f64) -> usize {
    let mut count = 0;
    for quad in quads {
        if is_at(quad, x, y, w, h) {
            count += 1;
        }
    }
    count
}

/// Whether the quad shows all of this part of the image. Plain ones show none.
fn shows(sheet: &Sheet, quad: &Quad, cell: Cell) -> bool {
    let (width, height) = (WIDTH as f64, sheet.height as f64);
    near(quad.u0 as f64 * width, cell.x as f64, 0.01)
        && near(quad.v0 as f64 * height, cell.y as f64, 0.01)
        && near(quad.u1 as f64 * width, (cell.x + cell.width) as f64, 0.01)
        && near(quad.v1 as f64 * height, (cell.y + cell.height) as f64, 0.01)
}

fn size_of(sheet: &Sheet, capital: f64) -> &Size {
    for size in &sheet.sizes {
        if size.measures.capital == capital {
            return size;
        }
    }
    panic!("no such size");
}

/// Where the character is shown in letters of this size.
fn places(quads: &[Quad], sheet: &Sheet, capital: f64, code: u8) -> Vec<(f64, f64)> {
    let cell = size_of(sheet, capital).cell(code).unwrap();
    let mut places = Vec::new();
    for quad in quads {
        if shows(sheet, quad, cell) {
            places.push((quad.x as f64, quad.y as f64));
        }
    }
    places
}

#[test]
fn numbers_have_no_surprises() {
    assert!(fixed(0.0, 0, 999.0) == "0");
    assert!(fixed(-0.0, 1, 999.0) == "0.0");
    assert!(fixed(-0.04, 1, 999.0) == "0.0");
    assert!(fixed(-0.06, 1, 999.0) == "-0.1");
    assert!(fixed(0.05, 2, 999.0) == "0.05");
    assert!(fixed(99.96, 1, 999.0) == "100.0");
    assert!(fixed(119.5, 0, 999.0) == "120");
    assert!(fixed(1234.5678, 3, 9999.0) == "1234.568");
    assert!(fixed(1e300, 1, 99.9) == "99.9");
    assert!(fixed(-1e300, 0, 999.0) == "-999");
    assert!(fixed(f64::NAN, 1, 999.0) == "-");
    assert!(fixed(f64::INFINITY, 0, 999.0) == "-");
    assert!(fixed(f64::NEG_INFINITY, 2, 999.0) == "-");
}

#[test]
fn gears_have_names() {
    assert!(super::gauges::gear_name(-1) == "R");
    assert!(super::gauges::gear_name(0) == "N");
    assert!(super::gauges::gear_name(1) == "1");
    assert!(super::gauges::gear_name(12) == "12");
}

#[test]
fn every_drawing_is_in_the_image_and_apart_from_the_others() {
    let image = letters();
    let sheet = Sheet::new();
    assert!(image.width == WIDTH && image.height == sheet.height);
    assert!(image.width <= 8192 && image.height <= 8192);
    assert!(image.rgba.len() == image.width as usize * image.height as usize * 4);
    let alpha = |x: u32, y: u32| image.rgba[(y as usize * WIDTH as usize + x as usize) * 4 + 3];
    let mut cells = Vec::new();
    for size in &sheet.sizes {
        for code in face::FIRST..=face::LAST {
            if let Some(cell) = size.cell(code) {
                cells.push(cell);
            }
            assert!(!size.is_full || size.cell(code).is_some());
        }
    }
    for round in &sheet.discs {
        cells.push(round.cell);
    }
    for round in &sheet.dials {
        cells.push(round.cell);
    }
    assert!(cells.len() == 18 * 94 + 9 * 13 + 14 + 12);
    for cell in &cells {
        // A clear frame around each, and something fully covered in it.
        for x in cell.x - 1..cell.x + cell.width + 1 {
            assert!(alpha(x, cell.y - 1) == 0 && alpha(x, cell.y + cell.height) == 0);
        }
        for y in cell.y - 1..cell.y + cell.height + 1 {
            assert!(alpha(cell.x - 1, y) == 0 && alpha(cell.x + cell.width, y) == 0);
        }
        let mut strongest = 0;
        for y in cell.y..cell.y + cell.height {
            for x in cell.x..cell.x + cell.width {
                strongest = strongest.max(alpha(x, y));
            }
        }
        assert!(strongest > 200);
    }
}

#[test]
fn digits_are_equally_wide() {
    let sheet = Sheet::new();
    for size in &sheet.sizes {
        let zero = size.cell(b'0').unwrap().width;
        for code in b'1'..=b'9' {
            assert!(size.cell(code).unwrap().width == zero);
        }
    }
    let canvas = Canvas::new(&sheet, WHITE, 100.0, 100.0);
    assert!(canvas.measure("111", 13.0) == canvas.measure("888", 13.0));
    // Letters differ: an i is narrower than an m.
    assert!(canvas.measure("i", 13.0) < canvas.measure("m", 13.0));
}

#[test]
fn speed_is_where_it_belongs() {
    // At 72 pixels, a digit is 33 + 9 wide with 5 on both sides. The number ends at 1920 - 24 - 372 + 268 = 1792, and
    // stands on 1080 - 24 - 188 + 70 + 72 = 1010.
    let sheet = Sheet::new();
    let shown = quads(&driving());
    assert!(places(&shown, &sheet, 72.0, b'1') == [(1641.0, 938.0)]);
    assert!(places(&shown, &sheet, 72.0, b'2') == [(1693.0, 938.0)]);
    assert!(places(&shown, &sheet, 72.0, b'0') == [(1745.0, 938.0)]);
    assert!(count_at(&shown, 1641.0, 938.0, 42.0, 72.0) == 1);
    // One digit stands where the last one of three does.
    assert!(places(&quads(&standing()), &sheet, 72.0, b'0') == [(1745.0, 938.0)]);
    // It is the same going backwards.
    let mut back = driving();
    back.state.chassis.velocity = vec3(-120.0 / 3.6, 0.0, 0.0);
    assert!(places(&quads(&back), &sheet, 72.0, b'1') == [(1641.0, 938.0)]);
}

#[test]
fn the_gear_to_come_is_shown() {
    let sheet = Sheet::new();
    assert!(places(&quads(&driving()), &sheet, 43.0, b'3').len() == 1);
    let mut shifting = driving();
    shifting.state.powertrain.next_gear = 4;
    let shown = quads(&shifting);
    assert!(places(&shown, &sheet, 43.0, b'3').is_empty() && places(&shown, &sheet, 43.0, b'4').len() == 1);
}

#[test]
fn bars_are_as_long_as_their_values() {
    // The right panel begins at (1524, 868), and its bars at 1544 and 332 wide.
    let shown = quads(&driving());
    // The rev bar ends at 8000: 4000 is half of it, 850 is 35 pixels, and 7500 is 311.
    assert!(count_at(&shown, 1544.0, 888.0, 35.0, 14.0) == 1);
    assert!(count_at(&shown, 1579.0, 888.0, 131.0, 14.0) == 1);
    assert!(count_at(&shown, 1855.0, 888.0, 21.0, 14.0) == 1);
    // Throttle: half of 54, at the bottom of the bar. The brake has only its empty bar.
    assert!(count_at(&shown, 1864.0, 965.0, 12.0, 27.0) == 1);
    assert!(count_at(&shown, 1864.0, 938.0, 12.0, 54.0) == 1);
    assert!(count_at(&shown, 1846.0, 938.0, 12.0, 54.0) == 1);
    // Steering: half of 166, to the left of the middle at 1710.
    assert!(count_at(&shown, 1627.0, 1026.0, 83.0, 10.0) == 1);
    let mut right = driving();
    right.control.steering = -1.0;
    right.control.brake = 1.0;
    let shown = quads(&right);
    assert!(count_at(&shown, 1710.0, 1026.0, 166.0, 10.0) == 1);
    assert!(count_at(&shown, 1846.0, 938.0, 12.0, 54.0) == 2);
}

#[test]
fn the_dot_goes_where_the_car_is_pushed() {
    // 1 g is at two thirds of the radius of 58. The middle is at (316, 946), and
    // the dot has a radius of 6.
    let mut snapshot = driving();
    let dot = |snapshot: &Snapshot, x: f64, y: f64| count_at(&quads(snapshot), x - 6.0, y - 6.0, 12.0, 12.0) == 1;
    assert!(dot(&snapshot, 316.0, 946.0));
    snapshot.feedback.acceleration = vec3(0.0, 9.81, 9.81);
    assert!(dot(&snapshot, 277.0, 946.0));
    snapshot.feedback.acceleration = vec3(-9.81, 0.0, 9.81);
    assert!(dot(&snapshot, 316.0, 985.0));
    // 5 g is beyond the edge, where it stays.
    snapshot.feedback.acceleration = vec3(49.05, 0.0, 9.81);
    assert!(dot(&snapshot, 316.0, 888.0));
}

#[test]
fn shifts_are_hinted_where_they_help() {
    let revs = super::Revs::of(&car().powertrain);
    assert!(near(revs.limit, 7500.0, 1e-6) && revs.end == 8000.0 && revs.step == 1000.0 && near(revs.idle, 850.0, 1e-6));
    // With the same torque everywhere the lower gear is always stronger, so only the limiter calls for a shift.
    let mut state = driving().state.powertrain;
    state.engine_speed = 7049.0 * RPM;
    assert!(!revs.wants_shift(&state, 1.0));
    state.engine_speed = 7051.0 * RPM;
    assert!(revs.wants_shift(&state, 1.0) && !revs.wants_shift(&state, 0.0));
    for gear in [-1, 0, 6] {
        state.gear = gear;
        state.next_gear = gear;
        assert!(!revs.wants_shift(&state, 1.0));
    }

    // Torque that falls from 200 at 4000 rpm to 100 at 8000. First gives 3.3 (300 - n / 40), and second at 0.682 n
    // gives 2.25 (300 - 0.682 n / 40), if n is above 5867. They are equal at 990 - 0.0825 n = 675 - 0.0384 n, which is
    // n = 7135, and beyond the 7050 of the limiter's hint. A steeper fall to 50 comes earlier: 3.3 (350 - 3 n / 80)
    // is 2.25 (350 - 0.682 * 3 n / 80) at n = 5545, where second turns at 3781 and so gives 450: 3.3 * 142 = 469. So
    // the two meet a little later, where 3.3 (350 - 3 n / 80) = 450, at n = 5697.
    let mut steep = car().powertrain;
    steep.torque = Lut::new(vec![(4000.0 * RPM, 200.0), (8000.0 * RPM, 50.0)]).unwrap();
    let revs = super::Revs::of(&steep);
    state.gear = 1;
    state.next_gear = 1;
    state.engine_speed = 5650.0 * RPM;
    assert!(!revs.wants_shift(&state, 1.0));
    state.engine_speed = 5750.0 * RPM;
    assert!(revs.wants_shift(&state, 1.0));
}

#[test]
fn slip_is_measured_against_the_peak() {
    // The car's data says that the most force comes at a slip ratio of 0.12 and at 9.5 degrees.
    let limits = Limits::of(&front_tyre());
    assert!(near(limits.used(0.12, 0.0, 2304.0), 1.0, 0.03));
    assert!(near(limits.used(-0.12, 0.0, 2304.0), 1.0, 0.03));
    assert!(near(limits.used(0.0, 0.1673, 2304.0), 1.0, 0.03));
    assert!(limits.used(0.0, 0.0, 2304.0) == 0.0);
    // Both at once are a longer way from the middle.
    assert!(near(limits.used(0.12, 0.1673, 2304.0), 1.414, 0.04));
}

#[test]
fn tyres_are_told_apart() {
    let mut state = driving().state;
    let seen = |state: &s2_sim::State, used: f64, load: f64| grip(state, 0, used, load, 0.306);
    assert!(seen(&state, 0.5, 2000.0) == Grip::Calm);
    assert!(seen(&state, 1.0, 2000.0) == Grip::Near);
    assert!(seen(&state, 2.0, 2000.0) == Grip::Sliding);
    assert!(seen(&state, 2.0, 0.0) == Grip::Calm);
    state.powertrain.wheel_spin[0] = 0.0;
    assert!(seen(&state, 2.0, 2000.0) == Grip::Locked);
    // A parked car's tyres may be wound up, but they hold.
    state.chassis.velocity = vec3(0.0, 0.0, 0.0);
    assert!(seen(&state, 2.0, 2000.0) == Grip::Calm);
    // Wheels that spin on the spot slide.
    state.powertrain.wheel_spin[0] = 50.0;
    assert!(seen(&state, 2.0, 2000.0) == Grip::Sliding);
}

#[test]
fn loads_at_rest_carry_the_car() {
    let [a, b, c, d] = super::tyre::loads_at_rest(&car());
    assert!(near(a, 2304.0, 1.0) && a == b && near(c, 2601.0, 1.0) && c == d);
    assert!(near(a + b + c + d, 9810.0, 1e-6));
}

#[test]
fn only_letters_that_exist_are_written() {
    for row in &CONTROLS {
        for text in row {
            assert!(!text.is_empty());
        }
    }
    let hud = Hud::new(&car(), WHITE);
    let sheet = Sheet::new();
    let mut stalled = driving();
    stalled.state.powertrain.is_stalled = true;
    for snapshot in [driving(), stalled, broken(f64::NAN)] {
        for phase in [Phase::Running, Phase::Paused, Phase::Faulted] {
            // A character without a drawing would show as a question mark, which no text here has.
            for quad in &hud.quads(&snapshot, phase, 60.0, FULL_HD) {
                for size in &sheet.sizes {
                    if let Some(cell) = size.cell(b'?') {
                        assert!(!shows(&sheet, quad, cell));
                    }
                }
            }
        }
    }
}

#[test]
fn a_stop_is_explained() {
    let hud = Hud::new(&car(), WHITE);
    let sheet = Sheet::new();
    let count = |snapshot: &Snapshot, phase: Phase| hud.quads(snapshot, phase, 60.0, FULL_HD).len();
    let mut stalled = driving();
    stalled.state.powertrain.is_stalled = true;
    // "Engine stalled" and what to do have 13 and 40 letters, on a panel of 7 quads.
    assert!(count(&stalled, Phase::Running) == count(&driving(), Phase::Running) + 13 + 40 + 7);
    assert!(count(&stalled, Phase::Paused) == count(&driving(), Phase::Paused));
    for (phase, initial) in [(Phase::Paused, b'P'), (Phase::Faulted, b'S')] {
        let shown = hud.quads(&driving(), phase, 60.0, FULL_HD);
        assert!(count_at(&shown, 0.0, 0.0, 1920.0, 1080.0) == 1);
        assert!(places(&shown, &sheet, 28.0, initial).len() == 1);
    }
}

#[test]
fn a_number_that_is_not_finite_is_a_dash() {
    let sheet = Sheet::new();
    let shown = quads(&broken(f64::NAN));
    assert!(places(&shown, &sheet, 72.0, b'-').len() == 1);
    // Four loads and the acceleration.
    assert!(places(&shown, &sheet, 13.0, b'-').len() == 5);
}

/// Ten windows, from none at all to the largest that the backend can have.
const WINDOWS: [(u32, u32); 10] = [
    (0, 0),
    (1, 1),
    (1, 2000),
    (3000, 7),
    (64, 64),
    (320, 180),
    (600, 1000),
    (1920, 1080),
    (3840, 2160),
    (16384, 16384),
];

#[test]
fn quads_are_finite_and_in_the_window() {
    let hud = Hud::new(&car(), WHITE);
    let values = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300, -1e300, 1e-300];
    for size in WINDOWS {
        for i in 0..values.len() + 2 {
            let snapshot = match i {
                0 => standing(),
                1 => driving(),
                _ => broken(values[i - 2]),
            };
            for phase in [Phase::Running, Phase::Paused, Phase::Faulted] {
                let shown = hud.quads(&snapshot, phase, snapshot.control.brake, size);
                // The backend takes 65536 a frame.
                assert!(shown.len() < 1000);
                for quad in &shown {
                    assert!(is_fine(quad, size));
                }
            }
        }
    }
}

fn is_fine(quad: &Quad, size: (u32, u32)) -> bool {
    let (width, height) = (size.0 as f32, size.1 as f32);
    let mut is_unit = true;
    for part in [quad.u0, quad.v0, quad.u1, quad.v1] {
        is_unit = is_unit && part >= 0.0 && part <= 1.0;
    }
    for part in quad.colour {
        is_unit = is_unit && part >= 0.0 && part <= 1.0;
    }
    // The sums are rounded to 24 bits.
    let room = 0.01;
    is_unit
        && quad.x >= 0.0
        && quad.y >= 0.0
        && quad.w > 0.0
        && quad.h > 0.0
        && quad.x + quad.w <= width + room
        && quad.y + quad.h <= height + room
}

#[test]
fn the_two_panels_never_meet() {
    let hud = Hud::new(&car(), WHITE);
    for size in WINDOWS {
        // The middle column of the window stays free while driving.
        for quad in &hud.quads(&driving(), Phase::Running, 60.0, size) {
            let middle = 0.5 * size.0 as f32;
            assert!(size.0 < 64 || quad.x > middle || quad.x + quad.w < middle);
        }
    }
}
