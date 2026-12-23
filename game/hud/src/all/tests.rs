use super::canvas::Canvas;
use super::face;
use super::messages::CONTROLS;
use super::number::fixed;
use super::sheet::{Cell, Sheet, Size, WIDTH};
use super::tyre::{grip, Grip};
use super::{letters, Hud};
use math::{vec3, IDENTITY, ZERO};
use tb_types::{AxleInfo, Body, CarInfo, ControlInput, Phase, Quad, Snapshot, SurfaceKind, Wheel, WHITE};

const FULL_HD: (u32, u32) = (1920, 1080);
/// Turns per minute into rad/s.
const RPM: f64 = std::f64::consts::PI / 30.0;

fn near(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

fn axle(position: f64, load_at_rest: f64) -> AxleInfo {
    AxleInfo {
        position,
        track: 1.5,
        wheel_radius: 0.306,
        wheel_width: 0.2,
        load_at_rest,
        peak_slip_ratio: 0.12,
        peak_slip_tangent: 0.167,
    }
}

/// Much like content/cars/roadster.car, but with the same torque at every speed, so that only the limiter calls for a
/// shift.
fn car() -> CarInfo {
    CarInfo {
        front: axle(1.245, 2304.0),
        rear: axle(-1.105, 2601.0),
        mass_height: 0.47,
        steering_lock: 0.5585,
        idle_speed: 850.0 * RPM,
        speed_limit: 7500.0 * RPM,
        peak_torque: 215.0,
        cylinders: 4,
        shift_speeds: vec![7050.0 * RPM; 5],
    }
}

fn wheel(load: f64) -> Wheel {
    Wheel {
        centre: ZERO,
        steer: 0.0,
        lean: 0.0,
        angle: 0.0,
        spin: 0.0,
        load,
        slip_ratio: 0.0,
        slip_tangent: 0.0,
        grip_used: 0.0,
        surface: SurfaceKind::Asphalt,
    }
}

fn standing() -> Snapshot {
    Snapshot {
        tick: 0,
        epoch: 0,
        fault: None,
        body: Body { position: ZERO, velocity: ZERO, orientation: IDENTITY, angular_velocity: ZERO },
        acceleration: vec3(0.0, 0.0, 9.81),
        wheels: [wheel(2300.0), wheel(2300.0), wheel(2600.0), wheel(2600.0)],
        engine_speed: 850.0 * RPM,
        engine_torque: 0.0,
        is_stalled: false,
        gear: 1,
        next_gear: 1,
        control: ControlInput::NONE,
        rack_force: 0.0,
        place: None,
        last_blow: None,
    }
}

/// 120 km/h in third with 4000 rpm, half throttle and half steering to the left.
fn driving() -> Snapshot {
    let mut snapshot = standing();
    snapshot.body.velocity = vec3(120.0 / 3.6, 0.0, 0.0);
    snapshot.gear = 3;
    snapshot.next_gear = 3;
    snapshot.engine_speed = 4000.0 * RPM;
    for wheel in &mut snapshot.wheels {
        wheel.spin = 110.0;
    }
    snapshot.control.throttle = 0.5;
    snapshot.control.steering = 0.5;
    snapshot
}

/// Nothing in it is a sensible number.
fn broken(value: f64) -> Snapshot {
    let mut snapshot = driving();
    snapshot.body.velocity = vec3(value, value, value);
    snapshot.engine_speed = value;
    snapshot.gear = i32::MIN;
    snapshot.next_gear = i32::MAX;
    for wheel in &mut snapshot.wheels {
        wheel.spin = value;
        wheel.load = value;
        wheel.slip_ratio = value;
        wheel.slip_tangent = -value;
        wheel.grip_used = value;
    }
    snapshot.acceleration = vec3(value, -value, value);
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
    back.body.velocity = vec3(-120.0 / 3.6, 0.0, 0.0);
    assert!(places(&quads(&back), &sheet, 72.0, b'1') == [(1641.0, 938.0)]);
}

#[test]
fn the_gear_to_come_is_shown() {
    let sheet = Sheet::new();
    assert!(places(&quads(&driving()), &sheet, 43.0, b'3').len() == 1);
    let mut shifting = driving();
    shifting.next_gear = 4;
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
    snapshot.acceleration = vec3(0.0, 9.81, 9.81);
    assert!(dot(&snapshot, 277.0, 946.0));
    snapshot.acceleration = vec3(-9.81, 0.0, 9.81);
    assert!(dot(&snapshot, 316.0, 985.0));
    // 5 g is beyond the edge, where it stays.
    snapshot.acceleration = vec3(49.05, 0.0, 9.81);
    assert!(dot(&snapshot, 316.0, 888.0));
}

#[test]
fn shifts_are_hinted_where_they_help() {
    let revs = super::Revs::of(&car());
    assert!(near(revs.limit, 7500.0, 1e-6) && revs.end == 8000.0 && revs.step == 1000.0 && near(revs.idle, 850.0, 1e-6));
    let mut snapshot = driving();
    snapshot.control.throttle = 1.0;
    snapshot.engine_speed = 7049.0 * RPM;
    assert!(!revs.wants_shift(&snapshot));
    snapshot.engine_speed = 7051.0 * RPM;
    assert!(revs.wants_shift(&snapshot));
    snapshot.control.throttle = 0.0;
    assert!(!revs.wants_shift(&snapshot));
    snapshot.control.throttle = 1.0;
    for gear in [-1, 0, 6] {
        snapshot.gear = gear;
        snapshot.next_gear = gear;
        assert!(!revs.wants_shift(&snapshot));
    }
    // Each gear has its own.
    let mut early = car();
    early.shift_speeds[0] = 5700.0 * RPM;
    let revs = super::Revs::of(&early);
    snapshot.gear = 1;
    snapshot.next_gear = 1;
    snapshot.engine_speed = 5650.0 * RPM;
    assert!(!revs.wants_shift(&snapshot));
    snapshot.engine_speed = 5750.0 * RPM;
    assert!(revs.wants_shift(&snapshot));
}

#[test]
fn tyres_are_told_apart() {
    let fast = 120.0 / 3.6;
    let seen = |spin: f64, grip_used: f64, load: f64, speed: f64| {
        grip(&Wheel { spin, grip_used, ..wheel(load) }, speed, 0.306)
    };
    assert!(seen(110.0, 0.5, 2000.0, fast) == Grip::Calm);
    assert!(seen(110.0, 1.0, 2000.0, fast) == Grip::Near);
    assert!(seen(110.0, 2.0, 2000.0, fast) == Grip::Sliding);
    assert!(seen(110.0, 2.0, 0.0, fast) == Grip::Calm);
    assert!(seen(0.0, 2.0, 2000.0, fast) == Grip::Locked);
    // A parked car's tyres may be wound up, but they hold.
    assert!(seen(0.0, 2.0, 2000.0, 0.0) == Grip::Calm);
    // Wheels that spin on the spot slide.
    assert!(seen(50.0, 2.0, 2000.0, 0.0) == Grip::Sliding);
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
    stalled.is_stalled = true;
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
    stalled.is_stalled = true;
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
